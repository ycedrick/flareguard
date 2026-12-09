pub mod migrations;

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use crate::cloudflare::types::{AuditLogEntry, DnsRecordInfo};
use crate::cost::AccountCostForecast;
use crate::discovery::DiscoveredApp;
use crate::dns_backup::{self, DnsSnapshotSummary};
use crate::policy::PolicyConfig;
use crate::posture::{calculate_posture_score, PostureSnapshot};
use crate::remediation::RemediationHistoryRecord;
use crate::rules::{EvaluatedFinding, Severity};
use crate::uptime::EndpointCheckRecord;
use crate::webhooks::WebhookProfile;
use crate::wrangler::LocalWorkspaceRecord;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenProfile {
    pub id: String,
    pub label: String,
    pub status: String,
    pub expires_at: Option<String>,
    pub last_verified_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountRecord {
    pub id: String,
    pub token_id: String,
    pub name: String,
    pub worker_count: i64,
    pub d1_count: i64,
    pub r2_count: i64,
    pub zone_count: i64,
    pub open_findings: i64,
    pub last_synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRecord {
    pub id: String,
    pub account_id: String,
    pub account_name: String,
    pub name: String,
    pub kind: String,
    pub workers: Vec<String>,
    pub d1_databases: Vec<String>,
    pub r2_buckets: Vec<String>,
    pub kv_namespaces: Vec<String>,
    pub zones: Vec<String>,
    pub domains: Vec<String>,
    pub open_findings: i64,
    pub critical_findings: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FindingRecord {
    pub fingerprint: String,
    pub rule_id: String,
    pub severity: Severity,
    pub category: String,
    pub account_id: String,
    pub account_name: String,
    pub app_id: Option<String>,
    pub app_name: Option<String>,
    pub resource_type: String,
    pub resource_id: String,
    pub resource_name: String,
    pub title: String,
    pub description: String,
    pub why_it_matters: String,
    pub remediation: String,
    pub dashboard_url: String,
    pub state: String,
    pub first_seen_at: String,
    pub last_seen_at: String,
    pub triage_status: Option<String>, // "snoozed" | "ignored"
    pub triage_reason: Option<String>,
    pub snoozed_until: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub poll_interval_minutes: u64,
    pub notify_min_severity: String, // "critical" | "high" | "off"
    pub demo_mode: bool,
    pub theme: String,        // "system" | "dark" | "light"
    pub accent_color: String, // "orange" | "indigo" | "emerald" | "sky" | "rose"
    pub ui_scale: String,     // "compact" | "comfortable" | "large"
    pub font_family: String,  // "sans" | "rounded" | "serif" | "mono"
    pub card_style: String,   // "soft" | "crisp"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEventRecord {
    pub id: String,
    pub account_id: String,
    pub account_name: String,
    pub action_type: String,
    pub actor_email: String,
    pub actor_ip: Option<String>,
    pub interface: Option<String>,
    pub action_result: String,
    pub resource_type: String,
    pub resource_name: Option<String>,
    pub summary: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub is_sensitive: bool,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSummary {
    pub critical: i64,
    pub high: i64,
    pub medium: i64,
    pub warning: i64,
    pub snoozed_or_ignored: i64,
    pub total_accounts: i64,
    pub total_apps: i64,
    pub posture_score: u8,
    pub posture_grade: String,
    pub last_scan_at: Option<String>,
    pub demo_mode: bool,
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let conn = Connection::open_in_memory()?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn upsert_token_profile(&self, profile: &TokenProfile) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"
            INSERT INTO token_profiles (id, label, status, expires_at, last_verified_at, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(id) DO UPDATE SET
                label = excluded.label,
                status = excluded.status,
                expires_at = excluded.expires_at,
                last_verified_at = excluded.last_verified_at
            "#,
            params![
                profile.id,
                profile.label,
                profile.status,
                profile.expires_at,
                profile.last_verified_at,
                profile.created_at
            ],
        )?;
        Ok(())
    }

    pub fn list_token_profiles(&self) -> rusqlite::Result<Vec<TokenProfile>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, label, status, expires_at, last_verified_at, created_at FROM token_profiles ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TokenProfile {
                id: r.get(0)?,
                label: r.get(1)?,
                status: r.get(2)?,
                expires_at: r.get(3)?,
                last_verified_at: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn delete_token_profile(&self, token_id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM token_profiles WHERE id = ?1", [token_id])?;
        conn.execute("DELETE FROM accounts WHERE token_id = ?1", [token_id])?;
        Ok(())
    }

    pub fn clear_cached_inventory(&self) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM accounts", [])?;
        conn.execute("DELETE FROM apps", [])?;
        conn.execute("DELETE FROM findings", [])?;
        conn.execute("DELETE FROM scan_runs", [])?;
        Ok(())
    }

    pub fn save_scan_results(
        &self,
        accounts: &[(String, String, String, usize, usize, usize, usize)], // (id, token_id, name, workers, d1, r2, zones)
        apps: &[DiscoveredApp],
        findings: &[EvaluatedFinding],
    ) -> rusqlite::Result<Vec<EvaluatedFinding>> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        let now = Utc::now().to_rfc3339();

        // Collect existing open fingerprints to detect newly introduced findings
        let mut prev_open: HashSet<String> = HashSet::new();
        {
            let mut stmt = tx.prepare("SELECT fingerprint FROM findings WHERE state = 'open'")?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
            for fp in rows.flatten() {
                prev_open.insert(fp);
            }
        }

        // Replace accounts & apps for the scanned snapshot
        tx.execute("DELETE FROM accounts", [])?;
        for (id, token_id, name, w, d1, r2, z) in accounts {
            tx.execute(
                r#"
                INSERT INTO accounts (id, token_id, name, worker_count, d1_count, r2_count, zone_count, last_synced_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
                params![id, token_id, name, *w as i64, *d1 as i64, *r2 as i64, *z as i64, now],
            )?;
        }

        tx.execute("DELETE FROM apps", [])?;
        for app in apps {
            tx.execute(
                r#"
                INSERT INTO apps (id, account_id, account_name, name, kind, workers_json, d1_json, r2_json, kv_json, zones_json, domains_json, updated_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                "#,
                params![
                    app.id,
                    app.account_id,
                    app.account_name,
                    app.name,
                    app.kind,
                    serde_json::to_string(&app.workers).unwrap_or_default(),
                    serde_json::to_string(&app.d1_databases).unwrap_or_default(),
                    serde_json::to_string(&app.r2_buckets).unwrap_or_default(),
                    serde_json::to_string(&app.kv_namespaces).unwrap_or_default(),
                    serde_json::to_string(&app.zones).unwrap_or_default(),
                    serde_json::to_string(&app.domains).unwrap_or_default(),
                    now
                ],
            )?;
        }

        // Mark all currently open findings as resolved before upserting active ones
        tx.execute("UPDATE findings SET state = 'resolved' WHERE state = 'open'", [])?;

        let mut newly_detected = Vec::new();
        for f in findings {
            let is_new = !prev_open.contains(&f.fingerprint);
            tx.execute(
                r#"
                INSERT INTO findings (
                    fingerprint, rule_id, severity, category,
                    account_id, account_name, app_id, app_name,
                    resource_type, resource_id, resource_name, title, description,
                    why_it_matters, remediation, dashboard_url,
                    state, first_seen_at, last_seen_at
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 'open', ?17, ?17)
                ON CONFLICT(fingerprint) DO UPDATE SET
                    severity = excluded.severity,
                    account_name = excluded.account_name,
                    app_id = excluded.app_id,
                    app_name = excluded.app_name,
                    resource_id = excluded.resource_id,
                    resource_name = excluded.resource_name,
                    title = excluded.title,
                    description = excluded.description,
                    why_it_matters = excluded.why_it_matters,
                    remediation = excluded.remediation,
                    dashboard_url = excluded.dashboard_url,
                    state = 'open',
                    last_seen_at = excluded.last_seen_at
                "#,
                params![
                    f.fingerprint,
                    f.rule_id,
                    f.severity.as_str(),
                    f.category,
                    f.account_id,
                    f.account_name,
                    f.app_id,
                    f.app_name,
                    f.resource_type,
                    f.resource_id,
                    f.resource_name,
                    f.title,
                    f.description,
                    f.why_it_matters,
                    f.remediation,
                    f.dashboard_url,
                    now
                ],
            )?;

            if is_new {
                newly_detected.push(f.clone());
            }
        }

        let new_crit_high = newly_detected
            .iter()
            .filter(|f| matches!(f.severity, Severity::Critical | Severity::High))
            .count() as i64;

        tx.execute(
            r#"
            INSERT INTO scan_runs (started_at, completed_at, status, accounts_scanned, findings_open, new_critical_high)
            VALUES (?1, ?1, 'completed', ?2, ?3, ?4)
            "#,
            params![now, accounts.len() as i64, findings.len() as i64, new_crit_high],
        )?;

        tx.commit()?;
        Ok(newly_detected)
    }

    pub fn list_findings(
        &self,
        account_id: Option<&str>,
        include_triaged: bool,
    ) -> rusqlite::Result<Vec<FindingRecord>> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now();

        let sql = r#"
            SELECT
                f.fingerprint, f.rule_id, f.severity, f.category,
                f.account_id, f.account_name, f.app_id, f.app_name,
                f.resource_type, f.resource_id, f.resource_name, f.title, f.description,
                f.why_it_matters, f.remediation, f.dashboard_url,
                f.state, f.first_seen_at, f.last_seen_at,
                t.status, t.reason, t.snoozed_until
            FROM findings f
            LEFT JOIN finding_triage t ON f.fingerprint = t.fingerprint
            WHERE f.state = 'open'
              AND (?1 IS NULL OR f.account_id = ?1)
        "#;

        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([account_id], |r| {
            let sev_str: String = r.get(2)?;
            Ok(FindingRecord {
                fingerprint: r.get(0)?,
                rule_id: r.get(1)?,
                severity: Severity::from_str(&sev_str),
                category: r.get(3)?,
                account_id: r.get(4)?,
                account_name: r.get(5)?,
                app_id: r.get(6)?,
                app_name: r.get(7)?,
                resource_type: r.get(8)?,
                resource_id: r.get(9)?,
                resource_name: r.get(10)?,
                title: r.get(11)?,
                description: r.get(12)?,
                why_it_matters: r.get(13)?,
                remediation: r.get(14)?,
                dashboard_url: r.get(15)?,
                state: r.get(16)?,
                first_seen_at: r.get(17)?,
                last_seen_at: r.get(18)?,
                triage_status: r.get(19)?,
                triage_reason: r.get(20)?,
                snoozed_until: r.get(21)?,
            })
        })?;

        let mut out = Vec::new();
        for item in rows {
            let mut f = item?;
            // Expire snooze automatically if past snoozed_until
            if f.triage_status.as_deref() == Some("snoozed") {
                if let Some(until) = &f.snoozed_until {
                    if let Ok(dt) = DateTime::parse_from_rfc3339(until) {
                        if dt.with_timezone(&Utc) <= now {
                            f.triage_status = None;
                            f.triage_reason = None;
                            f.snoozed_until = None;
                        }
                    }
                }
            }

            let is_triaged = f.triage_status.is_some();
            if include_triaged || !is_triaged {
                out.push(f);
            }
        }

        out.sort_by(|a, b| {
            a.triage_status
                .is_some()
                .cmp(&b.triage_status.is_some())
                .then_with(|| b.severity.rank().cmp(&a.severity.rank()))
                .then_with(|| a.rule_id.cmp(&b.rule_id))
        });
        Ok(out)
    }

    pub fn set_triage(
        &self,
        fingerprint: &str,
        status: &str,
        reason: Option<&str>,
        snoozed_until: Option<&str>,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            r#"
            INSERT INTO finding_triage (fingerprint, status, reason, snoozed_until, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(fingerprint) DO UPDATE SET
                status = excluded.status,
                reason = excluded.reason,
                snoozed_until = excluded.snoozed_until,
                updated_at = excluded.updated_at
            "#,
            params![fingerprint, status, reason, snoozed_until, now],
        )?;
        Ok(())
    }

    pub fn clear_triage(&self, fingerprint: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM finding_triage WHERE fingerprint = ?1",
            [fingerprint],
        )?;
        Ok(())
    }

    pub fn list_accounts(&self) -> rusqlite::Result<Vec<AccountRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT
                a.id, a.token_id, a.name, a.worker_count, a.d1_count, a.r2_count, a.zone_count, a.last_synced_at,
                (
                    SELECT COUNT(*) FROM findings f
                    LEFT JOIN finding_triage t ON f.fingerprint = t.fingerprint
                    WHERE f.account_id = a.id AND f.state = 'open' AND t.fingerprint IS NULL
                ) AS open_findings
            FROM accounts a
            ORDER BY a.name ASC
            "#,
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(AccountRecord {
                id: r.get(0)?,
                token_id: r.get(1)?,
                name: r.get(2)?,
                worker_count: r.get(3)?,
                d1_count: r.get(4)?,
                r2_count: r.get(5)?,
                zone_count: r.get(6)?,
                last_synced_at: r.get(7)?,
                open_findings: r.get(8)?,
            })
        })?;
        rows.collect()
    }

    pub fn list_apps(&self, account_id: Option<&str>) -> rusqlite::Result<Vec<AppRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT
                a.id, a.account_id, a.account_name, a.name, a.kind,
                a.workers_json, a.d1_json, a.r2_json, a.kv_json, a.zones_json, a.domains_json, a.updated_at,
                (
                    SELECT COUNT(*) FROM findings f
                    LEFT JOIN finding_triage t ON f.fingerprint = t.fingerprint
                    WHERE f.app_id = a.id AND f.state = 'open' AND t.fingerprint IS NULL
                ) AS open_findings,
                (
                    SELECT COUNT(*) FROM findings f
                    LEFT JOIN finding_triage t ON f.fingerprint = t.fingerprint
                    WHERE f.app_id = a.id AND f.state = 'open' AND f.severity = 'critical' AND t.fingerprint IS NULL
                ) AS critical_findings
            FROM apps a
            WHERE (?1 IS NULL OR a.account_id = ?1)
            ORDER BY (a.kind = 'standalone') ASC, critical_findings DESC, open_findings DESC, a.name ASC
            "#,
        )?;
        let rows = stmt.query_map([account_id], |r| {
            let workers_json: String = r.get(5)?;
            let d1_json: String = r.get(6)?;
            let r2_json: String = r.get(7)?;
            let kv_json: String = r.get(8)?;
            let zones_json: String = r.get(9)?;
            let domains_json: String = r.get(10)?;
            Ok(AppRecord {
                id: r.get(0)?,
                account_id: r.get(1)?,
                account_name: r.get(2)?,
                name: r.get(3)?,
                kind: r.get(4)?,
                workers: serde_json::from_str(&workers_json).unwrap_or_default(),
                d1_databases: serde_json::from_str(&d1_json).unwrap_or_default(),
                r2_buckets: serde_json::from_str(&r2_json).unwrap_or_default(),
                kv_namespaces: serde_json::from_str(&kv_json).unwrap_or_default(),
                zones: serde_json::from_str(&zones_json).unwrap_or_default(),
                domains: serde_json::from_str(&domains_json).unwrap_or_default(),
                updated_at: r.get(11)?,
                open_findings: r.get(12)?,
                critical_findings: r.get(13)?,
            })
        })?;
        rows.collect()
    }

    pub fn get_settings(&self) -> rusqlite::Result<AppSettings> {
        let conn = self.conn.lock().unwrap();
        let get_val = |k: &str| -> Option<String> {
            conn.query_row("SELECT value FROM app_settings WHERE key = ?1", [k], |r| {
                r.get(0)
            })
            .optional()
            .ok()
            .flatten()
        };

        let poll_interval_minutes = get_val("poll_interval_minutes")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(15);
        let notify_min_severity =
            get_val("notify_min_severity").unwrap_or_else(|| "high".to_string());
        let demo_mode = get_val("demo_mode").as_deref() == Some("true");
        let theme = get_val("theme").unwrap_or_else(|| "system".to_string());
        let accent_color = get_val("accent_color").unwrap_or_else(|| "orange".to_string());
        let ui_scale = get_val("ui_scale").unwrap_or_else(|| "comfortable".to_string());
        let font_family = get_val("font_family").unwrap_or_else(|| "sans".to_string());
        let card_style = get_val("card_style").unwrap_or_else(|| "soft".to_string());

        Ok(AppSettings {
            poll_interval_minutes,
            notify_min_severity,
            demo_mode,
            theme,
            accent_color,
            ui_scale,
            font_family,
            card_style,
        })
    }

    pub fn update_settings(&self, settings: &AppSettings) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let pairs = [
            ("poll_interval_minutes", settings.poll_interval_minutes.to_string()),
            ("notify_min_severity", settings.notify_min_severity.clone()),
            ("demo_mode", settings.demo_mode.to_string()),
            ("theme", settings.theme.clone()),
            ("accent_color", settings.accent_color.clone()),
            ("ui_scale", settings.ui_scale.clone()),
            ("font_family", settings.font_family.clone()),
            ("card_style", settings.card_style.clone()),
        ];
        for (k, v) in pairs {
            conn.execute(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )?;
        }
        Ok(())
    }

    pub fn get_dashboard_summary(
        &self,
        account_id: Option<&str>,
    ) -> rusqlite::Result<DashboardSummary> {
        let findings = self.list_findings(account_id, true)?;
        let mut critical = 0;
        let mut high = 0;
        let mut medium = 0;
        let mut warning = 0;
        let mut snoozed_or_ignored = 0;

        for f in findings {
            if f.triage_status.is_some() {
                snoozed_or_ignored += 1;
            } else {
                match f.severity {
                    Severity::Critical => critical += 1,
                    Severity::High => high += 1,
                    Severity::Medium => medium += 1,
                    Severity::Warning => warning += 1,
                }
            }
        }

        let settings = self.get_settings()?;
        let conn = self.conn.lock().unwrap();
        let total_accounts: i64 =
            conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
        let total_apps: i64 = conn.query_row(
            "SELECT COUNT(*) FROM apps WHERE (?1 IS NULL OR account_id = ?1)",
            [account_id],
            |r| r.get(0),
        )?;
        let last_scan_at: Option<String> = conn
            .query_row(
                "SELECT completed_at FROM scan_runs WHERE status = 'completed' ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .flatten();

        let (posture_score, posture_grade) =
            calculate_posture_score(critical, high, medium, warning);

        Ok(DashboardSummary {
            critical,
            high,
            medium,
            warning,
            snoozed_or_ignored,
            total_accounts,
            total_apps,
            posture_score,
            posture_grade,
            last_scan_at,
            demo_mode: settings.demo_mode,
        })
    }

    pub fn upsert_local_workspace(&self, ws: &LocalWorkspaceRecord) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let workers_dev_int: Option<i64> = ws.workers_dev.map(|b| if b { 1 } else { 0 });
        conn.execute(
            r#"
            INSERT INTO local_workspaces (
                id, name, root_path, config_path, worker_name,
                workers_dev, d1_json, r2_json, vars_json, last_parsed_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(config_path) DO UPDATE SET
                name = excluded.name,
                root_path = excluded.root_path,
                worker_name = excluded.worker_name,
                workers_dev = excluded.workers_dev,
                d1_json = excluded.d1_json,
                r2_json = excluded.r2_json,
                vars_json = excluded.vars_json,
                last_parsed_at = excluded.last_parsed_at
            "#,
            params![
                ws.id,
                ws.name,
                ws.root_path,
                ws.config_path,
                ws.worker_name,
                workers_dev_int,
                serde_json::to_string(&ws.d1_bindings).unwrap_or_default(),
                serde_json::to_string(&ws.r2_bindings).unwrap_or_default(),
                serde_json::to_string(&ws.plain_vars).unwrap_or_default(),
                ws.last_parsed_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_local_workspaces(&self) -> rusqlite::Result<Vec<LocalWorkspaceRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT id, name, root_path, config_path, worker_name,
                   workers_dev, d1_json, r2_json, vars_json, last_parsed_at
            FROM local_workspaces
            ORDER BY worker_name ASC
            "#,
        )?;
        let rows = stmt.query_map([], |r| {
            let wdev: Option<i64> = r.get(5)?;
            let d1_json: String = r.get(6)?;
            let r2_json: String = r.get(7)?;
            let vars_json: String = r.get(8)?;
            Ok(LocalWorkspaceRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                root_path: r.get(2)?,
                config_path: r.get(3)?,
                worker_name: r.get(4)?,
                workers_dev: wdev.map(|v| v != 0),
                d1_bindings: serde_json::from_str(&d1_json).unwrap_or_default(),
                r2_bindings: serde_json::from_str(&r2_json).unwrap_or_default(),
                plain_vars: serde_json::from_str(&vars_json).unwrap_or_default(),
                last_parsed_at: r.get(9)?,
            })
        })?;
        rows.collect()
    }

    pub fn delete_local_workspace(&self, id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM local_workspaces WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn get_finding_by_fingerprint(
        &self,
        fingerprint: &str,
    ) -> rusqlite::Result<Option<FindingRecord>> {
        let all = self.list_findings(None, true)?;
        Ok(all.into_iter().find(|f| f.fingerprint == fingerprint))
    }

    pub fn mark_finding_resolved(&self, fingerprint: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE findings SET state = 'resolved' WHERE fingerprint = ?1",
            [fingerprint],
        )?;
        Ok(())
    }

    pub fn find_token_id_for_account(&self, account_id: &str) -> rusqlite::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT token_id FROM accounts WHERE id = ?1",
            [account_id],
            |r| r.get(0),
        )
        .optional()
    }

    pub fn record_remediation(
        &self,
        fingerprint: &str,
        rule_id: &str,
        account_id: &str,
        resource_name: &str,
        action_summary: &str,
        status: &str,
        error_message: Option<&str>,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            r#"
            INSERT INTO remediation_history (
                fingerprint, rule_id, account_id, resource_name,
                action_summary, status, error_message, applied_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            "#,
            params![
                fingerprint,
                rule_id,
                account_id,
                resource_name,
                action_summary,
                status,
                error_message,
                now
            ],
        )?;
        Ok(())
    }

    pub fn list_remediation_history(&self) -> rusqlite::Result<Vec<RemediationHistoryRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT id, fingerprint, rule_id, account_id, resource_name,
                   action_summary, status, error_message, applied_at
            FROM remediation_history
            ORDER BY id DESC
            LIMIT 50
            "#,
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(RemediationHistoryRecord {
                id: r.get(0)?,
                fingerprint: r.get(1)?,
                rule_id: r.get(2)?,
                account_id: r.get(3)?,
                resource_name: r.get(4)?,
                action_summary: r.get(5)?,
                status: r.get(6)?,
                error_message: r.get(7)?,
                applied_at: r.get(8)?,
            })
        })?;
        rows.collect()
    }

    pub fn save_cost_forecasts(&self, forecasts: &[AccountCostForecast]) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM cost_forecasts", [])?;
        for f in forecasts {
            tx.execute(
                "INSERT INTO cost_forecasts (account_id, account_name, forecast_json, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![
                    f.account_id,
                    f.account_name,
                    serde_json::to_string(f).unwrap_or_default(),
                    f.updated_at
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_cost_forecasts(
        &self,
        account_id: Option<&str>,
    ) -> rusqlite::Result<Vec<AccountCostForecast>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT forecast_json FROM cost_forecasts WHERE (?1 IS NULL OR account_id = ?1) ORDER BY account_name ASC",
        )?;
        let rows = stmt.query_map([account_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(parsed) = serde_json::from_str::<AccountCostForecast>(&row?) {
                out.push(parsed);
            }
        }
        Ok(out)
    }

    pub fn save_audit_events(
        &self,
        events: &[(String, String, AuditLogEntry)],
    ) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM audit_events", [])?;
        for (acc_id, acc_name, e) in events {
            tx.execute(
                r#"
                INSERT OR REPLACE INTO audit_events (
                    id, account_id, account_name, action_type,
                    actor_email, actor_ip, interface, action_result,
                    resource_type, resource_name, summary, old_value, new_value,
                    is_sensitive, occurred_at
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                "#,
                params![
                    e.id,
                    acc_id,
                    acc_name,
                    e.action_type,
                    e.actor_email,
                    e.actor_ip,
                    e.interface,
                    e.action_result,
                    e.resource_type,
                    e.resource_name,
                    e.summary,
                    e.old_value,
                    e.new_value,
                    if e.is_sensitive { 1 } else { 0 },
                    e.occurred_at
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_audit_events(
        &self,
        account_id: Option<&str>,
    ) -> rusqlite::Result<Vec<AuditEventRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT id, account_id, account_name, action_type, actor_email,
                   actor_ip, interface, action_result,
                   resource_type, resource_name, summary, old_value, new_value,
                   is_sensitive, occurred_at
            FROM audit_events
            WHERE (?1 IS NULL OR account_id = ?1)
            ORDER BY occurred_at DESC
            LIMIT 200
            "#,
        )?;
        let rows = stmt.query_map([account_id], |r| {
            let sens: i64 = r.get(13)?;
            Ok(AuditEventRecord {
                id: r.get(0)?,
                account_id: r.get(1)?,
                account_name: r.get(2)?,
                action_type: r.get(3)?,
                actor_email: r.get(4)?,
                actor_ip: r.get(5)?,
                interface: r.get(6)?,
                action_result: r.get(7)?,
                resource_type: r.get(8)?,
                resource_name: r.get(9)?,
                summary: r.get(10)?,
                old_value: r.get(11)?,
                new_value: r.get(12)?,
                is_sensitive: sens != 0,
                occurred_at: r.get(14)?,
            })
        })?;
        rows.collect()
    }

    pub fn set_account_plan_override(
        &self,
        account_id: &str,
        workers_plan: &str,
    ) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            r#"
            INSERT INTO account_plan_overrides (account_id, workers_plan, updated_at)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(account_id) DO UPDATE SET
                workers_plan = excluded.workers_plan,
                updated_at = excluded.updated_at
            "#,
            params![account_id, workers_plan, now],
        )?;
        Ok(())
    }

    pub fn get_account_plan_override(&self, account_id: &str) -> rusqlite::Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT workers_plan FROM account_plan_overrides WHERE account_id = ?1",
            [account_id],
            |r| r.get(0),
        )
        .optional()
    }

    pub fn get_policy_config(&self) -> rusqlite::Result<PolicyConfig> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = 'policy_config_json'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw
            .and_then(|s| serde_json::from_str::<PolicyConfig>(&s).ok())
            .unwrap_or_default())
    }

    pub fn update_policy_config(&self, policy: &PolicyConfig) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        let json = serde_json::to_string(policy).unwrap_or_default();
        conn.execute(
            "INSERT INTO app_settings (key, value) VALUES ('policy_config_json', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [json],
        )?;
        Ok(())
    }

    pub fn upsert_posture_snapshot(&self, snap: &PostureSnapshot) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"
            INSERT INTO posture_snapshots (
                date, account_id, score, grade, critical, high, medium, warning, projected_monthly_usd
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(date, account_id) DO UPDATE SET
                score = excluded.score,
                grade = excluded.grade,
                critical = excluded.critical,
                high = excluded.high,
                medium = excluded.medium,
                warning = excluded.warning,
                projected_monthly_usd = excluded.projected_monthly_usd
            "#,
            params![
                snap.date,
                snap.account_id,
                snap.score as i64,
                snap.grade,
                snap.critical,
                snap.high,
                snap.medium,
                snap.warning,
                snap.projected_monthly_usd,
            ],
        )?;
        Ok(())
    }

    pub fn list_posture_history(
        &self,
        account_id: Option<&str>,
    ) -> rusqlite::Result<Vec<PostureSnapshot>> {
        let conn = self.conn.lock().unwrap();
        let target_acc = account_id.unwrap_or("__all__");
        let mut stmt = conn.prepare(
            r#"
            SELECT date, account_id, score, grade, critical, high, medium, warning, projected_monthly_usd
            FROM posture_snapshots
            WHERE account_id = ?1
            ORDER BY date ASC
            LIMIT 30
            "#,
        )?;
        let rows = stmt.query_map([target_acc], |r| {
            let s: i64 = r.get(2)?;
            Ok(PostureSnapshot {
                date: r.get(0)?,
                account_id: r.get(1)?,
                score: s.clamp(0, 100) as u8,
                grade: r.get(3)?,
                critical: r.get(4)?,
                high: r.get(5)?,
                medium: r.get(6)?,
                warning: r.get(7)?,
                projected_monthly_usd: r.get(8)?,
            })
        })?;
        rows.collect()
    }

    pub fn upsert_webhook(&self, hook: &WebhookProfile) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            r#"
            INSERT INTO alert_webhooks (id, name, kind, min_severity, enabled, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                min_severity = excluded.min_severity,
                enabled = excluded.enabled
            "#,
            params![
                hook.id,
                hook.name,
                hook.kind,
                hook.min_severity,
                if hook.enabled { 1 } else { 0 },
                hook.created_at
            ],
        )?;
        Ok(())
    }

    pub fn list_webhooks(&self) -> rusqlite::Result<Vec<WebhookProfile>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, name, kind, min_severity, enabled, created_at FROM alert_webhooks ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let en: i64 = r.get(4)?;
            Ok(WebhookProfile {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                min_severity: r.get(3)?,
                enabled: en != 0,
                created_at: r.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn toggle_webhook(&self, id: &str, enabled: bool) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE alert_webhooks SET enabled = ?1 WHERE id = ?2",
            params![if enabled { 1 } else { 0 }, id],
        )?;
        Ok(())
    }

    pub fn delete_webhook(&self, id: &str) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM alert_webhooks WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn save_endpoint_checks(&self, checks: &[EndpointCheckRecord]) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM endpoint_checks", [])?;
        for c in checks {
            tx.execute(
                r#"
                INSERT INTO endpoint_checks (
                    domain, account_id, account_name, status_code, latency_ms, ok, error_message, checked_at
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
                params![
                    c.domain,
                    c.account_id,
                    c.account_name,
                    c.status_code.map(|v| v as i64),
                    c.latency_ms as i64,
                    if c.ok { 1 } else { 0 },
                    c.error_message,
                    c.checked_at,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_endpoint_checks(
        &self,
        account_id: Option<&str>,
    ) -> rusqlite::Result<Vec<EndpointCheckRecord>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT domain, account_id, account_name, status_code, latency_ms, ok, error_message, checked_at
            FROM endpoint_checks
            WHERE (?1 IS NULL OR account_id = ?1)
            ORDER BY ok ASC, domain ASC
            "#,
        )?;
        let rows = stmt.query_map([account_id], |r| {
            let code: Option<i64> = r.get(3)?;
            let lat: i64 = r.get(4)?;
            let ok_int: i64 = r.get(5)?;
            Ok(EndpointCheckRecord {
                domain: r.get(0)?,
                account_id: r.get(1)?,
                account_name: r.get(2)?,
                status_code: code.map(|v| v as u16),
                latency_ms: lat.max(0) as u64,
                ok: ok_int != 0,
                error_message: r.get(6)?,
                checked_at: r.get(7)?,
            })
        })?;
        rows.collect()
    }

    pub fn save_dns_snapshot_if_changed(
        &self,
        zone_id: &str,
        zone_name: &str,
        account_id: &str,
        account_name: &str,
        records: &[DnsRecordInfo],
    ) -> rusqlite::Result<()> {
        let hash = dns_backup::hash_dns_records(records);
        let conn = self.conn.lock().unwrap();
        let last_hash: Option<String> = conn
            .query_row(
                "SELECT content_hash FROM dns_snapshots WHERE zone_id = ?1 ORDER BY id DESC LIMIT 1",
                [zone_id],
                |r| r.get(0),
            )
            .optional()?;

        if last_hash.as_deref() == Some(hash.as_str()) {
            return Ok(());
        }

        let now = Utc::now().to_rfc3339();
        let records_json = serde_json::to_string(records).unwrap_or_else(|_| "[]".into());
        conn.execute(
            r#"
            INSERT INTO dns_snapshots (zone_id, zone_name, account_id, account_name, content_hash, records_json, captured_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
            params![zone_id, zone_name, account_id, account_name, hash, records_json, now],
        )?;
        Ok(())
    }

    pub fn list_dns_snapshots(
        &self,
        account_id: Option<&str>,
    ) -> rusqlite::Result<Vec<DnsSnapshotSummary>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT DISTINCT zone_id, zone_name, account_id, account_name
            FROM dns_snapshots
            WHERE (?1 IS NULL OR account_id = ?1)
            ORDER BY zone_name ASC
            "#,
        )?;
        let zones: Vec<(String, String, String, String)> = stmt
            .query_map([account_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;

        let mut out = Vec::new();
        for (zone_id, zone_name, acc_id, acc_name) in zones {
            let snapshot_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM dns_snapshots WHERE zone_id = ?1",
                [&zone_id],
                |r| r.get(0),
            )?;

            let mut hist_stmt = conn.prepare(
                "SELECT records_json, captured_at FROM dns_snapshots WHERE zone_id = ?1 ORDER BY id DESC LIMIT 2",
            )?;
            let snaps: Vec<(String, String)> = hist_stmt
                .query_map([&zone_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;

            if let Some((curr_json, captured_at)) = snaps.first() {
                let curr_recs: Vec<DnsRecordInfo> =
                    serde_json::from_str(curr_json).unwrap_or_default();
                let recent_diff = if let Some((prev_json, _)) = snaps.get(1) {
                    let prev_recs: Vec<DnsRecordInfo> =
                        serde_json::from_str(prev_json).unwrap_or_default();
                    dns_backup::compute_dns_diff(&prev_recs, &curr_recs)
                } else {
                    vec![]
                };

                out.push(DnsSnapshotSummary {
                    zone_id,
                    zone_name,
                    account_id: acc_id,
                    account_name: acc_name,
                    record_count: curr_recs.len(),
                    snapshot_count,
                    last_changed_at: captured_at.clone(),
                    recent_diff,
                });
            }
        }
        Ok(out)
    }

    pub fn get_latest_dns_records(
        &self,
        zone_id: &str,
    ) -> rusqlite::Result<Option<(String, Vec<DnsRecordInfo>)>> {
        let conn = self.conn.lock().unwrap();
        let row: Option<(String, String)> = conn
            .query_row(
                "SELECT zone_name, records_json FROM dns_snapshots WHERE zone_id = ?1 ORDER BY id DESC LIMIT 1",
                [zone_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row.map(|(name, json)| {
            let recs: Vec<DnsRecordInfo> = serde_json::from_str(&json).unwrap_or_default();
            (name, recs)
        }))
    }

    pub fn save_ai_gateways(
        &self,
        gateways: &[crate::cloudflare::types::AiGatewayInfo],
    ) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM ai_gateways", [])?;
        let now = Utc::now().to_rfc3339();
        for gw in gateways {
            let payload_json = serde_json::to_string(gw).unwrap_or_else(|_| "{}".into());
            tx.execute(
                r#"
                INSERT INTO ai_gateways (id, account_id, payload_json, updated_at)
                VALUES (?1, ?2, ?3, ?4)
                "#,
                params![gw.id, gw.account_id, payload_json, now],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_ai_gateways(
        &self,
        account_id: Option<&str>,
    ) -> rusqlite::Result<Vec<crate::cloudflare::types::AiGatewayInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            r#"
            SELECT payload_json
            FROM ai_gateways
            WHERE (?1 IS NULL OR account_id = ?1)
            ORDER BY id ASC
            "#,
        )?;
        let rows = stmt.query_map([account_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(json) = row {
                if let Ok(gw) = serde_json::from_str(&json) {
                    out.push(gw);
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloudflare::mock::demo_snapshots;
    use crate::discovery::discover_apps;
    use crate::rules::evaluate_account;
    use chrono::Duration;

    #[test]
    fn persists_findings_and_triage_across_rescans() {
        let db = Database::open_in_memory().expect("in-memory db");
        let snapshots = demo_snapshots();
        let (apps, map) = discover_apps(&snapshots[0]);
        let findings = evaluate_account(&snapshots[0], &map, &PolicyConfig::default());

        let accounts = vec![(
            snapshots[0].account.id.clone(),
            snapshots[0].token_id.clone(),
            snapshots[0].account.name.clone(),
            snapshots[0].workers.len(),
            snapshots[0].d1_databases.len(),
            snapshots[0].r2_buckets.len(),
            snapshots[0].zones.len(),
        )];

        let newly_detected = db
            .save_scan_results(&accounts, &apps, &findings)
            .expect("first save");
        assert_eq!(newly_detected.len(), findings.len());

        // Second identical scan should produce 0 newly detected findings
        let second_new = db
            .save_scan_results(&accounts, &apps, &findings)
            .expect("second save");
        assert!(second_new.is_empty());

        // Ignore the first finding and verify it is excluded from active findings
        let target_fp = findings[0].fingerprint.clone();
        db.set_triage(&target_fp, "ignored", Some("Intentionally public"), None)
            .expect("ignore");

        let active = db.list_findings(None, false).expect("active");
        assert!(!active.iter().any(|f| f.fingerprint == target_fp));

        let with_triaged = db.list_findings(None, true).expect("all");
        let ignored = with_triaged
            .iter()
            .find(|f| f.fingerprint == target_fp)
            .expect("should still appear when include_triaged=true");
        assert_eq!(ignored.triage_status.as_deref(), Some("ignored"));
        assert_eq!(ignored.triage_reason.as_deref(), Some("Intentionally public"));

        // Expired snooze should automatically resurface
        let second_fp = findings[1].fingerprint.clone();
        let past = (Utc::now() - Duration::hours(1)).to_rfc3339();
        db.set_triage(&second_fp, "snoozed", None, Some(&past))
            .expect("expired snooze");
        let active_after = db.list_findings(None, false).expect("active after");
        assert!(active_after.iter().any(|f| f.fingerprint == second_fp));
    }

    #[test]
    fn persists_personalization_settings_with_comfortable_defaults() {
        let db = Database::open_in_memory().expect("in-memory db");
        let defaults = db.get_settings().expect("defaults");
        assert_eq!(defaults.theme, "system");
        assert_eq!(defaults.accent_color, "orange");
        assert_eq!(defaults.ui_scale, "comfortable");
        assert_eq!(defaults.font_family, "sans");
        assert_eq!(defaults.card_style, "soft");

        let custom = AppSettings {
            poll_interval_minutes: 30,
            notify_min_severity: "critical".into(),
            demo_mode: true,
            theme: "light".into(),
            accent_color: "indigo".into(),
            ui_scale: "large".into(),
            font_family: "rounded".into(),
            card_style: "crisp".into(),
        };
        db.update_settings(&custom).expect("update");

        let loaded = db.get_settings().expect("loaded");
        assert_eq!(loaded.theme, "light");
        assert_eq!(loaded.accent_color, "indigo");
        assert_eq!(loaded.ui_scale, "large");
        assert_eq!(loaded.font_family, "rounded");
        assert_eq!(loaded.card_style, "crisp");
        assert_eq!(loaded.poll_interval_minutes, 30);
    }
}
