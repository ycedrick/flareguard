use chrono::{Duration, Utc};
use std::sync::Arc;
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::cloudflare::client::CloudflareClient;
use crate::cloudflare::types::{AiGatewayInfo, AiGatewayLogEntry};
use crate::cost::AccountCostForecast;
use crate::db::{
    AccountRecord, AppRecord, AppSettings, AuditEventRecord, DashboardSummary, Database,
    FindingRecord, TokenProfile,
};
use crate::deployments::{self, WorkerDeploymentRecord};
use crate::dns_backup::{self, DnsSnapshotSummary};
use crate::explorer::{
    self, D1QueryResult, KvKeyEntry, KvValueResult, R2ObjectEntry, R2ObjectPreview,
};
use crate::keychain;
use crate::policy::PolicyConfig;
use crate::posture::PostureSnapshot;
use crate::remediation::{self, RemediationHistoryRecord, RemediationPreview, RemediationResult};
use crate::reports;
use crate::rules::{rule_catalog, RuleDefinition};
use crate::scanner::{self, ScanCompletedPayload};
use crate::tail::TailManager;
use crate::updater::{self, UpdateCheckResult};
use crate::uptime::EndpointCheckRecord;
use crate::webhooks::{self, WebhookProfile};
use crate::wrangler::{self, LocalWorkspaceRecord};

pub struct AppState {
    pub db: Arc<Database>,
    pub tail: Arc<TailManager>,
}

#[tauri::command]
pub async fn add_token(
    state: State<'_, AppState>,
    app: AppHandle,
    label: String,
    token: String,
) -> Result<TokenProfile, String> {
    let trimmed_label = label.trim().to_string();
    let trimmed_token = token.trim().to_string();
    if trimmed_label.is_empty() || trimmed_token.is_empty() {
        return Err("Both label and API token are required.".into());
    }

    let client = CloudflareClient::new(trimmed_token.clone());
    let verified = client
        .verify_token()
        .await
        .map_err(|e| format!("Token verification failed: {e}"))?;

    if verified.status != "active" {
        return Err(format!("Token status is '{}', expected 'active'.", verified.status));
    }

    let token_id = Uuid::new_v4().to_string();
    keychain::save_token(&token_id, &trimmed_token)
        .map_err(|e| format!("Failed to store token in OS Keychain: {e}"))?;

    let now = Utc::now().to_rfc3339();
    let profile = TokenProfile {
        id: token_id,
        label: trimmed_label,
        status: verified.status,
        expires_at: verified.expires_on,
        last_verified_at: Some(now.clone()),
        created_at: now,
    };

    state
        .db
        .upsert_token_profile(&profile)
        .map_err(|e| e.to_string())?;

    // Turn off demo mode automatically once a real token is connected
    if let Ok(mut settings) = state.db.get_settings() {
        if settings.demo_mode {
            settings.demo_mode = false;
            let _ = state.db.update_settings(&settings);
        }
    }

    // Trigger immediate scan
    let _ = scanner::run_full_scan(&state.db, Some(&app)).await;
    Ok(profile)
}

#[tauri::command]
pub fn list_tokens(state: State<'_, AppState>) -> Result<Vec<TokenProfile>, String> {
    state.db.list_token_profiles().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_token(
    state: State<'_, AppState>,
    app: AppHandle,
    token_id: String,
) -> Result<(), String> {
    keychain::delete_token(&token_id).map_err(|e| e.to_string())?;
    state
        .db
        .delete_token_profile(&token_id)
        .map_err(|e| e.to_string())?;
    let _ = scanner::run_full_scan(&state.db, Some(&app)).await;
    Ok(())
}

#[tauri::command]
pub async fn set_demo_mode(
    state: State<'_, AppState>,
    app: AppHandle,
    enabled: bool,
) -> Result<ScanCompletedPayload, String> {
    let mut settings = state.db.get_settings().map_err(|e| e.to_string())?;
    settings.demo_mode = enabled;
    state
        .db
        .update_settings(&settings)
        .map_err(|e| e.to_string())?;

    if !enabled {
        let _ = state.db.clear_cached_inventory();
    }
    scanner::run_full_scan(&state.db, Some(&app)).await
}

#[tauri::command]
pub async fn trigger_scan(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<ScanCompletedPayload, String> {
    scanner::run_full_scan(&state.db, Some(&app)).await
}

#[tauri::command]
pub fn get_dashboard_summary(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<DashboardSummary, String> {
    state
        .db
        .get_dashboard_summary(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_findings(
    state: State<'_, AppState>,
    account_id: Option<String>,
    include_triaged: bool,
) -> Result<Vec<FindingRecord>, String> {
    state
        .db
        .list_findings(account_id.as_deref(), include_triaged)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn snooze_finding(
    state: State<'_, AppState>,
    fingerprint: String,
    hours: i64,
    reason: Option<String>,
) -> Result<(), String> {
    let until = (Utc::now() + Duration::hours(hours.max(1))).to_rfc3339();
    state
        .db
        .set_triage(&fingerprint, "snoozed", reason.as_deref(), Some(&until))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ignore_finding(
    state: State<'_, AppState>,
    fingerprint: String,
    reason: String,
) -> Result<(), String> {
    let trimmed = reason.trim();
    if trimmed.is_empty() {
        return Err("Please provide a short reason when ignoring a finding.".into());
    }
    state
        .db
        .set_triage(&fingerprint, "ignored", Some(trimmed), None)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reopen_finding(state: State<'_, AppState>, fingerprint: String) -> Result<(), String> {
    state
        .db
        .clear_triage(&fingerprint)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountRecord>, String> {
    state.db.list_accounts().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_apps(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<AppRecord>, String> {
    state
        .db
        .list_apps(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_rules() -> Vec<RuleDefinition> {
    rule_catalog()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    state
        .db
        .update_settings(&settings)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_cache(state: State<'_, AppState>) -> Result<(), String> {
    state
        .db
        .clear_cached_inventory()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn link_local_workspace(
    state: State<'_, AppState>,
    app: AppHandle,
    path: String,
) -> Result<Vec<LocalWorkspaceRecord>, String> {
    let root = std::path::Path::new(&path);
    if !root.exists() {
        return Err(format!("Path does not exist: {path}"));
    }

    let discovered = if root.is_file() {
        vec![wrangler::parse_wrangler_file(root)?]
    } else {
        wrangler::discover_wrangler_configs(root, 3)
    };

    if discovered.is_empty() {
        return Err(
            "No wrangler.toml, wrangler.jsonc, or wrangler.json files found in that folder."
                .into(),
        );
    }

    for ws in &discovered {
        state
            .db
            .upsert_local_workspace(ws)
            .map_err(|e| e.to_string())?;
    }

    let _ = scanner::run_full_scan(&state.db, Some(&app)).await;
    Ok(discovered)
}

#[tauri::command]
pub fn list_local_workspaces(
    state: State<'_, AppState>,
) -> Result<Vec<LocalWorkspaceRecord>, String> {
    state
        .db
        .list_local_workspaces()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_local_workspace(
    state: State<'_, AppState>,
    app: AppHandle,
    id: String,
) -> Result<(), String> {
    state
        .db
        .delete_local_workspace(&id)
        .map_err(|e| e.to_string())?;
    let _ = scanner::run_full_scan(&state.db, Some(&app)).await;
    Ok(())
}

#[tauri::command]
pub fn export_report(
    state: State<'_, AppState>,
    account_id: Option<String>,
    format: String,
    destination_path: Option<String>,
) -> Result<String, String> {
    let content = match format.as_str() {
        "json" => reports::generate_json_report(&state.db, account_id.as_deref())?,
        _ => reports::generate_markdown_report(&state.db, account_id.as_deref())?,
    };

    if let Some(dest) = destination_path {
        std::fs::write(&dest, &content)
            .map_err(|e| format!("Failed to write report to {dest}: {e}"))?;
    }

    Ok(content)
}

#[tauri::command]
pub fn preview_remediation(
    state: State<'_, AppState>,
    fingerprint: String,
) -> Result<RemediationPreview, String> {
    let finding = state
        .db
        .get_finding_by_fingerprint(&fingerprint)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Finding not found.".to_string())?;
    Ok(remediation::build_remediation_preview(&finding))
}

#[tauri::command]
pub async fn apply_remediation(
    state: State<'_, AppState>,
    app: AppHandle,
    fingerprint: String,
) -> Result<RemediationResult, String> {
    let finding = state
        .db
        .get_finding_by_fingerprint(&fingerprint)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Finding not found.".to_string())?;
    remediation::execute_remediation(&finding, &state.db, &app).await
}

#[tauri::command]
pub fn list_remediation_history(
    state: State<'_, AppState>,
) -> Result<Vec<RemediationHistoryRecord>, String> {
    state
        .db
        .list_remediation_history()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_cost_forecasts(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<AccountCostForecast>, String> {
    state
        .db
        .list_cost_forecasts(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_audit_events(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<AuditEventRecord>, String> {
    state
        .db
        .list_audit_events(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_policy_config(state: State<'_, AppState>) -> Result<PolicyConfig, String> {
    state.db.get_policy_config().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_policy_config(
    state: State<'_, AppState>,
    app: AppHandle,
    policy: PolicyConfig,
) -> Result<ScanCompletedPayload, String> {
    state
        .db
        .update_policy_config(&policy)
        .map_err(|e| e.to_string())?;
    scanner::run_full_scan(&state.db, Some(&app)).await
}

#[tauri::command]
pub fn export_policy_pack(
    state: State<'_, AppState>,
    destination_path: String,
) -> Result<(), String> {
    let policy = state.db.get_policy_config().map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&policy).map_err(|e| e.to_string())?;
    std::fs::write(&destination_path, json)
        .map_err(|e| format!("Failed to write policy pack: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn import_policy_pack(
    state: State<'_, AppState>,
    app: AppHandle,
    source_path: String,
) -> Result<PolicyConfig, String> {
    let raw = std::fs::read_to_string(&source_path)
        .map_err(|e| format!("Failed to read policy file: {e}"))?;
    let policy: PolicyConfig = serde_json::from_str(&raw)
        .map_err(|e| format!("Invalid Policy Pack JSON: {e}"))?;
    state
        .db
        .update_policy_config(&policy)
        .map_err(|e| e.to_string())?;
    let _ = scanner::run_full_scan(&state.db, Some(&app)).await;
    Ok(policy)
}

#[tauri::command]
pub async fn set_account_plan_override(
    state: State<'_, AppState>,
    app: AppHandle,
    account_id: String,
    workers_plan: String,
) -> Result<ScanCompletedPayload, String> {
    let normalized = match workers_plan.as_str() {
        "paid" => "paid",
        "enterprise" => "enterprise",
        _ => "free",
    };
    state
        .db
        .set_account_plan_override(&account_id, normalized)
        .map_err(|e| e.to_string())?;
    scanner::run_full_scan(&state.db, Some(&app)).await
}

#[tauri::command]
pub async fn start_worker_tail(
    state: State<'_, AppState>,
    app: AppHandle,
    account_id: String,
    script_name: String,
) -> Result<(), String> {
    state
        .tail
        .start(Arc::clone(&state.db), app, account_id, script_name)
        .await
}

#[tauri::command]
pub fn stop_worker_tail(state: State<'_, AppState>) {
    state.tail.stop();
}

#[tauri::command]
pub fn list_posture_history(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<PostureSnapshot>, String> {
    state
        .db
        .list_posture_history(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_webhook(
    state: State<'_, AppState>,
    name: String,
    kind: String,
    url: String,
    min_severity: String,
) -> Result<WebhookProfile, String> {
    let trimmed_name = name.trim().to_string();
    let trimmed_url = url.trim().to_string();
    if trimmed_name.is_empty() || !trimmed_url.starts_with("http") {
        return Err("Provide a webhook name and valid http(s) URL.".into());
    }
    let id = Uuid::new_v4().to_string();
    keychain::save_token(&webhooks::keychain_key_for_webhook(&id), &trimmed_url)
        .map_err(|e| format!("Failed to store webhook URL in OS Keychain: {e}"))?;

    let hook = WebhookProfile {
        id,
        name: trimmed_name,
        kind,
        min_severity,
        enabled: true,
        created_at: Utc::now().to_rfc3339(),
    };
    state
        .db
        .upsert_webhook(&hook)
        .map_err(|e| e.to_string())?;
    Ok(hook)
}

#[tauri::command]
pub fn list_webhooks(state: State<'_, AppState>) -> Result<Vec<WebhookProfile>, String> {
    state.db.list_webhooks().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_webhook(
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    state
        .db
        .toggle_webhook(&id, enabled)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_webhook(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _ = keychain::delete_token(&webhooks::keychain_key_for_webhook(&id));
    state.db.delete_webhook(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn test_webhook(state: State<'_, AppState>, id: String) -> Result<String, String> {
    webhooks::send_test_webhook(&state.db, &id).await
}

#[tauri::command]
pub async fn query_d1_readonly(
    state: State<'_, AppState>,
    account_id: String,
    database_name: String,
    sql: String,
) -> Result<D1QueryResult, String> {
    explorer::query_d1_readonly(&state.db, &account_id, &database_name, &sql).await
}

#[tauri::command]
pub async fn list_r2_objects(
    state: State<'_, AppState>,
    account_id: String,
    bucket_name: String,
) -> Result<Vec<R2ObjectEntry>, String> {
    explorer::list_r2_objects(&state.db, &account_id, &bucket_name).await
}

#[tauri::command]
pub async fn preview_r2_object(
    state: State<'_, AppState>,
    account_id: String,
    bucket_name: String,
    key: String,
) -> Result<R2ObjectPreview, String> {
    explorer::preview_r2_object(&state.db, &account_id, &bucket_name, &key).await
}

#[tauri::command]
pub async fn download_r2_object(
    state: State<'_, AppState>,
    account_id: String,
    bucket_name: String,
    key: String,
    destination_path: String,
) -> Result<String, String> {
    explorer::download_r2_object(&state.db, &account_id, &bucket_name, &key, &destination_path).await
}

#[tauri::command]
pub async fn list_worker_deployments(
    state: State<'_, AppState>,
    account_id: String,
    script_name: String,
) -> Result<Vec<WorkerDeploymentRecord>, String> {
    deployments::list_worker_deployments(&state.db, &account_id, &script_name).await
}

#[tauri::command]
pub async fn rollback_worker_deployment(
    state: State<'_, AppState>,
    app: AppHandle,
    account_id: String,
    script_name: String,
    target_version_id: String,
) -> Result<String, String> {
    deployments::rollback_worker_deployment(
        &state.db,
        &app,
        &account_id,
        &script_name,
        &target_version_id,
    )
    .await
}

#[tauri::command]
pub fn list_endpoint_checks(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<EndpointCheckRecord>, String> {
    state
        .db
        .list_endpoint_checks(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_dns_snapshots(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<DnsSnapshotSummary>, String> {
    state
        .db
        .list_dns_snapshots(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_dns_bind(
    state: State<'_, AppState>,
    zone_id: String,
    destination_path: Option<String>,
) -> Result<String, String> {
    let (zone_name, records) = state
        .db
        .get_latest_dns_records(&zone_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No DNS snapshot found for that zone.".to_string())?;
    let bind = dns_backup::export_bind_zone_file(&zone_name, &records);
    if let Some(dest) = destination_path {
        std::fs::write(&dest, &bind)
            .map_err(|e| format!("Failed to write BIND file: {e}"))?;
    }
    Ok(bind)
}

#[tauri::command]
pub fn list_ai_gateways(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> Result<Vec<AiGatewayInfo>, String> {
    state
        .db
        .list_ai_gateways(account_id.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_ai_gateway_logs(
    state: State<'_, AppState>,
    account_id: String,
    gateway_id: String,
) -> Result<Vec<AiGatewayLogEntry>, String> {
    explorer::list_ai_gateway_logs(&state.db, &account_id, &gateway_id).await
}

#[tauri::command]
pub async fn list_kv_keys(
    state: State<'_, AppState>,
    account_id: String,
    namespace_name: String,
    prefix: Option<String>,
) -> Result<Vec<KvKeyEntry>, String> {
    explorer::list_kv_keys(&state.db, &account_id, &namespace_name, prefix.as_deref()).await
}

#[tauri::command]
pub async fn get_kv_value(
    state: State<'_, AppState>,
    account_id: String,
    namespace_name: String,
    key: String,
) -> Result<KvValueResult, String> {
    explorer::get_kv_value(&state.db, &account_id, &namespace_name, &key).await
}

#[tauri::command]
pub async fn check_for_update() -> Result<UpdateCheckResult, String> {
    updater::check_for_update().await
}
