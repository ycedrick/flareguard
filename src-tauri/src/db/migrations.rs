use rusqlite::Connection;

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS token_profiles (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    status TEXT NOT NULL,
    expires_at TEXT,
    last_verified_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    token_id TEXT NOT NULL,
    name TEXT NOT NULL,
    worker_count INTEGER NOT NULL DEFAULT 0,
    d1_count INTEGER NOT NULL DEFAULT 0,
    r2_count INTEGER NOT NULL DEFAULT 0,
    zone_count INTEGER NOT NULL DEFAULT 0,
    last_synced_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS apps (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    account_name TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    workers_json TEXT NOT NULL,
    d1_json TEXT NOT NULL,
    r2_json TEXT NOT NULL,
    zones_json TEXT NOT NULL,
    domains_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS findings (
    fingerprint TEXT PRIMARY KEY,
    rule_id TEXT NOT NULL,
    severity TEXT NOT NULL,
    category TEXT NOT NULL,
    account_id TEXT NOT NULL,
    account_name TEXT NOT NULL,
    app_id TEXT,
    app_name TEXT,
    resource_type TEXT NOT NULL,
    resource_name TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    why_it_matters TEXT NOT NULL,
    remediation TEXT NOT NULL,
    dashboard_url TEXT NOT NULL,
    state TEXT NOT NULL,
    first_seen_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS finding_triage (
    fingerprint TEXT PRIMARY KEY,
    status TEXT NOT NULL,
    reason TEXT,
    snoozed_until TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS scan_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at TEXT NOT NULL,
    completed_at TEXT,
    status TEXT NOT NULL,
    accounts_scanned INTEGER NOT NULL DEFAULT 0,
    findings_open INTEGER NOT NULL DEFAULT 0,
    new_critical_high INTEGER NOT NULL DEFAULT 0,
    error_message TEXT
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS local_workspaces (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    root_path TEXT NOT NULL,
    config_path TEXT NOT NULL UNIQUE,
    worker_name TEXT NOT NULL,
    workers_dev INTEGER,
    d1_json TEXT NOT NULL,
    r2_json TEXT NOT NULL,
    vars_json TEXT NOT NULL,
    last_parsed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS remediation_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    fingerprint TEXT NOT NULL,
    rule_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    resource_name TEXT NOT NULL,
    action_summary TEXT NOT NULL,
    status TEXT NOT NULL,
    error_message TEXT,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cost_forecasts (
    account_id TEXT PRIMARY KEY,
    account_name TEXT NOT NULL,
    forecast_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_events (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    account_name TEXT NOT NULL,
    action_type TEXT NOT NULL,
    actor_email TEXT NOT NULL,
    actor_ip TEXT,
    interface TEXT,
    action_result TEXT NOT NULL DEFAULT 'success',
    resource_type TEXT NOT NULL,
    resource_name TEXT,
    summary TEXT NOT NULL,
    old_value TEXT,
    new_value TEXT,
    is_sensitive INTEGER NOT NULL DEFAULT 0,
    occurred_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS account_plan_overrides (
    account_id TEXT PRIMARY KEY,
    workers_plan TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS posture_snapshots (
    date TEXT NOT NULL,
    account_id TEXT NOT NULL,
    score INTEGER NOT NULL,
    grade TEXT NOT NULL,
    critical INTEGER NOT NULL DEFAULT 0,
    high INTEGER NOT NULL DEFAULT 0,
    medium INTEGER NOT NULL DEFAULT 0,
    warning INTEGER NOT NULL DEFAULT 0,
    projected_monthly_usd REAL NOT NULL DEFAULT 0.0,
    PRIMARY KEY (date, account_id)
);

CREATE TABLE IF NOT EXISTS alert_webhooks (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    min_severity TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS endpoint_checks (
    domain TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    account_name TEXT NOT NULL,
    status_code INTEGER,
    latency_ms INTEGER NOT NULL DEFAULT 0,
    ok INTEGER NOT NULL DEFAULT 1,
    error_message TEXT,
    checked_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS dns_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    zone_id TEXT NOT NULL,
    zone_name TEXT NOT NULL,
    account_id TEXT NOT NULL,
    account_name TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    records_json TEXT NOT NULL,
    captured_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ai_gateways (
    id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (id, account_id)
);
"#;

pub fn run_migrations(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(MIGRATION_V1)?;

    // Helper to safely add columns to existing SQLite tables on upgrade
    let ensure_column = |table: &str, col_name: &str, col_def: &str| -> rusqlite::Result<()> {
        let mut exists = false;
        {
            let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
            let cols = stmt.query_map([], |r| r.get::<_, String>(1))?;
            for c in cols.flatten() {
                if c == col_name {
                    exists = true;
                    break;
                }
            }
        }
        if !exists {
            conn.execute(
                &format!("ALTER TABLE {table} ADD COLUMN {col_name} {col_def}"),
                [],
            )?;
        }
        Ok(())
    };

    ensure_column("findings", "resource_id", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column("apps", "kv_json", "TEXT NOT NULL DEFAULT '[]'")?;
    ensure_column("audit_events", "actor_ip", "TEXT")?;
    ensure_column("audit_events", "interface", "TEXT")?;
    ensure_column("audit_events", "action_result", "TEXT NOT NULL DEFAULT 'success'")?;
    ensure_column("audit_events", "resource_name", "TEXT")?;
    ensure_column("audit_events", "old_value", "TEXT")?;
    ensure_column("audit_events", "new_value", "TEXT")?;

    let now = chrono::Utc::now().to_rfc3339();
    for v in 1..=7 {
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![v, &now],
        )?;
    }
    // Seed default settings if missing
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value) VALUES ('poll_interval_minutes', '15')",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value) VALUES ('notify_min_severity', 'high')",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value) VALUES ('demo_mode', 'false')",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value) VALUES ('theme', 'system')",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value) VALUES ('accent_color', 'orange')",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value) VALUES ('ui_scale', 'comfortable')",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value) VALUES ('font_family', 'sans')",
        [],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO app_settings (key, value) VALUES ('card_style', 'soft')",
        [],
    )?;
    Ok(())
}
