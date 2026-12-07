use chrono::{Duration, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::AppHandle;

use crate::db::Database;
use crate::keychain;
use crate::scanner;

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerDeploymentRecord {
    pub id: String,
    pub version_id: String,
    pub percentage: f64,
    pub created_on: String,
    pub author_email: String,
    pub source: String,
    pub is_active: bool,
}

pub async fn list_worker_deployments(
    db: &Database,
    account_id: &str,
    script_name: &str,
) -> Result<Vec<WorkerDeploymentRecord>, String> {
    let settings = db.get_settings().map_err(|e| e.to_string())?;
    if settings.demo_mode {
        let now = Utc::now();
        return Ok(vec![
            WorkerDeploymentRecord {
                id: "dep_demo_03".into(),
                version_id: "v-9f4e2a1b-0003".into(),
                percentage: 100.0,
                created_on: (now - Duration::hours(2)).to_rfc3339(),
                author_email: "ci-bot@workouttracker.dev".into(),
                source: "wrangler".into(),
                is_active: true,
            },
            WorkerDeploymentRecord {
                id: "dep_demo_02".into(),
                version_id: "v-7c1a8b3d-0002".into(),
                percentage: 0.0,
                created_on: (now - Duration::days(2)).to_rfc3339(),
                author_email: "admin@workouttracker.dev".into(),
                source: "wrangler".into(),
                is_active: false,
            },
            WorkerDeploymentRecord {
                id: "dep_demo_01".into(),
                version_id: "v-3e0d9a7c-0001".into(),
                percentage: 0.0,
                created_on: (now - Duration::days(7)).to_rfc3339(),
                author_email: "admin@workouttracker.dev".into(),
                source: "dashboard".into(),
                is_active: false,
            },
        ]);
    }

    let token_id = db
        .find_token_id_for_account(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No API token found for this account.".to_string())?;
    let secret = keychain::get_token(&token_id)
        .map_err(|e| format!("Failed to read token from Keychain: {e}"))?;

    let http = Client::builder()
        .user_agent("FlareGuard/3.5")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!("{CF_API_BASE}/accounts/{account_id}/workers/scripts/{script_name}/deployments");
    let resp = http
        .get(&url)
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!(
            "Cloudflare Deployments API returned HTTP {}.",
            resp.status()
        ));
    }

    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    let arr = body
        .pointer("/result/deployments")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let out = arr
        .into_iter()
        .enumerate()
        .filter_map(|(idx, d)| {
            let id = d.get("id")?.as_str()?.to_string();
            let created_on = d
                .get("created_on")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let author_email = d
                .get("author_email")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string();
            let source = d
                .get("source")
                .and_then(Value::as_str)
                .unwrap_or("api")
                .to_string();
            let first_ver = d.pointer("/versions/0");
            let version_id = first_ver
                .and_then(|v| v.get("version_id"))
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_string();
            let percentage = first_ver
                .and_then(|v| v.get("percentage"))
                .and_then(Value::as_f64)
                .unwrap_or(100.0);
            Some(WorkerDeploymentRecord {
                id,
                version_id,
                percentage,
                created_on,
                author_email,
                source,
                is_active: idx == 0,
            })
        })
        .collect();

    Ok(out)
}

pub async fn rollback_worker_deployment(
    db: &Arc<Database>,
    app: &AppHandle,
    account_id: &str,
    script_name: &str,
    target_version_id: &str,
) -> Result<String, String> {
    let settings = db.get_settings().map_err(|e| e.to_string())?;
    let summary = format!("Rolled back '{script_name}' to version {target_version_id}");

    if settings.demo_mode {
        let _ = db.record_remediation(
            &format!("rollback:{script_name}"),
            "ROLLBACK",
            account_id,
            script_name,
            &summary,
            "simulated",
            None,
        );
        return Ok(format!("[Demo Mode] {summary}"));
    }

    let token_id = db
        .find_token_id_for_account(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No API token found for this account.".to_string())?;
    let secret = keychain::get_token(&token_id)
        .map_err(|e| format!("Failed to read token from Keychain: {e}"))?;

    let http = Client::builder()
        .user_agent("FlareGuard/3.5")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!("{CF_API_BASE}/accounts/{account_id}/workers/scripts/{script_name}/deployments");
    let payload = json!({
        "strategy": "percentage",
        "versions": [{
            "version_id": target_version_id,
            "percentage": 100
        }]
    });

    let resp = http
        .post(&url)
        .bearer_auth(&secret)
        .json(&payload)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        let msg = format!(
            "Rollback failed (HTTP {}). Ensure your token includes 'Workers Scripts: Edit'.",
            resp.status()
        );
        let _ = db.record_remediation(
            &format!("rollback:{script_name}"),
            "ROLLBACK",
            account_id,
            script_name,
            &summary,
            "failed",
            Some(&msg),
        );
        return Err(msg);
    }

    let _ = db.record_remediation(
        &format!("rollback:{script_name}"),
        "ROLLBACK",
        account_id,
        script_name,
        &summary,
        "applied",
        None,
    );
    let _ = scanner::run_full_scan(db, Some(app)).await;
    Ok(summary)
}
