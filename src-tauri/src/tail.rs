use chrono::Utc;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tracing::{info, warn};
use uuid::Uuid;

use crate::db::Database;
use crate::keychain;

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TailConsoleLine {
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TailLogEvent {
    pub id: String,
    pub timestamp: String,
    pub script_name: String,
    pub outcome: String, // "ok" | "exception" | "exceededCpu"
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub logs: Vec<TailConsoleLine>,
    pub exceptions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TailStatusPayload {
    pub active: bool,
    pub script_name: Option<String>,
    pub message: String,
}

pub struct TailManager {
    stop_tx: Mutex<Option<watch::Sender<bool>>>,
}

impl Default for TailManager {
    fn default() -> Self {
        Self {
            stop_tx: Mutex::new(None),
        }
    }
}

impl TailManager {
    pub fn stop(&self) {
        if let Some(tx) = self.stop_tx.lock().unwrap().take() {
            let _ = tx.send(true);
        }
    }

    pub async fn start(
        &self,
        db: Arc<Database>,
        app: AppHandle,
        account_id: String,
        script_name: String,
    ) -> Result<(), String> {
        // Stop any existing stream first
        self.stop();

        let (tx, mut rx) = watch::channel(false);
        *self.stop_tx.lock().unwrap() = Some(tx);

        let settings = db.get_settings().map_err(|e| e.to_string())?;
        if settings.demo_mode {
            let _ = app.emit(
                "tail:status",
                TailStatusPayload {
                    active: true,
                    script_name: Some(script_name.clone()),
                    message: format!("[Demo Mode] Streaming simulated logs for '{script_name}'"),
                },
            );
            tauri::async_runtime::spawn(async move {
                let mut tick: u64 = 0;
                let paths = [
                    ("GET", "/api/workouts", 200u16, "ok"),
                    ("POST", "/api/sessions/sync", 200u16, "ok"),
                    ("GET", "/api/stats/weekly", 200u16, "ok"),
                    ("POST", "/api/auth/refresh", 500u16, "exception"),
                    ("GET", "/api/exercises?muscle=back", 200u16, "ok"),
                ];
                loop {
                    tokio::select! {
                        _ = rx.changed() => {
                            if *rx.borrow() { break; }
                        }
                        _ = tokio::time::sleep(std::time::Duration::from_millis(1200)) => {
                            let (method, path, status, outcome) = paths[(tick as usize) % paths.len()];
                            let is_err = outcome == "exception";
                            let logs = if is_err {
                                vec![TailConsoleLine {
                                    level: "error".into(),
                                    message: "JWT refresh signature mismatch: token expired 42s ago".into(),
                                }]
                            } else if tick % 3 == 0 {
                                vec![TailConsoleLine {
                                    level: "warn".into(),
                                    message: format!("D1 query scanned 4,280 rows on {path} (missing index)"),
                                }]
                            } else {
                                vec![TailConsoleLine {
                                    level: "log".into(),
                                    message: format!("Handled {method} {path} in {}ms", 8 + (tick % 19)),
                                }]
                            };
                            let exceptions = if is_err {
                                vec!["TypeError: Cannot read properties of null (reading 'sub')".into()]
                            } else {
                                vec![]
                            };
                            let ev = TailLogEvent {
                                id: Uuid::new_v4().to_string(),
                                timestamp: Utc::now().to_rfc3339(),
                                script_name: script_name.clone(),
                                outcome: outcome.into(),
                                method: method.into(),
                                url: format!("https://{script_name}.workers.dev{path}"),
                                status: Some(status),
                                logs,
                                exceptions,
                            };
                            let _ = app.emit("tail:event", &ev);
                            tick += 1;
                        }
                    }
                }
                let _ = app.emit(
                    "tail:status",
                    TailStatusPayload {
                        active: false,
                        script_name: None,
                        message: "Tail stream stopped.".into(),
                    },
                );
            });
            return Ok(());
        }

        // Live Mode: Create Cloudflare Tail Session
        let token_id = db
            .find_token_id_for_account(&account_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "No API token found for this account.".to_string())?;
        let secret = keychain::get_token(&token_id)
            .map_err(|e| format!("Failed to read token from Keychain: {e}"))?;

        let http = Client::builder()
            .user_agent("FlareGuard/3.0")
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|e| e.to_string())?;

        let create_url = format!("{CF_API_BASE}/accounts/{account_id}/workers/scripts/{script_name}/tails");
        let resp = http
            .post(&create_url)
            .bearer_auth(&secret)
            .json(&serde_json::json!({}))
            .send()
            .await
            .map_err(|e| format!("Failed to start Cloudflare Tail: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Cloudflare Tail API returned HTTP {}. Ensure your token has 'Workers Tail: Read' or 'Workers Scripts: Edit'.",
                resp.status()
            ));
        }

        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        let tail_id = body
            .pointer("/result/id")
            .and_then(Value::as_str)
            .ok_or_else(|| "Missing tail id from Cloudflare response".to_string())?
            .to_string();
        let ws_url = body
            .pointer("/result/url")
            .and_then(Value::as_str)
            .ok_or_else(|| "Missing WebSocket URL from Cloudflare response".to_string())?
            .to_string();

        let _ = app.emit(
            "tail:status",
            TailStatusPayload {
                active: true,
                script_name: Some(script_name.clone()),
                message: format!("Connected live tail for '{script_name}'"),
            },
        );

        tauri::async_runtime::spawn(async move {
            let mut req = match ws_url.into_client_request() {
                Ok(r) => r,
                Err(e) => {
                    warn!("Invalid Tail WS URL: {e}");
                    return;
                }
            };
            req.headers_mut().insert(
                "Sec-WebSocket-Protocol",
                HeaderValue::from_static("trace-v1"),
            );

            match tokio_tungstenite::connect_async(req).await {
                Ok((mut ws_stream, _)) => {
                    info!(script = %script_name, "Live Worker Tail WebSocket connected");
                    loop {
                        tokio::select! {
                            _ = rx.changed() => {
                                if *rx.borrow() { break; }
                            }
                            msg = ws_stream.next() => {
                                match msg {
                                    Some(Ok(m)) if m.is_text() || m.is_binary() => {
                                        let bytes = m.into_data();
                                        if let Ok(val) = serde_json::from_slice::<Value>(&bytes) {
                                            let ev = parse_cf_tail_event(&script_name, &val);
                                            let _ = app.emit("tail:event", &ev);
                                        }
                                    }
                                    Some(Ok(_)) => {}
                                    _ => break,
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    warn!("Tail WebSocket failed: {e}");
                }
            }

            // Clean up remote tail session
            let delete_url = format!(
                "{CF_API_BASE}/accounts/{account_id}/workers/scripts/{script_name}/tails/{tail_id}"
            );
            let _ = http.delete(&delete_url).bearer_auth(&secret).send().await;

            let _ = app.emit(
                "tail:status",
                TailStatusPayload {
                    active: false,
                    script_name: None,
                    message: "Live tail disconnected.".into(),
                },
            );
        });

        Ok(())
    }
}

fn parse_cf_tail_event(script_name: &str, val: &Value) -> TailLogEvent {
    let outcome = val
        .get("outcome")
        .and_then(Value::as_str)
        .unwrap_or("ok")
        .to_string();
    let method = val
        .pointer("/event/request/method")
        .and_then(Value::as_str)
        .unwrap_or("EVENT")
        .to_string();
    let url = val
        .pointer("/event/request/url")
        .and_then(Value::as_str)
        .unwrap_or("(scheduled / queue event)")
        .to_string();
    let status = val
        .pointer("/event/response/status")
        .and_then(Value::as_u64)
        .map(|s| s as u16);

    let logs = val
        .get("logs")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|l| {
                    let level = l
                        .get("level")
                        .and_then(Value::as_str)
                        .unwrap_or("log")
                        .to_string();
                    let message = l
                        .get("message")
                        .and_then(Value::as_array)
                        .map(|parts| {
                            parts
                                .iter()
                                .map(|p| {
                                    p.as_str()
                                        .map(String::from)
                                        .unwrap_or_else(|| p.to_string())
                                })
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                    TailConsoleLine { level, message }
                })
                .collect()
        })
        .unwrap_or_default();

    let exceptions = val
        .get("exceptions")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|ex| {
                    let name = ex.get("name").and_then(Value::as_str).unwrap_or("Error");
                    let msg = ex.get("message").and_then(Value::as_str).unwrap_or("");
                    format!("{name}: {msg}")
                })
                .collect()
        })
        .unwrap_or_default();

    TailLogEvent {
        id: Uuid::new_v4().to_string(),
        timestamp: Utc::now().to_rfc3339(),
        script_name: script_name.to_string(),
        outcome,
        method,
        url,
        status,
        logs,
        exceptions,
    }
}
