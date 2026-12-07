use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::AppHandle;

use crate::cloudflare::client::CloudflareClient;
use crate::db::{Database, FindingRecord};
use crate::keychain;
use crate::scanner;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemediationPreview {
    pub fingerprint: String,
    pub rule_id: String,
    pub supported: bool,
    pub title: String,
    pub http_method: String,
    pub endpoint: String,
    pub required_scope: String,
    pub current_state: String,
    pub proposed_state: String,
    pub payload: Value,
    pub reversible_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemediationResult {
    pub success: bool,
    pub message: String,
    pub simulated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemediationHistoryRecord {
    pub id: i64,
    pub fingerprint: String,
    pub rule_id: String,
    pub account_id: String,
    pub resource_name: String,
    pub action_summary: String,
    pub status: String,
    pub error_message: Option<String>,
    pub applied_at: String,
}

pub fn build_remediation_preview(finding: &FindingRecord) -> RemediationPreview {
    let acc = &finding.account_id;
    let res_id = if finding.resource_id.is_empty() {
        &finding.resource_name
    } else {
        &finding.resource_id
    };

    match finding.rule_id.as_str() {
        "CF-SEC-001" => RemediationPreview {
            fingerprint: finding.fingerprint.clone(),
            rule_id: finding.rule_id.clone(),
            supported: true,
            title: format!("Disable *.workers.dev route on '{}'", finding.resource_name),
            http_method: "POST".into(),
            endpoint: format!("/accounts/{acc}/workers/scripts/{}/subdomain", finding.resource_name),
            required_scope: "Account → Workers Scripts: Edit".into(),
            current_state: "workers_dev: enabled (true)".into(),
            proposed_state: "workers_dev: disabled (false)".into(),
            payload: json!({ "enabled": false }),
            reversible_note: "Reversible anytime via Dashboard or `workers_dev = true`.".into(),
        },
        "CF-SEC-002" => RemediationPreview {
            fingerprint: finding.fingerprint.clone(),
            rule_id: finding.rule_id.clone(),
            supported: true,
            title: format!("Upgrade SSL/TLS mode on '{}' to Full (Strict)", finding.resource_name),
            http_method: "PATCH".into(),
            endpoint: format!("/zones/{res_id}/settings/ssl"),
            required_scope: "Zone → Zone Settings: Edit".into(),
            current_state: "ssl: off / flexible".into(),
            proposed_state: "ssl: strict (Full Strict)".into(),
            payload: json!({ "value": "strict" }),
            reversible_note: "Ensure your origin serves a valid TLS certificate (Cloudflare Origin CA or Let's Encrypt).".into(),
        },
        "CF-SEC-003" => RemediationPreview {
            fingerprint: finding.fingerprint.clone(),
            rule_id: finding.rule_id.clone(),
            supported: true,
            title: format!("Enable Always Use HTTPS on '{}'", finding.resource_name),
            http_method: "PATCH".into(),
            endpoint: format!("/zones/{res_id}/settings/always_use_https"),
            required_scope: "Zone → Zone Settings: Edit".into(),
            current_state: "always_use_https: off".into(),
            proposed_state: "always_use_https: on".into(),
            payload: json!({ "value": "on" }),
            reversible_note: "Reversible anytime in Zone → SSL/TLS → Edge Certificates.".into(),
        },
        "CF-SEC-004" => RemediationPreview {
            fingerprint: finding.fingerprint.clone(),
            rule_id: finding.rule_id.clone(),
            supported: true,
            title: format!("Raise Minimum TLS Version on '{}' to 1.2", finding.resource_name),
            http_method: "PATCH".into(),
            endpoint: format!("/zones/{res_id}/settings/min_tls_version"),
            required_scope: "Zone → Zone Settings: Edit".into(),
            current_state: "min_tls_version: 1.0 / 1.1".into(),
            proposed_state: "min_tls_version: 1.2".into(),
            payload: json!({ "value": "1.2" }),
            reversible_note: "Supported by all modern browsers and API clients; reversible anytime.".into(),
        },
        "CF-SEC-005" => RemediationPreview {
            fingerprint: finding.fingerprint.clone(),
            rule_id: finding.rule_id.clone(),
            supported: true,
            title: format!("Enable HSTS (safe 6-month max-age) on '{}'", finding.resource_name),
            http_method: "PATCH".into(),
            endpoint: format!("/zones/{res_id}/settings/security_header"),
            required_scope: "Zone → Zone Settings: Edit".into(),
            current_state: "strict_transport_security.enabled: false".into(),
            proposed_state: "enabled: true, max_age: 15552000 (6mo), include_subdomains: false, nosniff: true".into(),
            payload: json!({
                "value": {
                    "strict_transport_security": {
                        "enabled": true,
                        "max_age": 15552000,
                        "include_subdomains": false,
                        "nosniff": true
                    }
                }
            }),
            reversible_note: "Uses safe defaults (no preload, no includeSubDomains) so HTTP subdomains won't break.".into(),
        },
        "CF-SEC-006" => RemediationPreview {
            fingerprint: finding.fingerprint.clone(),
            rule_id: finding.rule_id.clone(),
            supported: true,
            title: format!("Disable public r2.dev access on '{}'", finding.resource_name),
            http_method: "PUT".into(),
            endpoint: format!("/accounts/{acc}/r2/buckets/{}/domains/managed", finding.resource_name),
            required_scope: "Account → Workers R2 Storage: Edit".into(),
            current_state: "r2.dev managed public domain: enabled".into(),
            proposed_state: "r2.dev managed public domain: disabled".into(),
            payload: json!({ "enabled": false }),
            reversible_note: "Reversible anytime under R2 → Bucket → Settings → Public access.".into(),
        },
        "CF-SEC-008" => RemediationPreview {
            fingerprint: finding.fingerprint.clone(),
            rule_id: finding.rule_id.clone(),
            supported: true,
            title: format!("Enable DNSSEC on '{}'", finding.resource_name),
            http_method: "PATCH".into(),
            endpoint: format!("/zones/{res_id}/dnssec"),
            required_scope: "Zone → DNS: Edit".into(),
            current_state: "dnssec: disabled".into(),
            proposed_state: "dnssec: active (pending DS record at registrar)".into(),
            payload: json!({ "status": "active" }),
            reversible_note: "After enabling, copy the DS record from Cloudflare to your domain registrar.".into(),
        },
        _ => RemediationPreview {
            fingerprint: finding.fingerprint.clone(),
            rule_id: finding.rule_id.clone(),
            supported: false,
            title: "Manual remediation required".into(),
            http_method: "".into(),
            endpoint: "".into(),
            required_scope: "".into(),
            current_state: "".into(),
            proposed_state: "".into(),
            payload: json!({}),
            reversible_note: "This finding requires manual review or code/wrangler changes.".into(),
        },
    }
}

pub async fn execute_remediation(
    finding: &FindingRecord,
    db: &Arc<Database>,
    app: &AppHandle,
) -> Result<RemediationResult, String> {
    let preview = build_remediation_preview(finding);
    if !preview.supported {
        return Err("1-click remediation is not supported for this rule.".into());
    }

    let settings = db.get_settings().map_err(|e| e.to_string())?;
    if settings.demo_mode {
        db.mark_finding_resolved(&finding.fingerprint)
            .map_err(|e| e.to_string())?;
        let _ = db.record_remediation(
            &finding.fingerprint,
            &finding.rule_id,
            &finding.account_id,
            &finding.resource_name,
            &preview.title,
            "simulated",
            None,
        );
        return Ok(RemediationResult {
            success: true,
            message: format!("[Demo Mode] Simulated fix: {}", preview.title),
            simulated: true,
        });
    }

    let token_id = db
        .find_token_id_for_account(&finding.account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No connected API token found for this Cloudflare account.".to_string())?;

    let secret = keychain::get_token(&token_id)
        .map_err(|e| format!("Failed to read API token from OS Keychain: {e}"))?;

    let client = CloudflareClient::new(secret);
    match client
        .execute_mutation(&preview.http_method, &preview.endpoint, &preview.payload)
        .await
    {
        Ok(()) => {
            let _ = db.record_remediation(
                &finding.fingerprint,
                &finding.rule_id,
                &finding.account_id,
                &finding.resource_name,
                &preview.title,
                "applied",
                None,
            );
            let _ = scanner::run_full_scan(db, Some(app)).await;
            Ok(RemediationResult {
                success: true,
                message: format!("Applied fix: {}", preview.title),
                simulated: false,
            })
        }
        Err(err) => {
            let err_str = format!(
                "{err}. To use 1-click fixes, ensure your token includes '{}'.",
                preview.required_scope
            );
            let _ = db.record_remediation(
                &finding.fingerprint,
                &finding.rule_id,
                &finding.account_id,
                &finding.resource_name,
                &preview.title,
                "failed",
                Some(&err_str),
            );
            Err(err_str)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Severity;

    fn mock_finding(rule_id: &str) -> FindingRecord {
        FindingRecord {
            fingerprint: "fp-1".into(),
            rule_id: rule_id.into(),
            severity: Severity::Critical,
            category: "security".into(),
            account_id: "acc-1".into(),
            account_name: "Personal".into(),
            app_id: None,
            app_name: None,
            resource_type: "zone".into(),
            resource_id: "zone-123".into(),
            resource_name: "example.com".into(),
            title: "Test".into(),
            description: "Desc".into(),
            why_it_matters: "Why".into(),
            remediation: "Fix".into(),
            dashboard_url: "https://dash.cloudflare.com".into(),
            state: "open".into(),
            first_seen_at: "".into(),
            last_seen_at: "".into(),
            triage_status: None,
            triage_reason: None,
            snoozed_until: None,
        }
    }

    #[test]
    fn generates_dry_run_previews_for_all_7_supported_rules() {
        for rule in [
            "CF-SEC-001",
            "CF-SEC-002",
            "CF-SEC-003",
            "CF-SEC-004",
            "CF-SEC-005",
            "CF-SEC-006",
            "CF-SEC-008",
        ] {
            let prev = build_remediation_preview(&mock_finding(rule));
            assert!(prev.supported, "{rule} should support 1-click remediation");
            assert!(!prev.endpoint.is_empty());
            assert!(!prev.http_method.is_empty());
        }

        let unsupported = build_remediation_preview(&mock_finding("CF-SEC-007"));
        assert!(!unsupported.supported);
    }
}
