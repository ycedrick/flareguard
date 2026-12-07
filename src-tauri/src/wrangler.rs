use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::cloudflare::types::AccountSnapshot;
use crate::discovery::ResourceAppMap;
use crate::rules::{make_fingerprint, EvaluatedFinding, Severity};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalWorkspaceRecord {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub config_path: String,
    pub worker_name: String,
    pub workers_dev: Option<bool>,
    pub d1_bindings: Vec<String>,
    pub r2_bindings: Vec<String>,
    pub plain_vars: Vec<String>,
    pub last_parsed_at: String,
}

const IGNORED_DIRS: [&str; 8] = [
    "node_modules",
    ".git",
    "target",
    "dist",
    ".next",
    ".wrangler",
    "build",
    ".turbo",
];

const CONFIG_FILENAMES: [&str; 3] = ["wrangler.toml", "wrangler.jsonc", "wrangler.json"];

/// Recursively discovers wrangler config files up to `max_depth` levels deep.
pub fn discover_wrangler_configs(root: &Path, max_depth: usize) -> Vec<LocalWorkspaceRecord> {
    let mut found = Vec::new();
    walk_dir(root, 0, max_depth, &mut found);
    found
}

fn walk_dir(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<LocalWorkspaceRecord>) {
    if depth > max_depth {
        return;
    }

    // Check if this directory directly contains a wrangler config
    for fname in CONFIG_FILENAMES {
        let candidate = dir.join(fname);
        if candidate.is_file() {
            if let Ok(record) = parse_wrangler_file(&candidate) {
                out.push(record);
                // Found config for this project folder; still allow monorepo subdirs if depth < max_depth
                break;
            }
        }
    }

    if depth == max_depth {
        return;
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') || IGNORED_DIRS.contains(&name) {
            continue;
        }
        walk_dir(&path, depth + 1, max_depth, out);
    }
}

pub fn parse_wrangler_file(config_path: &Path) -> Result<LocalWorkspaceRecord, String> {
    let content = fs::read_to_string(config_path)
        .map_err(|e| format!("Failed to read {}: {e}", config_path.display()))?;

    let ext = config_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let json_val = if ext == "toml" {
        let toml_val: toml::Value = toml::from_str(&content)
            .map_err(|e| format!("Invalid TOML in {}: {e}", config_path.display()))?;
        serde_json::to_value(toml_val).map_err(|e| e.to_string())?
    } else {
        let cleaned = strip_jsonc_comments_and_trailing_commas(&content);
        serde_json::from_str::<JsonValue>(&cleaned)
            .map_err(|e| format!("Invalid JSON/JSONC in {}: {e}", config_path.display()))?
    };

    let worker_name = json_val
        .get("name")
        .and_then(JsonValue::as_str)
        .map(String::from)
        .ok_or_else(|| format!("No 'name' field in {}", config_path.display()))?;

    let workers_dev = json_val.get("workers_dev").and_then(JsonValue::as_bool);

    let d1_bindings = json_val
        .get("d1_databases")
        .and_then(JsonValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("binding").and_then(JsonValue::as_str))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();

    let r2_bindings = json_val
        .get("r2_buckets")
        .and_then(JsonValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("binding").and_then(JsonValue::as_str))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();

    let plain_vars = json_val
        .get("vars")
        .and_then(JsonValue::as_object)
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default();

    let root_path: PathBuf = config_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| config_path.to_path_buf());
    let root_str = root_path.to_string_lossy().to_string();
    let config_str = config_path.to_string_lossy().to_string();
    let folder_name = root_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&worker_name)
        .to_string();

    Ok(LocalWorkspaceRecord {
        id: make_fingerprint("LOCAL-WS", "local", "workspace", &config_str),
        name: folder_name,
        root_path: root_str,
        config_path: config_str,
        worker_name,
        workers_dev,
        d1_bindings,
        r2_bindings,
        plain_vars,
        last_parsed_at: Utc::now().to_rfc3339(),
    })
}

/// Strips `//` line comments, `/* */` block comments, and trailing commas outside of JSON strings.
pub fn strip_jsonc_comments_and_trailing_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut no_comments = String::with_capacity(input.len());
    let mut i = 0;
    let mut in_string = false;
    let mut escaped = false;

    while i < chars.len() {
        let c = chars[i];
        if in_string {
            no_comments.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        if c == '"' {
            in_string = true;
            no_comments.push(c);
            i += 1;
            continue;
        }

        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }

        no_comments.push(c);
        i += 1;
    }

    // Remove trailing commas before `}` or `]` outside strings
    let out_chars: Vec<char> = no_comments.chars().collect();
    let mut result = String::with_capacity(no_comments.len());
    let mut j = 0;
    in_string = false;
    escaped = false;

    while j < out_chars.len() {
        let c = out_chars[j];
        if in_string {
            result.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            j += 1;
            continue;
        }

        if c == '"' {
            in_string = true;
            result.push(c);
            j += 1;
            continue;
        }

        if c == ',' {
            let mut k = j + 1;
            while k < out_chars.len() && out_chars[k].is_whitespace() {
                k += 1;
            }
            if k < out_chars.len() && (out_chars[k] == '}' || out_chars[k] == ']') {
                j += 1;
                continue;
            }
        }

        result.push(c);
        j += 1;
    }

    result
}

pub fn evaluate_wrangler_drift(
    workspaces: &[LocalWorkspaceRecord],
    snapshot: &AccountSnapshot,
    resource_map: &ResourceAppMap,
) -> Vec<EvaluatedFinding> {
    let mut findings = Vec::new();
    let acc_id = &snapshot.account.id;
    let acc_name = &snapshot.account.name;

    for ws in workspaces {
        let Some(worker) = snapshot.workers.iter().find(|w| w.name == ws.worker_name) else {
            continue;
        };

        let mut diffs: Vec<String> = Vec::new();
        let mut has_security_drift = false;

        // 1. workers_dev mismatch
        if let Some(local_wdev) = ws.workers_dev {
            if local_wdev != worker.workers_dev_enabled {
                diffs.push(format!(
                    "workers_dev is `{local_wdev}` locally but `{}` live",
                    worker.workers_dev_enabled
                ));
                if !local_wdev && worker.workers_dev_enabled {
                    has_security_drift = true;
                }
            }
        }

        // 2. D1 binding drift
        let local_d1: HashSet<&str> = ws.d1_bindings.iter().map(String::as_str).collect();
        let live_d1: HashSet<&str> = worker
            .bindings
            .iter()
            .filter(|b| b.binding_type == "d1")
            .map(|b| b.name.as_str())
            .collect();
        for missing_live in local_d1.difference(&live_d1) {
            diffs.push(format!("D1 binding `{missing_live}` exists locally but not live"));
        }
        for extra_live in live_d1.difference(&local_d1) {
            diffs.push(format!("D1 binding `{extra_live}` exists live but not in local config"));
        }

        // 3. R2 binding drift
        let local_r2: HashSet<&str> = ws.r2_bindings.iter().map(String::as_str).collect();
        let live_r2: HashSet<&str> = worker
            .bindings
            .iter()
            .filter(|b| b.binding_type == "r2_bucket")
            .map(|b| b.name.as_str())
            .collect();
        for missing_live in local_r2.difference(&live_r2) {
            diffs.push(format!("R2 binding `{missing_live}` exists locally but not live"));
        }
        for extra_live in live_r2.difference(&local_r2) {
            diffs.push(format!("R2 binding `{extra_live}` exists live but not in local config"));
        }

        if diffs.is_empty() {
            continue;
        }

        let (app_id, app_name) = resource_map
            .get(&("worker".to_string(), worker.name.clone()))
            .map(|(id, name)| (Some(id.clone()), Some(name.clone())))
            .unwrap_or((None, None));

        findings.push(EvaluatedFinding {
            fingerprint: make_fingerprint("CF-DRIFT-001", acc_id, "worker", &worker.name),
            rule_id: "CF-DRIFT-001".into(),
            severity: if has_security_drift {
                Severity::High
            } else {
                Severity::Medium
            },
            category: "drift".into(),
            account_id: acc_id.clone(),
            account_name: acc_name.clone(),
            app_id,
            app_name,
            resource_type: "worker".into(),
            resource_id: worker.name.clone(),
            resource_name: worker.name.clone(),
            title: format!(
                "Local wrangler config drifted from live Worker '{}' ({} diff{})",
                worker.name,
                diffs.len(),
                if diffs.len() == 1 { "" } else { "s" }
            ),
            description: format!(
                "Local config ({}) differs from deployed Cloudflare Worker '{}': {}.",
                ws.config_path,
                worker.name,
                diffs.join("; ")
            ),
            why_it_matters: "Config drift means production behavior or security settings (like disabling workers.dev) do not match what is tracked in Git.".into(),
            remediation: format!(
                "Review {} and redeploy with `npx wrangler deploy` (or pull live bindings into your wrangler config).",
                ws.config_path
            ),
            dashboard_url: format!(
                "https://dash.cloudflare.com/{acc_id}/workers/services/view/{}/production/settings",
                worker.name
            ),
        });
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloudflare::mock::demo_snapshots;
    use crate::discovery::discover_apps;
    use std::io::Write;

    #[test]
    fn parses_wrangler_toml_and_jsonc_with_comments() {
        let tmp_dir = std::env::temp_dir().join(format!("fg_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp_dir).unwrap();

        let toml_path = tmp_dir.join("wrangler.toml");
        let mut f = fs::File::create(&toml_path).unwrap();
        writeln!(
            f,
            r#"
name = "workout-tracker-api"
workers_dev = false

[[d1_databases]]
binding = "DB"
database_name = "workout-tracker-prod"

[[r2_buckets]]
binding = "UPLOADS"
bucket_name = "wt-user-media"
"#
        )
        .unwrap();

        let parsed = parse_wrangler_file(&toml_path).expect("parse toml");
        assert_eq!(parsed.worker_name, "workout-tracker-api");
        assert_eq!(parsed.workers_dev, Some(false));
        assert_eq!(parsed.d1_bindings, vec!["DB"]);
        assert_eq!(parsed.r2_bindings, vec!["UPLOADS"]);

        let jsonc_path = tmp_dir.join("wrangler.jsonc");
        let mut jf = fs::File::create(&jsonc_path).unwrap();
        writeln!(
            jf,
            r#"{{
  // Worker name comment
  "name": "oppi-sync-worker",
  "workers_dev": false,
  /* D1 bindings */
  "d1_databases": [
    {{ "binding": "SYNC_DB", "database_name": "oppi-sync-prod", }},
  ],
}}"#
        )
        .unwrap();

        let parsed_j = parse_wrangler_file(&jsonc_path).expect("parse jsonc");
        assert_eq!(parsed_j.worker_name, "oppi-sync-worker");
        assert_eq!(parsed_j.d1_bindings, vec!["SYNC_DB"]);

        // Drift check against demo snapshot (workout-tracker-api has workers_dev=true live, false locally!)
        let snapshots = demo_snapshots();
        let (_, map) = discover_apps(&snapshots[0]);
        let drift = evaluate_wrangler_drift(&[parsed, parsed_j], &snapshots[0], &map);
        assert_eq!(drift.len(), 1);
        assert_eq!(drift[0].rule_id, "CF-DRIFT-001");
        assert_eq!(drift[0].severity, Severity::High);

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
