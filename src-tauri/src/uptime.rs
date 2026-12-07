use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::cloudflare::types::AccountSnapshot;
use crate::rules::{make_fingerprint, EvaluatedFinding, Severity};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointCheckRecord {
    pub domain: String,
    pub account_id: String,
    pub account_name: String,
    pub status_code: Option<u16>,
    pub latency_ms: u64,
    pub ok: bool,
    pub error_message: Option<String>,
    pub checked_at: String,
}

pub async fn probe_account_endpoints(
    snapshot: &AccountSnapshot,
    demo_mode: bool,
) -> Vec<EndpointCheckRecord> {
    let now = Utc::now().to_rfc3339();
    let mut domains: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for w in &snapshot.workers {
        for d in &w.custom_domains {
            if seen.insert(d.clone()) {
                domains.push(d.clone());
            }
        }
    }
    for p in &snapshot.pages_projects {
        for d in &p.custom_domains {
            if seen.insert(d.clone()) {
                domains.push(d.clone());
            }
        }
    }

    if demo_mode {
        return domains
            .into_iter()
            .map(|domain| {
                let is_down = domain.contains("api.workouttracker.dev");
                EndpointCheckRecord {
                    domain,
                    account_id: snapshot.account.id.clone(),
                    account_name: snapshot.account.name.clone(),
                    status_code: Some(if is_down { 502 } else { 200 }),
                    latency_ms: if is_down { 412 } else { 64 },
                    ok: !is_down,
                    error_message: if is_down {
                        Some("HTTP 502 Bad Gateway from edge probe".into())
                    } else {
                        None
                    },
                    checked_at: now.clone(),
                }
            })
            .collect();
    }

    let client = Client::builder()
        .user_agent("FlareGuard-Uptime/3.5")
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap_or_else(|_| Client::new());

    let mut out = Vec::new();
    for domain in domains.into_iter().take(20) {
        let url = format!("https://{domain}");
        let start = Instant::now();
        let res = client.head(&url).send().await;
        let res = match res {
            Ok(r) if r.status().as_u16() == 405 => client.get(&url).send().await,
            other => other,
        };
        let latency_ms = start.elapsed().as_millis() as u64;

        match res {
            Ok(r) => {
                let code = r.status().as_u16();
                let ok = code < 500;
                out.push(EndpointCheckRecord {
                    domain,
                    account_id: snapshot.account.id.clone(),
                    account_name: snapshot.account.name.clone(),
                    status_code: Some(code),
                    latency_ms,
                    ok,
                    error_message: if ok {
                        None
                    } else {
                        Some(format!("Server returned HTTP {code}"))
                    },
                    checked_at: now.clone(),
                });
            }
            Err(e) => {
                out.push(EndpointCheckRecord {
                    domain,
                    account_id: snapshot.account.id.clone(),
                    account_name: snapshot.account.name.clone(),
                    status_code: None,
                    latency_ms,
                    ok: false,
                    error_message: Some(e.to_string()),
                    checked_at: now.clone(),
                });
            }
        }
    }

    out
}

pub fn evaluate_uptime_rules(checks: &[EndpointCheckRecord]) -> Vec<EvaluatedFinding> {
    checks
        .iter()
        .filter(|c| !c.ok)
        .map(|c| EvaluatedFinding {
            fingerprint: make_fingerprint("CF-OPS-006", &c.account_id, "endpoint", &c.domain),
            rule_id: "CF-OPS-006".into(),
            severity: Severity::Critical,
            category: "runtime".into(),
            account_id: c.account_id.clone(),
            account_name: c.account_name.clone(),
            app_id: None,
            app_name: None,
            resource_type: "endpoint".into(),
            resource_id: c.domain.clone(),
            resource_name: c.domain.clone(),
            title: format!(
                "Endpoint '{}' unreachable or returning 5xx ({})",
                c.domain,
                c.status_code
                    .map(|s| format!("HTTP {s}"))
                    .unwrap_or_else(|| "Connection Error".into())
            ),
            description: format!(
                "Local edge probe to https://{} failed in {}ms: {}.",
                c.domain,
                c.latency_ms,
                c.error_message.as_deref().unwrap_or("Unknown error")
            ),
            why_it_matters: "Production users hitting this custom domain are actively experiencing errors or downtime.".into(),
            remediation: "Open Live Worker Tail or Worker Deployments to inspect errors and roll back if caused by a recent release.".into(),
            dashboard_url: format!("https://dash.cloudflare.com/{}", c.account_id),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_cf_ops_006_only_for_unhealthy_endpoints() {
        let checks = vec![
            EndpointCheckRecord {
                domain: "healthy.app".into(),
                account_id: "acc1".into(),
                account_name: "Personal".into(),
                status_code: Some(200),
                latency_ms: 45,
                ok: true,
                error_message: None,
                checked_at: "".into(),
            },
            EndpointCheckRecord {
                domain: "down.app".into(),
                account_id: "acc1".into(),
                account_name: "Personal".into(),
                status_code: Some(502),
                latency_ms: 320,
                ok: false,
                error_message: Some("HTTP 502".into()),
                checked_at: "".into(),
            },
        ];
        let findings = evaluate_uptime_rules(&checks);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule_id, "CF-OPS-006");
        assert_eq!(findings[0].resource_name, "down.app");
    }
}
