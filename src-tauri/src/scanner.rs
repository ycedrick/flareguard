use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;
use tracing::{error, info, warn};

use crate::cloudflare::client::CloudflareClient;
use crate::cloudflare::mock::demo_snapshots;
use crate::cloudflare::types::{AccountSnapshot, AuditLogEntry};
use crate::cost::{self, AccountCostForecast};
use crate::db::{DashboardSummary, Database};
use crate::discovery::{discover_apps, DiscoveredApp};
use crate::keychain;
use crate::policy;
use crate::posture::{self, PostureSnapshot};
use crate::rules::{evaluate_account, EvaluatedFinding, Severity};
use crate::uptime::{self, EndpointCheckRecord};
use crate::webhooks;
use crate::wrangler;

#[derive(Debug, Clone, Serialize)]
pub struct ScanCompletedPayload {
    pub summary: DashboardSummary,
    pub new_findings: usize,
}

pub async fn run_full_scan(
    db: &Arc<Database>,
    app: Option<&AppHandle>,
) -> Result<ScanCompletedPayload, String> {
    if let Some(handle) = app {
        let _ = handle.emit("scan:started", ());
    }

    let settings = db.get_settings().map_err(|e| e.to_string())?;
    let mut snapshots: Vec<AccountSnapshot> = Vec::new();

    if settings.demo_mode {
        info!("Running FlareGuard scan in Demo Mode");
        snapshots = demo_snapshots();
    } else {
        let profiles = db.list_token_profiles().map_err(|e| e.to_string())?;
        for profile in profiles {
            let secret = match keychain::get_token(&profile.id) {
                Ok(s) => s,
                Err(e) => {
                    warn!(token_id = %profile.id, "Could not load token from keychain: {e}");
                    continue;
                }
            };

            let client = CloudflareClient::new(secret);
            match client.list_accounts().await {
                Ok(accounts) => {
                    for account in accounts {
                        let snap = client
                            .collect_account_snapshot(
                                &profile.id,
                                &profile.label,
                                profile.expires_at.clone(),
                                account,
                            )
                            .await;
                        snapshots.push(snap);
                    }
                }
                Err(e) => {
                    error!(token_id = %profile.id, "Failed to list accounts: {e}");
                    if let Some(handle) = app {
                        let _ = handle.emit(
                            "scan:error",
                            format!("Token '{}' failed to sync: {e}", profile.label),
                        );
                    }
                }
            }
        }
    }

    let policy_cfg = db.get_policy_config().unwrap_or_default();
    let mut all_accounts = Vec::new();
    let mut all_apps: Vec<DiscoveredApp> = Vec::new();
    let mut all_findings: Vec<EvaluatedFinding> = Vec::new();
    let mut all_forecasts: Vec<AccountCostForecast> = Vec::new();
    let mut all_audit_events: Vec<(String, String, AuditLogEntry)> = Vec::new();
    let mut all_endpoint_checks: Vec<EndpointCheckRecord> = Vec::new();
    let mut all_ai_gateways: Vec<crate::cloudflare::types::AiGatewayInfo> = Vec::new();

    // Refresh linked local wrangler workspaces from disk so drift detection is always current
    let mut refreshed_workspaces = Vec::new();
    if let Ok(saved_ws) = db.list_local_workspaces() {
        for ws in saved_ws {
            let path = std::path::Path::new(&ws.config_path);
            if let Ok(fresh) = wrangler::parse_wrangler_file(path) {
                let _ = db.upsert_local_workspace(&fresh);
                refreshed_workspaces.push(fresh);
            } else {
                refreshed_workspaces.push(ws);
            }
        }
    }

    for snap in &snapshots {
        all_accounts.push((
            snap.account.id.clone(),
            snap.token_id.clone(),
            snap.account.name.clone(),
            snap.workers.len(),
            snap.d1_databases.len(),
            snap.r2_buckets.len(),
            snap.zones.len(),
        ));
        let (apps, map) = discover_apps(snap);
        let findings = evaluate_account(snap, &map, &policy_cfg);
        let drift_findings = wrangler::evaluate_wrangler_drift(&refreshed_workspaces, snap, &map);
        let plan_override = db
            .get_account_plan_override(&snap.account.id)
            .ok()
            .flatten();
        let forecast = cost::compute_cost_forecast(snap, plan_override.as_deref());
        let cost_audit_findings = cost::evaluate_cost_and_audit_rules(snap, &forecast, &policy_cfg);

        // Probe discovered custom domains for uptime & latency
        let ep_checks = uptime::probe_account_endpoints(snap, settings.demo_mode).await;
        let uptime_findings = uptime::evaluate_uptime_rules(&ep_checks);
        all_endpoint_checks.extend(ep_checks);

        // Snapshot each Zone's DNS records if changed
        for z in &snap.zones {
            let _ = db.save_dns_snapshot_if_changed(
                &z.id,
                &z.name,
                &snap.account.id,
                &snap.account.name,
                &z.dns_records,
            );
        }

        for ev in &snap.audit_logs {
            all_audit_events.push((snap.account.id.clone(), snap.account.name.clone(), ev.clone()));
        }

        all_forecasts.push(forecast);
        all_ai_gateways.extend(snap.ai_gateways.clone());
        all_apps.extend(apps);
        all_findings.extend(findings);
        all_findings.extend(drift_findings);
        all_findings.extend(cost_audit_findings);
        all_findings.extend(uptime_findings);
    }

    let all_findings = policy::apply_policy(all_findings, &policy_cfg);

    let _ = db.save_cost_forecasts(&all_forecasts);
    let _ = db.save_audit_events(&all_audit_events);
    let _ = db.save_endpoint_checks(&all_endpoint_checks);
    let _ = db.save_ai_gateways(&all_ai_gateways);

    let newly_detected = db
        .save_scan_results(&all_accounts, &all_apps, &all_findings)
        .map_err(|e| e.to_string())?;

    let summary = db
        .get_dashboard_summary(None)
        .map_err(|e| e.to_string())?;

    // Record daily Security Posture Snapshot (aggregate + per-account)
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let total_spend: f64 = all_forecasts.iter().map(|f| f.projected_monthly_usd).sum();
    let all_snap = PostureSnapshot {
        date: today.clone(),
        account_id: "__all__".to_string(),
        score: summary.posture_score,
        grade: summary.posture_grade.clone(),
        critical: summary.critical,
        high: summary.high,
        medium: summary.medium,
        warning: summary.warning,
        projected_monthly_usd: (total_spend * 100.0).round() / 100.0,
    };
    let _ = db.upsert_posture_snapshot(&all_snap);

    if settings.demo_mode {
        if db
            .list_posture_history(None)
            .map(|h| h.len() < 3)
            .unwrap_or(false)
        {
            for hist in posture::demo_posture_history("__all__", summary.posture_score, total_spend)
            {
                let _ = db.upsert_posture_snapshot(&hist);
            }
        }
    }

    for fc in &all_forecasts {
        if let Ok(acc_sum) = db.get_dashboard_summary(Some(&fc.account_id)) {
            let acc_snap = PostureSnapshot {
                date: today.clone(),
                account_id: fc.account_id.clone(),
                score: acc_sum.posture_score,
                grade: acc_sum.posture_grade,
                critical: acc_sum.critical,
                high: acc_sum.high,
                medium: acc_sum.medium,
                warning: acc_sum.warning,
                projected_monthly_usd: fc.projected_monthly_usd,
            };
            let _ = db.upsert_posture_snapshot(&acc_snap);
            if settings.demo_mode
                && db
                    .list_posture_history(Some(&fc.account_id))
                    .map(|h| h.len() < 3)
                    .unwrap_or(false)
            {
                for hist in posture::demo_posture_history(
                    &fc.account_id,
                    acc_sum.posture_score,
                    fc.projected_monthly_usd,
                ) {
                    let _ = db.upsert_posture_snapshot(&hist);
                }
            }
        }
    }

    // Dispatch local-first alert webhooks (Discord / Slack / Telegram / Teams / ntfy)
    webhooks::dispatch_webhooks(db, &newly_detected).await;

    // Send native OS notification for newly detected findings meeting severity threshold
    if let Some(handle) = app {
        if settings.notify_min_severity != "off" {
            let min_rank = match settings.notify_min_severity.as_str() {
                "critical" => Severity::Critical.rank(),
                _ => Severity::High.rank(),
            };

            let alertable: Vec<&EvaluatedFinding> = newly_detected
                .iter()
                .filter(|f| f.severity.rank() >= min_rank)
                .collect();

            if !alertable.is_empty() {
                let body = if alertable.len() == 1 {
                    format!("[{}] {}", alertable[0].account_name, alertable[0].title)
                } else {
                    format!(
                        "{} new high-priority Cloudflare issue(s) detected (e.g. {})",
                        alertable.len(),
                        alertable[0].title
                    )
                };

                let _ = handle
                    .notification()
                    .builder()
                    .title("FlareGuard Security Alert")
                    .body(body)
                    .show();
            }
        }

        // Update tray tooltip if present
        if let Some(tray) = handle.tray_by_id("main-tray") {
            let urgent = summary.critical + summary.high;
            let tooltip = if urgent > 0 {
                format!("FlareGuard — {urgent} urgent issue(s)")
            } else {
                "FlareGuard — All clear".to_string()
            };
            let _ = tray.set_tooltip(Some(&tooltip));
        }

        let payload = ScanCompletedPayload {
            summary: summary.clone(),
            new_findings: newly_detected.len(),
        };
        let _ = handle.emit("scan:completed", &payload);
        return Ok(payload);
    }

    Ok(ScanCompletedPayload {
        summary,
        new_findings: newly_detected.len(),
    })
}
