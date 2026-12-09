use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::db::Database;
use crate::keychain;

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct D1QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub duration_ms: f64,
    pub rows_read: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct R2ObjectEntry {
    pub key: String,
    pub size_bytes: u64,
    pub etag: String,
    pub uploaded: String,
    pub content_type: String,
    pub storage_class: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct R2ObjectPreview {
    pub key: String,
    pub content_type: String,
    pub size_bytes: u64,
    /// "image" | "text" | "binary"
    pub kind: String,
    pub data_url: Option<String>,
    pub text_content: Option<String>,
    pub note: Option<String>,
}

/// Strictly validates that a SQL string is a single read-only query.
pub fn validate_readonly_sql(sql: &str) -> Result<(), String> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err("Query cannot be empty.".into());
    }

    // Strip a single optional trailing semicolon; forbid embedded semicolons (multi-statement)
    let without_trailing = trimmed.trim_end_matches(';').trim();
    if without_trailing.contains(';') {
        return Err("Multi-statement queries (;) are blocked in Read-Only D1 Workbench.".into());
    }

    // Strip leading line comments (-- ...)
    let mut cleaned = without_trailing;
    while cleaned.starts_with("--") {
        if let Some(pos) = cleaned.find('\n') {
            cleaned = cleaned[pos + 1..].trim_start();
        } else {
            return Err("Query contains only comments.".into());
        }
    }

    let upper = cleaned.to_uppercase();
    let allowed_prefix = upper.starts_with("SELECT ")
        || upper.starts_with("SELECT\n")
        || upper.starts_with("EXPLAIN ")
        || upper.starts_with("PRAGMA ")
        || upper.starts_with("WITH ");

    if !allowed_prefix {
        return Err(
            "Only read-only SELECT, EXPLAIN, PRAGMA, and WITH queries are allowed.".into(),
        );
    }

    const FORBIDDEN: [&str; 11] = [
        "INSERT", "UPDATE", "DELETE", "DROP", "ALTER", "CREATE", "REPLACE", "ATTACH", "DETACH",
        "VACUUM", "REINDEX",
    ];
    for word in upper.split(|c: char| !c.is_alphanumeric() && c != '_') {
        if FORBIDDEN.contains(&word) {
            return Err(format!(
                "Mutating keyword '{word}' is blocked in Read-Only D1 Workbench."
            ));
        }
    }

    Ok(())
}

pub async fn query_d1_readonly(
    db: &Database,
    account_id: &str,
    database_name: &str,
    sql: &str,
) -> Result<D1QueryResult, String> {
    validate_readonly_sql(sql)?;

    let settings = db.get_settings().map_err(|e| e.to_string())?;
    if settings.demo_mode {
        let upper = sql.trim().to_uppercase();
        if upper.contains("SQLITE_MASTER") {
            return Ok(D1QueryResult {
                columns: vec!["type".into(), "name".into(), "tbl_name".into(), "sql".into()],
                rows: vec![
                    vec![
                        json!("table"),
                        json!("workout_sessions"),
                        json!("workout_sessions"),
                        json!("CREATE TABLE workout_sessions (id TEXT PRIMARY KEY, user_id TEXT NOT NULL, title TEXT, started_at TEXT, volume_kg REAL)"),
                    ],
                    vec![
                        json!("table"),
                        json!("exercise_sets"),
                        json!("exercise_sets"),
                        json!("CREATE TABLE exercise_sets (id TEXT PRIMARY KEY, session_id TEXT NOT NULL, exercise TEXT, reps INTEGER, weight_kg REAL)"),
                    ],
                    vec![
                        json!("table"),
                        json!("users"),
                        json!("users"),
                        json!("CREATE TABLE users (id TEXT PRIMARY KEY, email TEXT NOT NULL, plan TEXT DEFAULT 'free', created_at TEXT)"),
                    ],
                    vec![
                        json!("index"),
                        json!("idx_sessions_user_id"),
                        json!("workout_sessions"),
                        json!("CREATE INDEX idx_sessions_user_id ON workout_sessions(user_id)"),
                    ],
                ],
                duration_ms: 4.2,
                rows_read: 18,
            });
        }
        if upper.starts_with("PRAGMA TABLE_INFO") {
            if upper.contains("EXERCISE_SETS") {
                return Ok(D1QueryResult {
                    columns: vec!["cid".into(), "name".into(), "type".into(), "notnull".into(), "dflt_value".into(), "pk".into()],
                    rows: vec![
                        vec![json!(0), json!("id"), json!("TEXT"), json!(1), json!(null), json!(1)],
                        vec![json!(1), json!("session_id"), json!("TEXT"), json!(1), json!(null), json!(0)],
                        vec![json!(2), json!("exercise"), json!("TEXT"), json!(0), json!(null), json!(0)],
                        vec![json!(3), json!("reps"), json!("INTEGER"), json!(0), json!(null), json!(0)],
                        vec![json!(4), json!("weight_kg"), json!("REAL"), json!(0), json!(null), json!(0)],
                    ],
                    duration_ms: 1.4,
                    rows_read: 5,
                });
            }
            return Ok(D1QueryResult {
                columns: vec!["cid".into(), "name".into(), "type".into(), "notnull".into(), "dflt_value".into(), "pk".into()],
                rows: vec![
                    vec![json!(0), json!("id"), json!("TEXT"), json!(1), json!(null), json!(1)],
                    vec![json!(1), json!("user_id"), json!("TEXT"), json!(1), json!(null), json!(0)],
                    vec![json!(2), json!("title"), json!("TEXT"), json!(0), json!(null), json!(0)],
                    vec![json!(3), json!("started_at"), json!("TEXT"), json!(0), json!(null), json!(0)],
                    vec![json!(4), json!("volume_kg"), json!("REAL"), json!(0), json!(0), json!(0)],
                ],
                duration_ms: 1.5,
                rows_read: 5,
            });
        }
        if upper.contains("COUNT(*)") {
            return Ok(D1QueryResult {
                columns: vec!["total".into()],
                rows: vec![vec![json!(3)]],
                duration_ms: 1.1,
                rows_read: 3,
            });
        }
        if upper.starts_with("EXPLAIN") {
            return Ok(D1QueryResult {
                columns: vec!["id".into(), "parent".into(), "notused".into(), "detail".into()],
                rows: vec![vec![
                    json!(2),
                    json!(0),
                    json!(0),
                    json!("SCAN exercise_sets (missing index on session_id!)"),
                ]],
                duration_ms: 1.8,
                rows_read: 0,
            });
        }
        if upper.contains("EXERCISE_SETS") {
            return Ok(D1QueryResult {
                columns: vec!["id".into(), "session_id".into(), "exercise".into(), "reps".into(), "weight_kg".into()],
                rows: vec![
                    vec![json!("set_01"), json!("ses_101"), json!("Barbell Bench Press"), json!(8), json!(80.0)],
                    vec![json!("set_02"), json!("ses_101"), json!("Incline Dumbbell Press"), json!(10), json!(30.0)],
                    vec![json!("set_03"), json!("ses_102"), json!("Romanian Deadlift"), json!(8), json!(100.0)],
                ],
                duration_ms: 2.9,
                rows_read: 3,
            });
        }
        if upper.contains("USERS") {
            return Ok(D1QueryResult {
                columns: vec!["id".into(), "email".into(), "plan".into(), "created_at".into()],
                rows: vec![
                    vec![json!("usr_01"), json!("alex@workouttracker.dev"), json!("pro"), json!("2026-10-02T09:12:00Z")],
                    vec![json!("usr_02"), json!("sam@workouttracker.dev"), json!("free"), json!("2026-11-14T16:40:00Z")],
                ],
                duration_ms: 2.1,
                rows_read: 2,
            });
        }
        return Ok(D1QueryResult {
            columns: vec!["id".into(), "user_id".into(), "title".into(), "started_at".into(), "volume_kg".into()],
            rows: vec![
                vec![json!("ses_101"), json!("usr_01"), json!("Upper Push A"), json!("2026-12-07T07:30:00Z"), json!(6420.0)],
                vec![json!("ses_102"), json!("usr_01"), json!("Lower Posterior"), json!("2026-12-05T08:15:00Z"), json!(8950.0)],
                vec![json!("ses_103"), json!("usr_02"), json!("Full Body Express"), json!("2026-12-04T18:00:00Z"), json!(4120.0)],
            ],
            duration_ms: 3.1,
            rows_read: 3,
        });
    }

    let token_id = db
        .find_token_id_for_account(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No API token found for this account.".to_string())?;
    let secret = keychain::get_token(&token_id)
        .map_err(|e| format!("Failed to read token from Keychain: {e}"))?;

    let http = Client::builder()
        .user_agent("FlareGuard/3.5")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    // Resolve D1 UUID from name via D1 list endpoint
    let list_url = format!("{CF_API_BASE}/accounts/{account_id}/d1/database?per_page=100");
    let list_resp: Value = http
        .get(&list_url)
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let db_uuid = list_resp
        .get("result")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter().find_map(|d| {
                let name = d.get("name")?.as_str()?;
                let uuid = d.get("uuid")?.as_str()?;
                if name == database_name || uuid == database_name {
                    Some(uuid.to_string())
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| format!("D1 database '{database_name}' not found in account."))?;

    let query_url = format!("{CF_API_BASE}/accounts/{account_id}/d1/database/{db_uuid}/query");
    let resp = http
        .post(&query_url)
        .bearer_auth(&secret)
        .json(&json!({ "sql": sql }))
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!(
            "Cloudflare D1 Query API returned HTTP {}. Ensure your token includes 'Account → D1: Read'.",
            resp.status()
        ));
    }

    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    let first = body
        .pointer("/result/0")
        .ok_or_else(|| "Empty D1 query result.".to_string())?;

    let duration_ms = first
        .pointer("/meta/duration")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let rows_read = first
        .pointer("/meta/rows_read")
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let results = first
        .get("results")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut columns: Vec<String> = Vec::new();
    if let Some(first_obj) = results.first().and_then(Value::as_object) {
        columns = first_obj.keys().cloned().collect();
    }

    let rows: Vec<Vec<Value>> = results
        .iter()
        .take(200)
        .map(|item| {
            columns
                .iter()
                .map(|col| item.get(col).cloned().unwrap_or(Value::Null))
                .collect()
        })
        .collect();

    Ok(D1QueryResult {
        columns,
        rows,
        duration_ms,
        rows_read,
    })
}

pub fn infer_content_type(key: &str) -> String {
    let ext = key
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "pdf" => "application/pdf",
        "json" => "application/json",
        "csv" => "text/csv",
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "sql" => "application/sql",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "application/javascript",
        "xml" => "application/xml",
        "toml" => "application/toml",
        "yaml" | "yml" => "application/yaml",
        "gz" | "gzip" => "application/gzip",
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        _ => "application/octet-stream",
    }
    .to_string()
}

pub fn encode_r2_key_path(key: &str) -> String {
    key.split('/')
        .map(|seg| {
            let mut out = String::with_capacity(seg.len());
            for b in seg.bytes() {
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                    out.push(b as char);
                } else {
                    out.push_str(&format!("%{:02X}", b));
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn is_image_content_type(ct: &str) -> bool {
    ct.starts_with("image/")
}

fn is_text_content_type(ct: &str) -> bool {
    ct.starts_with("text/")
        || matches!(
            ct,
            "application/json"
                | "application/sql"
                | "application/javascript"
                | "application/xml"
                | "application/toml"
                | "application/yaml"
        )
}

pub async fn list_r2_objects(
    db: &Database,
    account_id: &str,
    bucket_name: &str,
) -> Result<Vec<R2ObjectEntry>, String> {
    let settings = db.get_settings().map_err(|e| e.to_string())?;
    if settings.demo_mode {
        return Ok(vec![
            R2ObjectEntry {
                key: "exports/uncompressed-video-debug.mov".into(),
                size_bytes: 1_240_000_000,
                etag: "e7721aa09811".into(),
                uploaded: "2026-11-19T09:15:44Z".into(),
                content_type: "video/quicktime".into(),
                storage_class: "Standard".into(),
            },
            R2ObjectEntry {
                key: format!("backups/{bucket_name}-2026-12-07.sql.gz"),
                size_bytes: 482_500_000,
                etag: "a84c91f20e12".into(),
                uploaded: "2026-12-07T03:00:12Z".into(),
                content_type: "application/gzip".into(),
                storage_class: "InfrequentAccess".into(),
            },
            R2ObjectEntry {
                key: "media/banners/hero-2026.png".into(),
                size_bytes: 1_420_800,
                etag: "c91d4f2210ab".into(),
                uploaded: "2026-12-07T16:40:22Z".into(),
                content_type: "image/png".into(),
                storage_class: "Standard".into(),
            },
            R2ObjectEntry {
                key: "media/thumbnails/workout-cover.jpg".into(),
                size_bytes: 342_100,
                etag: "f40812bb912c".into(),
                uploaded: "2026-12-06T11:18:05Z".into(),
                content_type: "image/jpeg".into(),
                storage_class: "Standard".into(),
            },
            R2ObjectEntry {
                key: "uploads/avatars/user-4812.webp".into(),
                size_bytes: 184_200,
                etag: "b19f02a49c01".into(),
                uploaded: "2026-12-07T14:22:09Z".into(),
                content_type: "image/webp".into(),
                storage_class: "Standard".into(),
            },
            R2ObjectEntry {
                key: "exports/metrics-summary.csv".into(),
                size_bytes: 48_920,
                etag: "91ac002e74de".into(),
                uploaded: "2026-12-07T06:00:00Z".into(),
                content_type: "text/csv".into(),
                storage_class: "Standard".into(),
            },
            R2ObjectEntry {
                key: "config/manifest.json".into(),
                size_bytes: 4_120,
                etag: "72de10a341ff".into(),
                uploaded: "2026-12-07T18:05:11Z".into(),
                content_type: "application/json".into(),
                storage_class: "Standard".into(),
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

    let url = format!("{CF_API_BASE}/accounts/{account_id}/r2/buckets/{bucket_name}/objects?per_page=100");
    let resp = http
        .get(&url)
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!(
            "Cloudflare R2 API returned HTTP {}. Ensure your token includes 'Workers R2 Storage: Read'.",
            resp.status()
        ));
    }

    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    let arr = body
        .get("result")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut out: Vec<R2ObjectEntry> = arr
        .into_iter()
        .filter_map(|o| {
            let key = o.get("key")?.as_str()?.to_string();
            let ct = o
                .pointer("/http_metadata/contentType")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| infer_content_type(&key));
            let storage_class = o
                .get("storage_class")
                .and_then(Value::as_str)
                .unwrap_or("Standard")
                .to_string();
            Some(R2ObjectEntry {
                key,
                size_bytes: o.get("size").and_then(Value::as_u64).unwrap_or(0),
                etag: o
                    .get("etag")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                uploaded: o
                    .get("uploaded")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                content_type: ct,
                storage_class,
            })
        })
        .collect();

    out.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    Ok(out)
}

pub async fn preview_r2_object(
    db: &Database,
    account_id: &str,
    bucket_name: &str,
    key: &str,
) -> Result<R2ObjectPreview, String> {
    let settings = db.get_settings().map_err(|e| e.to_string())?;
    let inferred_ct = infer_content_type(key);

    if settings.demo_mode {
        if is_image_content_type(&inferred_ct) {
            let title = key.rsplit('/').next().unwrap_or(key);
            let (c1, c2) = if key.contains("avatar") {
                ("#0EA5E9", "#6366F1")
            } else if key.contains("banner") {
                ("#F97316", "#EC4899")
            } else {
                ("#10B981", "#0EA5E9")
            };
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="400" viewBox="0 0 640 400"><defs><linearGradient id="g" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0%" stop-color="{c1}"/><stop offset="100%" stop-color="{c2}"/></linearGradient></defs><rect width="640" height="400" rx="24" fill="url(#g)"/><circle cx="520" cy="95" r="90" fill="rgba(255,255,255,0.14)"/><circle cx="110" cy="340" r="120" fill="rgba(255,255,255,0.10)"/><text x="40" y="210" fill="#ffffff" font-family="-apple-system,BlinkMacSystemFont,sans-serif" font-size="28" font-weight="700">{title}</text><text x="40" y="248" fill="rgba(255,255,255,0.85)" font-family="ui-monospace,monospace" font-size="16">Demo R2 Preview • {bucket_name}</text></svg>"##
            );
            let data_url = format!("data:image/svg+xml;base64,{}", encode_base64(svg.as_bytes()));
            return Ok(R2ObjectPreview {
                key: key.to_string(),
                content_type: inferred_ct,
                size_bytes: 184_200,
                kind: "image".into(),
                data_url: Some(data_url),
                text_content: None,
                note: None,
            });
        }
        if key.ends_with(".json") {
            let sample = serde_json::to_string_pretty(&json!({
                "bucket": bucket_name,
                "version": "2026.12",
                "cdnCache": "public, max-age=31536000, immutable",
                "imageOptimization": { "formats": ["avif", "webp"], "quality": 82 }
            }))
            .unwrap_or_default();
            return Ok(R2ObjectPreview {
                key: key.to_string(),
                content_type: inferred_ct,
                size_bytes: sample.len() as u64,
                kind: "text".into(),
                data_url: None,
                text_content: Some(sample),
                note: None,
            });
        }
        if key.ends_with(".csv") {
            let sample = "date,requests,egress_gb,cache_hit_ratio\n2026-12-05,184200,12.4,0.94\n2026-12-06,201950,14.1,0.95\n2026-12-07,219410,15.8,0.96\n";
            return Ok(R2ObjectPreview {
                key: key.to_string(),
                content_type: inferred_ct,
                size_bytes: sample.len() as u64,
                kind: "text".into(),
                data_url: None,
                text_content: Some(sample.into()),
                note: None,
            });
        }
        return Ok(R2ObjectPreview {
            key: key.to_string(),
            content_type: inferred_ct,
            size_bytes: 0,
            kind: "binary".into(),
            data_url: None,
            text_content: None,
            note: Some("Binary or large media asset — use Download to inspect locally.".into()),
        });
    }

    let token_id = db
        .find_token_id_for_account(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No API token found for this account.".to_string())?;
    let secret = keychain::get_token(&token_id)
        .map_err(|e| format!("Failed to read token from Keychain: {e}"))?;

    let http = Client::builder()
        .user_agent("FlareGuard/3.5")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let encoded_key = encode_r2_key_path(key);
    let url = format!("{CF_API_BASE}/accounts/{account_id}/r2/buckets/{bucket_name}/objects/{encoded_key}");
    let resp = http
        .get(&url)
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!(
            "Cloudflare R2 Object API returned HTTP {}. Ensure your token includes 'Workers R2 Storage: Read'.",
            resp.status()
        ));
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).trim().to_string())
        .filter(|s| !s.is_empty() && s != "application/octet-stream")
        .unwrap_or(inferred_ct);

    let content_len = resp.content_length().unwrap_or(0);
    let max_image_bytes: u64 = 4 * 1024 * 1024;
    let max_text_bytes: u64 = 256 * 1024;

    if is_image_content_type(&content_type) {
        if content_len > max_image_bytes {
            return Ok(R2ObjectPreview {
                key: key.to_string(),
                content_type,
                size_bytes: content_len,
                kind: "binary".into(),
                data_url: None,
                text_content: None,
                note: Some("Image exceeds 4 MB inline preview limit. Use Download to view locally.".into()),
            });
        }
        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        if bytes.len() as u64 > max_image_bytes {
            return Ok(R2ObjectPreview {
                key: key.to_string(),
                content_type,
                size_bytes: bytes.len() as u64,
                kind: "binary".into(),
                data_url: None,
                text_content: None,
                note: Some("Image exceeds 4 MB inline preview limit. Use Download to view locally.".into()),
            });
        }
        let data_url = format!("data:{content_type};base64,{}", encode_base64(&bytes));
        return Ok(R2ObjectPreview {
            key: key.to_string(),
            content_type,
            size_bytes: bytes.len() as u64,
            kind: "image".into(),
            data_url: Some(data_url),
            text_content: None,
            note: None,
        });
    }

    if is_text_content_type(&content_type) {
        if content_len > max_text_bytes {
            return Ok(R2ObjectPreview {
                key: key.to_string(),
                content_type,
                size_bytes: content_len,
                kind: "binary".into(),
                data_url: None,
                text_content: None,
                note: Some("Text file exceeds 256 KB inline preview limit. Use Download to inspect locally.".into()),
            });
        }
        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        let raw_text = String::from_utf8_lossy(&bytes).to_string();
        let formatted = if content_type == "application/json" {
            serde_json::from_str::<Value>(&raw_text)
                .ok()
                .and_then(|v| serde_json::to_string_pretty(&v).ok())
                .unwrap_or(raw_text)
        } else {
            raw_text
        };
        return Ok(R2ObjectPreview {
            key: key.to_string(),
            content_type,
            size_bytes: bytes.len() as u64,
            kind: "text".into(),
            data_url: None,
            text_content: Some(formatted),
            note: None,
        });
    }

    Ok(R2ObjectPreview {
        key: key.to_string(),
        content_type,
        size_bytes: content_len,
        kind: "binary".into(),
        data_url: None,
        text_content: None,
        note: Some("Binary asset preview is not supported inline. Use Download to open locally.".into()),
    })
}

pub async fn download_r2_object(
    db: &Database,
    account_id: &str,
    bucket_name: &str,
    key: &str,
    destination_path: &str,
) -> Result<String, String> {
    let settings = db.get_settings().map_err(|e| e.to_string())?;
    if settings.demo_mode {
        let content = format!(
            "FlareGuard Demo Mode placeholder download\nBucket: {bucket_name}\nKey: {key}\n"
        );
        std::fs::write(destination_path, content)
            .map_err(|e| format!("Failed to save file: {e}"))?;
        return Ok(destination_path.to_string());
    }

    let token_id = db
        .find_token_id_for_account(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No API token found for this account.".to_string())?;
    let secret = keychain::get_token(&token_id)
        .map_err(|e| format!("Failed to read token from Keychain: {e}"))?;

    let http = Client::builder()
        .user_agent("FlareGuard/3.5")
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;

    let encoded_key = encode_r2_key_path(key);
    let url = format!("{CF_API_BASE}/accounts/{account_id}/r2/buckets/{bucket_name}/objects/{encoded_key}");
    let resp = http
        .get(&url)
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!(
            "Cloudflare R2 Download returned HTTP {}.",
            resp.status()
        ));
    }

    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    std::fs::write(destination_path, &bytes).map_err(|e| format!("Failed to save file: {e}"))?;
    Ok(destination_path.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KvKeyEntry {
    pub name: String,
    pub expiration: Option<i64>,
    pub metadata: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KvValueResult {
    pub key: String,
    pub value: String,
    pub is_json: bool,
    pub size_bytes: usize,
}

async fn resolve_kv_namespace_id(
    http: &Client,
    secret: &str,
    account_id: &str,
    namespace_name: &str,
) -> Result<String, String> {
    let url = format!("{CF_API_BASE}/accounts/{account_id}/storage/kv/namespaces?per_page=100");
    let body: Value = http
        .get(&url)
        .bearer_auth(secret)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    body.get("result")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter().find_map(|ns| {
                let id = ns.get("id")?.as_str()?;
                let title = ns.get("title")?.as_str()?;
                if title == namespace_name || id == namespace_name {
                    Some(id.to_string())
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| format!("KV namespace '{namespace_name}' not found in account."))
}

pub async fn list_kv_keys(
    db: &Database,
    account_id: &str,
    namespace_name: &str,
    prefix: Option<&str>,
) -> Result<Vec<KvKeyEntry>, String> {
    let settings = db.get_settings().map_err(|e| e.to_string())?;
    if settings.demo_mode {
        let now = chrono::Utc::now().timestamp();
        let all = vec![
            KvKeyEntry {
                name: "rate:ip:203.0.113.42".into(),
                expiration: Some(now + 420),
                metadata: Some(json!({ "tier": "anonymous", "hits": 87 })),
            },
            KvKeyEntry {
                name: "rate:user:usr_01".into(),
                expiration: Some(now + 1850),
                metadata: Some(json!({ "tier": "pro", "hits": 14 })),
            },
            KvKeyEntry {
                name: "session:tok_91f8a2".into(),
                expiration: Some(now + 86400),
                metadata: Some(json!({ "user_id": "usr_01", "device": "iOS 19" })),
            },
            KvKeyEntry {
                name: "feature_flags:global".into(),
                expiration: None,
                metadata: Some(json!({ "updated_by": "ci-bot" })),
            },
            KvKeyEntry {
                name: "cache:leaderboard:weekly".into(),
                expiration: Some(now + 3600),
                metadata: Some(json!({ "region": "global" })),
            },
        ];
        let p = prefix.unwrap_or("").trim().to_lowercase();
        return Ok(all
            .into_iter()
            .filter(|k| p.is_empty() || k.name.to_lowercase().contains(&p))
            .collect());
    }

    let token_id = db
        .find_token_id_for_account(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No API token found for this account.".to_string())?;
    let secret = keychain::get_token(&token_id)
        .map_err(|e| format!("Failed to read token from Keychain: {e}"))?;

    let http = Client::builder()
        .user_agent("FlareGuard/4.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let ns_id = resolve_kv_namespace_id(&http, &secret, account_id, namespace_name).await?;
    let mut url = format!(
        "{CF_API_BASE}/accounts/{account_id}/storage/kv/namespaces/{ns_id}/keys?limit=100"
    );
    if let Some(p) = prefix.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str(&format!("&prefix={}", encode_r2_key_path(p)));
    }

    let resp = http
        .get(&url)
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!(
            "Cloudflare KV API returned HTTP {}. Ensure your token includes 'Workers KV Storage: Read'.",
            resp.status()
        ));
    }

    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    let arr = body
        .get("result")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    Ok(arr
        .into_iter()
        .filter_map(|item| {
            Some(KvKeyEntry {
                name: item.get("name")?.as_str()?.to_string(),
                expiration: item.get("expiration").and_then(Value::as_i64),
                metadata: item.get("metadata").cloned(),
            })
        })
        .collect())
}

pub async fn get_kv_value(
    db: &Database,
    account_id: &str,
    namespace_name: &str,
    key: &str,
) -> Result<KvValueResult, String> {
    let settings = db.get_settings().map_err(|e| e.to_string())?;
    if settings.demo_mode {
        let sample = if key.starts_with("feature_flags") {
            json!({
                "ai_coach_enabled": true,
                "new_pr_calculator": true,
                "maintenance_mode": false,
                "max_free_uploads_mb": 25
            })
            .to_string()
        } else if key.starts_with("session:") {
            json!({
                "user_id": "usr_01",
                "email": "alex@workouttracker.dev",
                "role": "member",
                "issued_at": "2026-12-09T04:10:00Z"
            })
            .to_string()
        } else if key.starts_with("rate:") {
            json!({
                "window_start": "2026-12-09T05:00:00Z",
                "count": 87,
                "limit": 100
            })
            .to_string()
        } else {
            json!({
                "top_users": [
                    { "user_id": "usr_01", "volume_kg": 42150 },
                    { "user_id": "usr_02", "volume_kg": 38900 }
                ],
                "cached_at": "2026-12-09T05:00:00Z"
            })
            .to_string()
        };
        let pretty = serde_json::from_str::<Value>(&sample)
            .ok()
            .and_then(|v| serde_json::to_string_pretty(&v).ok())
            .unwrap_or(sample);
        return Ok(KvValueResult {
            key: key.to_string(),
            size_bytes: pretty.len(),
            value: pretty,
            is_json: true,
        });
    }

    let token_id = db
        .find_token_id_for_account(account_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No API token found for this account.".to_string())?;
    let secret = keychain::get_token(&token_id)
        .map_err(|e| format!("Failed to read token from Keychain: {e}"))?;

    let http = Client::builder()
        .user_agent("FlareGuard/4.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let ns_id = resolve_kv_namespace_id(&http, &secret, account_id, namespace_name).await?;
    let encoded_key = encode_r2_key_path(key);
    let url = format!(
        "{CF_API_BASE}/accounts/{account_id}/storage/kv/namespaces/{ns_id}/values/{encoded_key}"
    );

    let resp = http
        .get(&url)
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!("Cloudflare KV Value API returned HTTP {}.", resp.status()));
    }

    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    let size_bytes = bytes.len();
    let max_bytes = 256 * 1024;
    let slice = if size_bytes > max_bytes {
        &bytes[..max_bytes]
    } else {
        &bytes[..]
    };
    let raw_text = String::from_utf8_lossy(slice).to_string();
    if let Ok(parsed) = serde_json::from_str::<Value>(&raw_text) {
        if let Ok(pretty) = serde_json::to_string_pretty(&parsed) {
            return Ok(KvValueResult {
                key: key.to_string(),
                value: pretty,
                is_json: true,
                size_bytes,
            });
        }
    }

    Ok(KvValueResult {
        key: key.to_string(),
        value: raw_text,
        is_json: false,
        size_bytes,
    })
}

pub async fn list_ai_gateway_logs(
    db: &Database,
    account_id: &str,
    gateway_id: &str,
) -> Result<Vec<crate::cloudflare::types::AiGatewayLogEntry>, String> {
    use crate::cloudflare::types::AiGatewayLogEntry;

    let settings = db.get_settings().map_err(|e| e.to_string())?;
    if settings.demo_mode {
        let now = chrono::Utc::now();
        if gateway_id == "acme-support-gw" {
            return Ok(vec![
                AiGatewayLogEntry {
                    id: "log_acme_01".into(),
                    created_at: (now - chrono::Duration::minutes(2)).to_rfc3339(),
                    provider: "anthropic".into(),
                    model: "claude-3-7-sonnet".into(),
                    cached: true,
                    status_code: 200,
                    duration_ms: 42,
                    tokens_in: 1240,
                    tokens_out: 410,
                    cost_usd: 0.0098,
                    path: "/v1/messages".into(),
                },
                AiGatewayLogEntry {
                    id: "log_acme_02".into(),
                    created_at: (now - chrono::Duration::minutes(6)).to_rfc3339(),
                    provider: "openai".into(),
                    model: "gpt-4o-mini".into(),
                    cached: false,
                    status_code: 200,
                    duration_ms: 615,
                    tokens_in: 890,
                    tokens_out: 312,
                    cost_usd: 0.0004,
                    path: "/v1/chat/completions".into(),
                },
                AiGatewayLogEntry {
                    id: "log_acme_03".into(),
                    created_at: (now - chrono::Duration::minutes(11)).to_rfc3339(),
                    provider: "workers-ai".into(),
                    model: "@cf/meta/llama-3.3-70b-instruct-fp8-fast".into(),
                    cached: true,
                    status_code: 200,
                    duration_ms: 28,
                    tokens_in: 540,
                    tokens_out: 180,
                    cost_usd: 0.0002,
                    path: "/run".into(),
                },
            ]);
        }

        return Ok(vec![
            AiGatewayLogEntry {
                id: "log_wt_01".into(),
                created_at: (now - chrono::Duration::minutes(1)).to_rfc3339(),
                provider: "openai".into(),
                model: "gpt-4o".into(),
                cached: false,
                status_code: 429,
                duration_ms: 310,
                tokens_in: 1850,
                tokens_out: 0,
                cost_usd: 0.0,
                path: "/v1/chat/completions".into(),
            },
            AiGatewayLogEntry {
                id: "log_wt_02".into(),
                created_at: (now - chrono::Duration::minutes(4)).to_rfc3339(),
                provider: "google-ai-studio".into(),
                model: "gemini-2.5-flash".into(),
                cached: false,
                status_code: 200,
                duration_ms: 740,
                tokens_in: 2140,
                tokens_out: 680,
                cost_usd: 0.0014,
                path: "/v1beta/models/gemini-2.5-flash:generateContent".into(),
            },
            AiGatewayLogEntry {
                id: "log_wt_03".into(),
                created_at: (now - chrono::Duration::minutes(9)).to_rfc3339(),
                provider: "openai".into(),
                model: "gpt-4o".into(),
                cached: false,
                status_code: 200,
                duration_ms: 1120,
                tokens_in: 1920,
                tokens_out: 540,
                cost_usd: 0.0112,
                path: "/v1/chat/completions".into(),
            },
            AiGatewayLogEntry {
                id: "log_wt_04".into(),
                created_at: (now - chrono::Duration::minutes(15)).to_rfc3339(),
                provider: "workers-ai".into(),
                model: "@cf/baai/bge-base-en-v1.5".into(),
                cached: false,
                status_code: 200,
                duration_ms: 95,
                tokens_in: 320,
                tokens_out: 0,
                cost_usd: 0.0001,
                path: "/run".into(),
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
        .user_agent("FlareGuard/4.0")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!(
        "{CF_API_BASE}/accounts/{account_id}/ai-gateway/gateways/{gateway_id}/logs?page=1&per_page=50&order_by=created_at&order_by_direction=desc"
    );
    let resp = http
        .get(&url)
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        let status = resp.status();
        let detail = resp
            .json::<Value>()
            .await
            .ok()
            .and_then(|v| {
                v.pointer("/errors/0/message")
                    .and_then(Value::as_str)
                    .map(ToString::to_string)
            })
            .unwrap_or_else(|| "Ensure your token includes 'AI Gateway: Read'.".to_string());
        return Err(format!(
            "Cloudflare AI Gateway Logs API returned HTTP {status}: {detail}"
        ));
    }

    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    let arr = body
        .get("result")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    Ok(arr
        .into_iter()
        .filter_map(|l| {
            let id = l
                .get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            Some(AiGatewayLogEntry {
                id,
                created_at: l
                    .get("created_at")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                provider: l
                    .get("provider")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string(),
                model: l
                    .get("model")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string(),
                cached: l.get("cached").and_then(Value::as_bool).unwrap_or(false),
                status_code: l
                    .get("status_code")
                    .and_then(Value::as_u64)
                    .unwrap_or(200) as u16,
                duration_ms: l.get("duration").and_then(Value::as_u64).unwrap_or(0),
                tokens_in: l.get("tokens_in").and_then(Value::as_u64).unwrap_or(0),
                tokens_out: l.get("tokens_out").and_then(Value::as_u64).unwrap_or(0),
                cost_usd: l.get("cost").and_then(Value::as_f64).unwrap_or(0.0),
                path: l
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_readonly_sql_strictly() {
        assert!(validate_readonly_sql("SELECT * FROM users LIMIT 10;").is_ok());
        assert!(validate_readonly_sql("EXPLAIN QUERY PLAN SELECT * FROM sets").is_ok());
        assert!(validate_readonly_sql("PRAGMA table_info(users)").is_ok());
        assert!(validate_readonly_sql("-- comment\nSELECT 1").is_ok());

        assert!(validate_readonly_sql("DROP TABLE users").is_err());
        assert!(validate_readonly_sql("DELETE FROM users WHERE id = 1").is_err());
        assert!(validate_readonly_sql("SELECT 1; DROP TABLE users").is_err());
        assert!(validate_readonly_sql("WITH cte AS (SELECT 1) DELETE FROM x").is_err());
    }

    #[test]
    fn encodes_base64_and_r2_paths_correctly() {
        assert_eq!(encode_base64(b"hello"), "aGVsbG8=");
        assert_eq!(encode_base64(b"FlareGuard"), "RmxhcmVHdWFyZA==");
        assert_eq!(
            encode_r2_key_path("uploads/my photo 1.png"),
            "uploads/my%20photo%201.png"
        );
        assert_eq!(infer_content_type("avatars/pic.WEBP"), "image/webp");
    }
}
