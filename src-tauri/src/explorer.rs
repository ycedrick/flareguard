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
