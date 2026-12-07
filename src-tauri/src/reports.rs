use chrono::Utc;
use serde_json::json;

use crate::db::Database;

pub fn generate_markdown_report(
    db: &Database,
    account_id: Option<&str>,
) -> Result<String, String> {
    let summary = db
        .get_dashboard_summary(account_id)
        .map_err(|e| e.to_string())?;
    let accounts = db.list_accounts().map_err(|e| e.to_string())?;
    let apps = db.list_apps(account_id).map_err(|e| e.to_string())?;
    let all_findings = db
        .list_findings(account_id, true)
        .map_err(|e| e.to_string())?;

    let scope_label = account_id
        .and_then(|id| accounts.iter().find(|a| a.id == id).map(|a| a.name.clone()))
        .unwrap_or_else(|| format!("All Accounts ({})", accounts.len()));

    let active: Vec<_> = all_findings
        .iter()
        .filter(|f| f.triage_status.is_none())
        .collect();
    let triaged: Vec<_> = all_findings
        .iter()
        .filter(|f| f.triage_status.is_some())
        .collect();

    let mut md = String::new();
    md.push_str("# FlareGuard Security Posture Report\n\n");
    md.push_str(&format!(
        "- **Generated:** {}\n",
        Utc::now().format("%Y-%m-%d %H:%M UTC")
    ));
    md.push_str(&format!("- **Scope:** {scope_label}\n"));
    md.push_str(&format!(
        "- **Security Posture Score:** **{} / 100 (Grade {})**\n",
        summary.posture_score, summary.posture_grade
    ));
    md.push_str(&format!(
        "- **Apps Monitored:** {}\n\n",
        summary.total_apps
    ));

    md.push_str("## Executive Summary\n\n");
    md.push_str("| Severity | Active Count |\n");
    md.push_str("| :--- | ---: |\n");
    md.push_str(&format!("| Critical | {} |\n", summary.critical));
    md.push_str(&format!("| High | {} |\n", summary.high));
    md.push_str(&format!("| Medium | {} |\n", summary.medium));
    md.push_str(&format!("| Warning | {} |\n", summary.warning));
    md.push_str(&format!(
        "| Snoozed / Ignored | {} |\n\n",
        summary.snoozed_or_ignored
    ));

    md.push_str("## App Inventory\n\n");
    if apps.is_empty() {
        md.push_str("_No apps discovered in this scope._\n\n");
    } else {
        md.push_str("| App | Account | Workers | D1 | R2 | Zones | Open Issues |\n");
        md.push_str("| :--- | :--- | :--- | :--- | :--- | :--- | ---: |\n");
        for app in &apps {
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                app.name,
                app.account_name,
                app.workers.join(", "),
                app.d1_databases.join(", "),
                app.r2_buckets.join(", "),
                app.zones.join(", "),
                app.open_findings
            ));
        }
        md.push('\n');
    }

    md.push_str(&format!("## Active Findings ({})\n\n", active.len()));
    if active.is_empty() {
        md.push_str("All clear — no active findings in this scope.\n\n");
    } else {
        for f in &active {
            md.push_str(&format!(
                "### [{}] `{}` — {}\n",
                f.severity.as_str().to_uppercase(),
                f.rule_id,
                f.title
            ));
            md.push_str(&format!(
                "- **Account:** {} | **App:** {} | **Resource:** `{}` ({})\n",
                f.account_name,
                f.app_name.as_deref().unwrap_or("Account-level"),
                f.resource_name,
                f.resource_type
            ));
            md.push_str(&format!("- **Details:** {}\n", f.description));
            md.push_str(&format!("- **Why it matters:** {}\n", f.why_it_matters));
            md.push_str(&format!("- **Remediation:** {}\n", f.remediation));
            md.push_str(&format!("- **Dashboard:** {}\n\n", f.dashboard_url));
        }
    }

    if !triaged.is_empty() {
        md.push_str(&format!("## Snoozed & Ignored Findings ({})\n\n", triaged.len()));
        md.push_str("| Rule | Resource | Status | Reason |\n");
        md.push_str("| :--- | :--- | :--- | :--- |\n");
        for f in &triaged {
            md.push_str(&format!(
                "| `{}` | `{}` | {} | {} |\n",
                f.rule_id,
                f.resource_name,
                f.triage_status.as_deref().unwrap_or(""),
                f.triage_reason.as_deref().unwrap_or("—")
            ));
        }
        md.push('\n');
    }

    Ok(md)
}

pub fn generate_json_report(db: &Database, account_id: Option<&str>) -> Result<String, String> {
    let summary = db
        .get_dashboard_summary(account_id)
        .map_err(|e| e.to_string())?;
    let accounts = db.list_accounts().map_err(|e| e.to_string())?;
    let apps = db.list_apps(account_id).map_err(|e| e.to_string())?;
    let findings = db
        .list_findings(account_id, true)
        .map_err(|e| e.to_string())?;
    let local_workspaces = db.list_local_workspaces().map_err(|e| e.to_string())?;

    let payload = json!({
        "generated_at": Utc::now().to_rfc3339(),
        "scope_account_id": account_id,
        "summary": summary,
        "accounts": accounts,
        "apps": apps,
        "findings": findings,
        "local_workspaces": local_workspaces,
    });

    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloudflare::mock::demo_snapshots;
    use crate::discovery::discover_apps;
    use crate::rules::evaluate_account;

    #[test]
    fn generates_markdown_and_json_reports() {
        let db = Database::open_in_memory().expect("in-memory db");
        let snapshots = demo_snapshots();
        let (apps, map) = discover_apps(&snapshots[0]);
        let findings = evaluate_account(&snapshots[0], &map, &crate::policy::PolicyConfig::default());

        let accounts = vec![(
            snapshots[0].account.id.clone(),
            snapshots[0].token_id.clone(),
            snapshots[0].account.name.clone(),
            snapshots[0].workers.len(),
            snapshots[0].d1_databases.len(),
            snapshots[0].r2_buckets.len(),
            snapshots[0].zones.len(),
        )];
        db.save_scan_results(&accounts, &apps, &findings)
            .expect("save");

        let md = generate_markdown_report(&db, None).expect("md");
        assert!(md.contains("# FlareGuard Security Posture Report"));
        assert!(md.contains("workout-tracker-api"));
        assert!(md.contains("CF-SEC-001"));

        let json_str = generate_json_report(&db, None).expect("json");
        let parsed: serde_json::Value = serde_json::from_str(&json_str).expect("valid json");
        assert!(parsed.get("summary").is_some());
        assert!(parsed.get("findings").and_then(|v| v.as_array()).unwrap().len() >= 10);
    }
}
