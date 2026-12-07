use crate::cloudflare::types::AccountSnapshot;
use crate::discovery::ResourceAppMap;
use crate::policy::PolicyConfig;
use crate::rules::{make_fingerprint, EvaluatedFinding, Severity};

const D1_MAX_SIZE_BYTES: u64 = 10_000_000_000; // 10 GB

fn lookup_app(
    resource_map: &ResourceAppMap,
    resource_type: &str,
    resource_key: &str,
) -> (Option<String>, Option<String>) {
    resource_map
        .get(&(resource_type.to_string(), resource_key.to_string()))
        .map(|(id, name)| (Some(id.clone()), Some(name.clone())))
        .unwrap_or((None, None))
}

pub fn evaluate_ops_rules(
    snapshot: &AccountSnapshot,
    resource_map: &ResourceAppMap,
    policy: &PolicyConfig,
) -> Vec<EvaluatedFinding> {
    let mut findings = Vec::new();
    let acc_id = &snapshot.account.id;
    let acc_name = &snapshot.account.name;

    let min_reqs = policy.thresholds.worker_min_requests_1h;
    let err_threshold = policy.thresholds.worker_error_rate_pct / 100.0;
    let d1_size_ratio_warn = policy.thresholds.d1_size_warn_pct / 100.0;
    let d1_reads_threshold = policy.thresholds.d1_rows_read_1h_threshold;
    let queue_backlog_threshold = policy.thresholds.queue_backlog_threshold;

    // CF-OPS-001: Worker 5xx / exception rate spike
    for worker in &snapshot.workers {
        if let Some(m) = &worker.metrics {
            if m.requests_1h >= min_reqs {
                let rate = m.errors_1h as f64 / m.requests_1h as f64;
                if rate > err_threshold {
                    let (app_id, app_name) = lookup_app(resource_map, "worker", &worker.name);
                    findings.push(EvaluatedFinding {
                        fingerprint: make_fingerprint("CF-OPS-001", acc_id, "worker", &worker.name),
                        rule_id: "CF-OPS-001".into(),
                        severity: Severity::Critical,
                        category: "runtime".into(),
                        account_id: acc_id.clone(),
                        account_name: acc_name.clone(),
                        app_id,
                        app_name,
                        resource_type: "worker".into(),
                        resource_id: worker.name.clone(),
                        resource_name: worker.name.clone(),
                        title: format!(
                            "Worker '{}' error rate at {:.1}% ({} errors / {} reqs in 1h)",
                            worker.name,
                            rate * 100.0,
                            m.errors_1h,
                            m.requests_1h
                        ),
                        description: format!(
                            "Worker '{}' experienced {} errors out of {} requests in the last hour (p99 CPU: {:.1} ms).",
                            worker.name, m.errors_1h, m.requests_1h, m.cpu_time_p99_ms
                        ),
                        why_it_matters: "Elevated Worker errors indicate live production failures, unhandled exceptions, or CPU/memory limit breaches.".into(),
                        remediation: format!(
                            "Stream live logs with `npx wrangler tail {}` and inspect recent deployments or upstream D1/R2 errors.",
                            worker.name
                        ),
                        dashboard_url: format!(
                            "https://dash.cloudflare.com/{acc_id}/workers/services/view/{}/production/metrics",
                            worker.name
                        ),
                    });
                }
            }
        }
    }

    // CF-OPS-002: D1 size approaching limit or read-row spike
    for db in &snapshot.d1_databases {
        let size_ratio = db.file_size_bytes as f64 / D1_MAX_SIZE_BYTES as f64;
        let rows_read_1h = db.metrics.as_ref().map(|m| m.rows_read_1h).unwrap_or(0);

        if size_ratio >= d1_size_ratio_warn || rows_read_1h >= d1_reads_threshold {
            let (app_id, app_name) = lookup_app(resource_map, "d1", &db.uuid);
            let mut reasons = Vec::new();
            if size_ratio >= d1_size_ratio_warn {
                reasons.push(format!(
                    "storage at {:.2} GB ({:.0}% of 10 GB limit)",
                    db.file_size_bytes as f64 / 1_000_000_000.0,
                    size_ratio * 100.0
                ));
            }
            if rows_read_1h >= d1_reads_threshold {
                reasons.push(format!(
                    "{:.2}M rows read in last hour",
                    rows_read_1h as f64 / 1_000_000.0
                ));
            }

            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-OPS-002", acc_id, "d1", &db.uuid),
                rule_id: "CF-OPS-002".into(),
                severity: Severity::Warning,
                category: "runtime".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id,
                app_name,
                resource_type: "d1".into(),
                resource_id: db.uuid.clone(),
                resource_name: db.name.clone(),
                title: format!("D1 database '{}' usage alert: {}", db.name, reasons.join(" & ")),
                description: format!(
                    "Database '{}' ({} tables) triggered usage thresholds: {}.",
                    db.name,
                    db.num_tables,
                    reasons.join(", ")
                ),
                why_it_matters: "Unindexed queries can burn through millions of D1 rows read quickly, and hitting the 10 GB database limit causes write failures.".into(),
                remediation: "Inspect hot queries with `EXPLAIN QUERY PLAN`, add missing indexes, and archive or prune old rows.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/workers/d1/databases/{}", db.uuid),
            });
        }
    }

    // CF-OPS-003: Worker Cron Trigger failures in last 24h
    for worker in &snapshot.workers {
        for trigger in &worker.cron_triggers {
            if trigger.failures_24h > 0 {
                let (app_id, app_name) = lookup_app(resource_map, "worker", &worker.name);
                let res_id = format!("{}:{}", worker.name, trigger.cron);
                findings.push(EvaluatedFinding {
                    fingerprint: make_fingerprint("CF-OPS-003", acc_id, "worker", &res_id),
                    rule_id: "CF-OPS-003".into(),
                    severity: Severity::High,
                    category: "runtime".into(),
                    account_id: acc_id.clone(),
                    account_name: acc_name.clone(),
                    app_id,
                    app_name,
                    resource_type: "worker".into(),
                    resource_id: res_id,
                    resource_name: format!("{} ({})", worker.name, trigger.cron),
                    title: format!(
                        "Cron '{}' on '{}' failed {} / {} runs (24h)",
                        trigger.cron, worker.name, trigger.failures_24h, trigger.executions_24h
                    ),
                    description: format!(
                        "Scheduled Cron Trigger '{}' for Worker '{}' recorded {} failed execution(s) in the last 24 hours.",
                        trigger.cron, worker.name, trigger.failures_24h
                    ),
                    why_it_matters: "Background jobs like billing syncs, cleanup tasks, and backups fail silently when Cron Triggers throw uncaught exceptions or time out.".into(),
                    remediation: format!(
                        "Inspect scheduled handler logs via `npx wrangler tail {}` and verify upstream bindings or timeouts.",
                        worker.name
                    ),
                    dashboard_url: format!(
                        "https://dash.cloudflare.com/{acc_id}/workers/services/view/{}/production/triggers",
                        worker.name
                    ),
                });
            }
        }
    }

    // CF-OPS-004: Cloudflare Queue backlog spike or missing Dead-Letter Queue
    for q in &snapshot.queues {
        let high_backlog = q.backlog_messages >= queue_backlog_threshold;
        let missing_dlq = q.consumers_total > 0 && !q.has_dlq;
        if high_backlog || missing_dlq {
            let mut reasons = Vec::new();
            if high_backlog {
                reasons.push(format!("{} unprocessed messages in backlog", q.backlog_messages));
            }
            if missing_dlq {
                reasons.push("no Dead-Letter Queue (DLQ) configured".to_string());
            }
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-OPS-004", acc_id, "queue", &q.id),
                rule_id: "CF-OPS-004".into(),
                severity: if high_backlog {
                    Severity::High
                } else {
                    Severity::Warning
                },
                category: "runtime".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: None,
                app_name: None,
                resource_type: "queue".into(),
                resource_id: q.id.clone(),
                resource_name: q.name.clone(),
                title: format!("Queue '{}' reliability alert: {}", q.name, reasons.join(" & ")),
                description: format!(
                    "Cloudflare Queue '{}' ({} consumer(s)) flagged: {}.",
                    q.name,
                    q.consumers_total,
                    reasons.join("; ")
                ),
                why_it_matters: "Growing backlogs signal stalled or crashing consumers, and without a Dead-Letter Queue failed messages are permanently dropped after retries.".into(),
                remediation: "Configure `dead_letter_queue` in your consumer's wrangler config and inspect consumer Worker error logs.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/workers/queues/{}", q.id),
            });
        }
    }

    // CF-OPS-005: Cloudflare Pages failed latest deployment
    for page in &snapshot.pages_projects {
        if page.latest_deployment_status == "failure" {
            let (app_id, app_name) = lookup_app(resource_map, "pages", &page.name);
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-OPS-005", acc_id, "pages", &page.name),
                rule_id: "CF-OPS-005".into(),
                severity: Severity::High,
                category: "runtime".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id,
                app_name,
                resource_type: "pages".into(),
                resource_id: page.name.clone(),
                resource_name: page.name.clone(),
                title: format!("Pages project '{}' latest deployment failed", page.name),
                description: format!(
                    "The most recent deployment on branch '{}' for Cloudflare Pages project '{}' failed.",
                    page.production_branch, page.name
                ),
                why_it_matters: "Production frontend updates are blocked and out of sync with your Git repository until the build error is fixed.".into(),
                remediation: "Inspect the build log in Cloudflare Dashboard → Workers & Pages → Deployments and redeploy.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/pages/view/{}", page.name),
            });
        }
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloudflare::mock::demo_snapshots;
    use crate::discovery::discover_apps;

    #[test]
    fn detects_worker_error_spike_d1_cron_and_queue_on_demo_snapshot() {
        let snapshots = demo_snapshots();
        let (_, map) = discover_apps(&snapshots[0]);
        let findings = evaluate_ops_rules(&snapshots[0], &map, &PolicyConfig::default());
        let ids: Vec<&str> = findings.iter().map(|f| f.rule_id.as_str()).collect();

        assert!(ids.contains(&"CF-OPS-001"), "Expected CF-OPS-001 in {ids:?}");
        assert!(ids.contains(&"CF-OPS-002"), "Expected CF-OPS-002 in {ids:?}");
        assert!(ids.contains(&"CF-OPS-003"), "Expected CF-OPS-003 in {ids:?}");
        assert!(ids.contains(&"CF-OPS-004"), "Expected CF-OPS-004 in {ids:?}");
    }

    #[test]
    fn healthy_acme_account_triggers_no_ops_alerts() {
        let snapshots = demo_snapshots();
        let (_, map) = discover_apps(&snapshots[1]);
        let findings = evaluate_ops_rules(&snapshots[1], &map, &PolicyConfig::default());
        assert!(findings.is_empty(), "Expected no ops alerts, got {findings:?}");
    }
}
