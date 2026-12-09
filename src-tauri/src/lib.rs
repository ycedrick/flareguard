pub mod cloudflare;
pub mod commands;
pub mod cost;
pub mod db;
pub mod deployments;
pub mod discovery;
pub mod dns_backup;
pub mod explorer;
pub mod keychain;
pub mod policy;
pub mod poller;
pub mod posture;
pub mod remediation;
pub mod reports;
pub mod rules;
pub mod scanner;
pub mod tail;
pub mod updater;
pub mod uptime;
pub mod webhooks;
pub mod wrangler;

use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};

use crate::commands::AppState;
use crate::db::Database;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter("flareguard_lib=info")
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data dir");
            let db_path = app_data_dir.join("flareguard.db");
            let db = Arc::new(Database::open(&db_path).expect("failed to open SQLite database"));

            app.manage(AppState {
                db: Arc::clone(&db),
                tail: Arc::new(tail::TailManager::default()),
            });

            // Configure system tray / menu bar icon
            let show_item = MenuItem::with_id(app, "show", "Open FlareGuard", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .menu(&menu)
                .tooltip("FlareGuard — Cloudflare Security & Health")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(window) = tray.app_handle().get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            // Start background polling task
            poller::spawn_background_poller(db, app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::add_token,
            commands::list_tokens,
            commands::remove_token,
            commands::set_demo_mode,
            commands::trigger_scan,
            commands::get_dashboard_summary,
            commands::list_findings,
            commands::snooze_finding,
            commands::ignore_finding,
            commands::reopen_finding,
            commands::list_accounts,
            commands::list_apps,
            commands::list_rules,
            commands::get_settings,
            commands::update_settings,
            commands::clear_cache,
            commands::link_local_workspace,
            commands::list_local_workspaces,
            commands::remove_local_workspace,
            commands::export_report,
            commands::preview_remediation,
            commands::apply_remediation,
            commands::list_remediation_history,
            commands::list_cost_forecasts,
            commands::list_audit_events,
            commands::get_policy_config,
            commands::update_policy_config,
            commands::export_policy_pack,
            commands::import_policy_pack,
            commands::set_account_plan_override,
            commands::start_worker_tail,
            commands::stop_worker_tail,
            commands::list_posture_history,
            commands::add_webhook,
            commands::list_webhooks,
            commands::toggle_webhook,
            commands::remove_webhook,
            commands::test_webhook,
            commands::query_d1_readonly,
            commands::list_r2_objects,
            commands::preview_r2_object,
            commands::download_r2_object,
            commands::list_worker_deployments,
            commands::rollback_worker_deployment,
            commands::list_endpoint_checks,
            commands::list_dns_snapshots,
            commands::export_dns_bind,
            commands::list_ai_gateways,
            commands::list_ai_gateway_logs,
            commands::list_kv_keys,
            commands::get_kv_value,
            commands::check_for_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FlareGuard");
}
