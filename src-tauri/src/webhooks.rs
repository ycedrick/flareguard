use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::warn;

use crate::db::Database;
use crate::keychain;
use crate::rules::{EvaluatedFinding, Severity};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookProfile {
    pub id: String,
    pub name: String,
    pub kind: String,         // "discord" | "slack" | "telegram" | "teams" | "ntfy" | "generic"
    pub min_severity: String, // "critical" | "high"
    pub enabled: bool,
    pub created_at: String,
}

pub fn keychain_key_for_webhook(id: &str) -> String {
    format!("webhook:{id}")
}

pub fn format_webhook_payload(kind: &str, title: &str, lines: &[String]) -> Value {
    let body_text = lines.join("\n");
    match kind {
        "discord" => json!({
            "username": "FlareGuard",
            "embeds": [{
                "title": title,
                "description": body_text,
                "color": 16345110
            }]
        }),
        "slack" => json!({
            "text": format!("*{title}*\n{body_text}"),
            "blocks": [
                {
                    "type": "header",
                    "text": { "type": "plain_text", "text": title }
                },
                {
                    "type": "section",
                    "text": { "type": "mrkdwn", "text": body_text }
                }
            ]
        }),
        "teams" => json!({
            "@type": "MessageCard",
            "@context": "http://schema.org/extensions",
            "summary": title,
            "themeColor": "F97316",
            "title": title,
            "text": body_text
        }),
        "telegram" => json!({
            "text": format!("{title}\n\n{body_text}"),
            "parse_mode": "Markdown"
        }),
        _ => json!({
            "source": "FlareGuard",
            "title": title,
            "findings": lines
        }),
    }
}

async fn post_to_webhook(
    client: &Client,
    kind: &str,
    url: &str,
    title: &str,
    lines: &[String],
) -> Result<(), String> {
    let resp = if kind == "ntfy" {
        client
            .post(url)
            .header("Title", title)
            .header("Priority", "high")
            .header("Tags", "shield,warning")
            .body(lines.join("\n"))
            .send()
            .await
    } else {
        let payload = format_webhook_payload(kind, title, lines);
        client.post(url).json(&payload).send().await
    };

    match resp {
        Ok(r) if r.status().is_success() => Ok(()),
        Ok(r) => Err(format!("Webhook returned HTTP {}", r.status())),
        Err(e) => Err(format!("Webhook request failed: {e}")),
    }
}

pub async fn dispatch_webhooks(db: &Database, new_findings: &[EvaluatedFinding]) {
    if new_findings.is_empty() {
        return;
    }
    let Ok(hooks) = db.list_webhooks() else {
        return;
    };
    let enabled_hooks: Vec<_> = hooks.into_iter().filter(|h| h.enabled).collect();
    if enabled_hooks.is_empty() {
        return;
    }

    let client = Client::builder()
        .user_agent("FlareGuard/3.0")
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap_or_else(|_| Client::new());

    for hook in enabled_hooks {
        let min_rank = match hook.min_severity.as_str() {
            "critical" => Severity::Critical.rank(),
            _ => Severity::High.rank(),
        };
        let matching: Vec<&EvaluatedFinding> = new_findings
            .iter()
            .filter(|f| f.severity.rank() >= min_rank)
            .collect();
        if matching.is_empty() {
            continue;
        }

        let Ok(url) = keychain::get_token(&keychain_key_for_webhook(&hook.id)) else {
            warn!(webhook_id = %hook.id, "Webhook URL missing from OS Keychain");
            continue;
        };

        let title = format!(
            "FlareGuard: {} new Cloudflare alert(s)",
            matching.len()
        );
        let lines: Vec<String> = matching
            .iter()
            .take(8)
            .map(|f| {
                format!(
                    "[{}] {} ({}) — {}",
                    f.severity.as_str().to_uppercase(),
                    f.rule_id,
                    f.account_name,
                    f.title
                )
            })
            .collect();

        if let Err(e) = post_to_webhook(&client, &hook.kind, &url, &title, &lines).await {
            warn!(webhook_name = %hook.name, "Failed to deliver webhook: {e}");
        }
    }
}

pub async fn send_test_webhook(db: &Database, webhook_id: &str) -> Result<String, String> {
    let hooks = db.list_webhooks().map_err(|e| e.to_string())?;
    let hook = hooks
        .into_iter()
        .find(|h| h.id == webhook_id)
        .ok_or_else(|| "Webhook not found.".to_string())?;

    let url = keychain::get_token(&keychain_key_for_webhook(&hook.id))
        .map_err(|e| format!("Could not read webhook URL from OS Keychain: {e}"))?;

    let client = Client::builder()
        .user_agent("FlareGuard/3.0")
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let lines = vec![
        "This is a test notification from FlareGuard v3.0.".to_string(),
        format!(
            "Channel: {} ({}) • Threshold: {}+",
            hook.name, hook.kind, hook.min_severity
        ),
    ];

    post_to_webhook(
        &client,
        &hook.kind,
        &url,
        "FlareGuard Test Alert",
        &lines,
    )
    .await?;

    Ok(format!("Test alert delivered to '{}'!", hook.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_discord_slack_teams_and_telegram_payloads() {
        let lines = vec!["[CRITICAL] CF-SEC-001 — Test".into()];
        let discord = format_webhook_payload("discord", "Alert", &lines);
        assert!(discord.get("embeds").is_some());

        let slack = format_webhook_payload("slack", "Alert", &lines);
        assert!(slack.get("blocks").is_some());

        let teams = format_webhook_payload("teams", "Alert", &lines);
        assert_eq!(teams.get("@type").and_then(Value::as_str), Some("MessageCard"));

        let tg = format_webhook_payload("telegram", "Alert", &lines);
        assert!(tg.get("text").and_then(Value::as_str).unwrap().contains("CF-SEC-001"));
    }
}
