use serde::{Deserialize, Serialize};

use crate::cloudflare::types::{
    AccountPlanInfo, AccountSnapshot, D1UsageDetail, DailyUsagePoint, R2UsageDetail,
    WorkerUsageDetail,
};
use crate::policy::PolicyConfig;
use crate::rules::{make_fingerprint, EvaluatedFinding, Severity};

// Workers Paid ($5/mo) included quotas & overage rates
const PAID_BASE_USD: f64 = 5.0;
const PAID_WORKERS_REQS_INCLUDED: f64 = 10_000_000.0;
const PAID_WORKERS_REQS_PER_M: f64 = 0.30;
const PAID_WORKERS_CPU_MS_INCLUDED: f64 = 30_000_000.0;
const PAID_WORKERS_CPU_PER_M_MS: f64 = 0.02;
const PAID_D1_READS_INCLUDED: f64 = 25_000_000_000.0;
const PAID_D1_READS_PER_M: f64 = 0.001;
const PAID_D1_WRITES_INCLUDED: f64 = 50_000_000.0;
const PAID_D1_WRITES_PER_M: f64 = 1.00;
const PAID_D1_STORAGE_INCLUDED_GB: f64 = 5.0;
const PAID_D1_STORAGE_PER_GB: f64 = 0.75;
const R2_STORAGE_INCLUDED_GB: f64 = 10.0;
const R2_STORAGE_PER_GB: f64 = 0.015;
const R2_CLASS_A_INCLUDED: f64 = 1_000_000.0;
const R2_CLASS_A_PER_M: f64 = 4.50;
const R2_CLASS_B_INCLUDED: f64 = 10_000_000.0;
const R2_CLASS_B_PER_M: f64 = 0.36;

// Workers Free ($0/mo) daily hard limits
const FREE_WORKERS_REQS_DAILY: f64 = 100_000.0;
const FREE_D1_READS_DAILY: f64 = 5_000_000.0;
const FREE_D1_WRITES_DAILY: f64 = 100_000.0;
const FREE_D1_STORAGE_GB: f64 = 5.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostLineItem {
    pub category: String,
    pub label: String,
    pub included_label: String,
    pub projected_label: String,
    pub quota_pct: f64,
    pub estimated_usd: f64,
    pub is_hard_limit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountCostForecast {
    pub account_id: String,
    pub account_name: String,
    pub plan: AccountPlanInfo,
    pub is_free_tier: bool,
    pub projected_monthly_usd: f64,
    pub workers_requests_30d: u64,
    pub workers_quota_pct: f64,
    pub d1_rows_read_30d: u64,
    pub d1_reads_quota_pct: f64,
    pub d1_rows_written_30d: u64,
    pub d1_writes_quota_pct: f64,
    pub d1_storage_gb: f64,
    pub d1_storage_quota_pct: f64,
    pub r2_storage_gb: f64,
    pub line_items: Vec<CostLineItem>,
    pub daily_trend: Vec<DailyUsagePoint>,
    pub worker_breakdown: Vec<WorkerUsageDetail>,
    pub d1_breakdown: Vec<D1UsageDetail>,
    pub r2_breakdown: Vec<R2UsageDetail>,
    pub insights: Vec<String>,
    pub updated_at: String,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn fmt_num(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn compute_cost_forecast(
    snapshot: &AccountSnapshot,
    plan_override: Option<&str>,
) -> AccountCostForecast {
    let mut plan = snapshot.plan.clone();
    if let Some(ov) = plan_override {
        plan.workers_plan = ov.to_string();
        plan.plan_source = "override".to_string();
    }

    let is_free_tier = plan.workers_plan == "free";
    let u = &snapshot.usage_24h;

    let workers_30d = u.worker_requests_24h.saturating_mul(30);
    let cpu_ms_30d = u.worker_cpu_ms_24h * 30.0;
    let d1_reads_30d = u.d1_rows_read_24h.saturating_mul(30);
    let d1_writes_30d = u.d1_rows_written_24h.saturating_mul(30);
    let d1_storage_gb = u.d1_storage_bytes as f64 / 1_000_000_000.0;
    let r2_storage_gb = u.r2_storage_bytes as f64 / 1_000_000_000.0;
    let r2_a_30d = u.r2_class_a_24h.saturating_mul(30);
    let r2_b_30d = u.r2_class_b_24h.saturating_mul(30);

    let zone_plans_usd: f64 = plan.zone_plans.iter().map(|z| z.monthly_price_usd).sum();
    let paid_zones_count = plan
        .zone_plans
        .iter()
        .filter(|z| z.monthly_price_usd > 0.0)
        .count();

    let mut line_items = Vec::new();
    let mut insights = Vec::new();

    let (workers_quota_pct, d1_reads_quota_pct, d1_writes_quota_pct, d1_storage_quota_pct, total_usd) =
        if is_free_tier {
            let w_pct = round1((u.worker_requests_24h as f64 / FREE_WORKERS_REQS_DAILY) * 100.0);
            let r_pct = round1((u.d1_rows_read_24h as f64 / FREE_D1_READS_DAILY) * 100.0);
            let wr_pct = round1((u.d1_rows_written_24h as f64 / FREE_D1_WRITES_DAILY) * 100.0);
            let s_pct = round1((d1_storage_gb / FREE_D1_STORAGE_GB) * 100.0);

            line_items.push(CostLineItem {
                category: "Plan".into(),
                label: "Workers Free Plan".into(),
                included_label: "Daily hard limits".into(),
                projected_label: "$0.00 base".into(),
                quota_pct: 0.0,
                estimated_usd: 0.0,
                is_hard_limit: false,
            });
            if paid_zones_count > 0 {
                line_items.push(CostLineItem {
                    category: "Zones".into(),
                    label: format!("Paid Zone Subscriptions ({paid_zones_count})"),
                    included_label: "Monthly flat".into(),
                    projected_label: format!("{paid_zones_count} zone(s)"),
                    quota_pct: 100.0,
                    estimated_usd: round2(zone_plans_usd),
                    is_hard_limit: false,
                });
            }
            line_items.push(CostLineItem {
                category: "Workers".into(),
                label: "Workers Requests (24h cap)".into(),
                included_label: "100K / day".into(),
                projected_label: format!("{} / day", fmt_num(u.worker_requests_24h)),
                quota_pct: w_pct,
                estimated_usd: 0.0,
                is_hard_limit: true,
            });
            line_items.push(CostLineItem {
                category: "D1".into(),
                label: "D1 Rows Read (24h cap)".into(),
                included_label: "5M / day".into(),
                projected_label: format!("{} / day", fmt_num(u.d1_rows_read_24h)),
                quota_pct: r_pct,
                estimated_usd: 0.0,
                is_hard_limit: true,
            });
            line_items.push(CostLineItem {
                category: "D1".into(),
                label: "D1 Rows Written (24h cap)".into(),
                included_label: "100K / day".into(),
                projected_label: format!("{} / day", fmt_num(u.d1_rows_written_24h)),
                quota_pct: wr_pct,
                estimated_usd: 0.0,
                is_hard_limit: true,
            });
            line_items.push(CostLineItem {
                category: "D1".into(),
                label: "D1 Storage".into(),
                included_label: "5 GB total".into(),
                projected_label: format!("{:.2} GB", d1_storage_gb),
                quota_pct: s_pct,
                estimated_usd: 0.0,
                is_hard_limit: true,
            });

            if w_pct >= 80.0 || r_pct >= 80.0 || wr_pct >= 80.0 {
                insights.push(
                    "Free Tier daily hard limit nearing/exceeded — upgrade to Workers Paid ($5/mo) to prevent hard 429/limit errors.".into(),
                );
            }

            (w_pct, r_pct, wr_pct, s_pct, round2(zone_plans_usd))
        } else {
            let w_pct = round1((workers_30d as f64 / PAID_WORKERS_REQS_INCLUDED) * 100.0);
            let cpu_pct = round1((cpu_ms_30d / PAID_WORKERS_CPU_MS_INCLUDED) * 100.0);
            let r_pct = round1((d1_reads_30d as f64 / PAID_D1_READS_INCLUDED) * 100.0);
            let wr_pct = round1((d1_writes_30d as f64 / PAID_D1_WRITES_INCLUDED) * 100.0);
            let s_pct = round1((d1_storage_gb / PAID_D1_STORAGE_INCLUDED_GB) * 100.0);
            let r2_s_pct = round1((r2_storage_gb / R2_STORAGE_INCLUDED_GB) * 100.0);
            let r2_a_pct = round1((r2_a_30d as f64 / R2_CLASS_A_INCLUDED) * 100.0);
            let r2_b_pct = round1((r2_b_30d as f64 / R2_CLASS_B_INCLUDED) * 100.0);

            let w_usd = round2(
                ((workers_30d as f64 - PAID_WORKERS_REQS_INCLUDED).max(0.0) / 1_000_000.0)
                    * PAID_WORKERS_REQS_PER_M,
            );
            let cpu_usd = round2(
                ((cpu_ms_30d - PAID_WORKERS_CPU_MS_INCLUDED).max(0.0) / 1_000_000.0)
                    * PAID_WORKERS_CPU_PER_M_MS,
            );
            let d1_r_usd = round2(
                ((d1_reads_30d as f64 - PAID_D1_READS_INCLUDED).max(0.0) / 1_000_000.0)
                    * PAID_D1_READS_PER_M,
            );
            let d1_w_usd = round2(
                ((d1_writes_30d as f64 - PAID_D1_WRITES_INCLUDED).max(0.0) / 1_000_000.0)
                    * PAID_D1_WRITES_PER_M,
            );
            let d1_s_usd = round2(
                (d1_storage_gb - PAID_D1_STORAGE_INCLUDED_GB).max(0.0) * PAID_D1_STORAGE_PER_GB,
            );
            let r2_s_usd =
                round2((r2_storage_gb - R2_STORAGE_INCLUDED_GB).max(0.0) * R2_STORAGE_PER_GB);
            let r2_a_usd = round2(
                ((r2_a_30d as f64 - R2_CLASS_A_INCLUDED).max(0.0) / 1_000_000.0)
                    * R2_CLASS_A_PER_M,
            );
            let r2_b_usd = round2(
                ((r2_b_30d as f64 - R2_CLASS_B_INCLUDED).max(0.0) / 1_000_000.0)
                    * R2_CLASS_B_PER_M,
            );

            line_items.push(CostLineItem {
                category: "Plan".into(),
                label: "Workers Paid Base".into(),
                included_label: "Monthly base".into(),
                projected_label: "Active".into(),
                quota_pct: 100.0,
                estimated_usd: PAID_BASE_USD,
                is_hard_limit: false,
            });
            if paid_zones_count > 0 {
                line_items.push(CostLineItem {
                    category: "Zones".into(),
                    label: format!("Paid Zone Plans ({paid_zones_count})"),
                    included_label: "Pro / Business".into(),
                    projected_label: format!("{paid_zones_count} zone(s)"),
                    quota_pct: 100.0,
                    estimated_usd: round2(zone_plans_usd),
                    is_hard_limit: false,
                });
            }
            line_items.push(CostLineItem {
                category: "Workers".into(),
                label: "Workers Requests".into(),
                included_label: "10M / mo".into(),
                projected_label: format!("{} / mo", fmt_num(workers_30d)),
                quota_pct: w_pct,
                estimated_usd: w_usd,
                is_hard_limit: false,
            });
            line_items.push(CostLineItem {
                category: "Workers".into(),
                label: "Workers CPU Time".into(),
                included_label: "30M ms / mo".into(),
                projected_label: format!("{} ms", fmt_num(cpu_ms_30d as u64)),
                quota_pct: cpu_pct,
                estimated_usd: cpu_usd,
                is_hard_limit: false,
            });
            line_items.push(CostLineItem {
                category: "D1".into(),
                label: "D1 Rows Read".into(),
                included_label: "25B / mo".into(),
                projected_label: format!("{} / mo", fmt_num(d1_reads_30d)),
                quota_pct: r_pct,
                estimated_usd: d1_r_usd,
                is_hard_limit: false,
            });
            line_items.push(CostLineItem {
                category: "D1".into(),
                label: "D1 Rows Written".into(),
                included_label: "50M / mo".into(),
                projected_label: format!("{} / mo", fmt_num(d1_writes_30d)),
                quota_pct: wr_pct,
                estimated_usd: d1_w_usd,
                is_hard_limit: false,
            });
            line_items.push(CostLineItem {
                category: "D1".into(),
                label: "D1 Storage".into(),
                included_label: "5 GB".into(),
                projected_label: format!("{:.2} GB", d1_storage_gb),
                quota_pct: s_pct,
                estimated_usd: d1_s_usd,
                is_hard_limit: false,
            });
            line_items.push(CostLineItem {
                category: "R2".into(),
                label: "R2 Storage & Ops".into(),
                included_label: "10GB / 1M A / 10M B".into(),
                projected_label: format!(
                    "{:.2} GB • {} A / {} B",
                    r2_storage_gb,
                    fmt_num(r2_a_30d),
                    fmt_num(r2_b_30d)
                ),
                quota_pct: r2_s_pct.max(r2_a_pct).max(r2_b_pct),
                estimated_usd: round2(r2_s_usd + r2_a_usd + r2_b_usd),
                is_hard_limit: false,
            });

            let total = round2(
                PAID_BASE_USD
                    + zone_plans_usd
                    + w_usd
                    + cpu_usd
                    + d1_r_usd
                    + d1_w_usd
                    + d1_s_usd
                    + r2_s_usd
                    + r2_a_usd
                    + r2_b_usd,
            );
            (w_pct, r_pct, wr_pct, s_pct, total)
        };

    // Actionable Knowledge Insights
    for db in &u.d1_breakdown {
        if db.avg_rows_per_query >= 2_500.0 && db.queries_24h >= 100 {
            insights.push(format!(
                "D1 '{}' averages {:.0} rows read per query — likely missing an index (full table scan).",
                db.database_name, db.avg_rows_per_query
            ));
        }
    }
    if let Some(top_worker) = u
        .worker_breakdown
        .iter()
        .max_by_key(|w| w.requests_24h)
    {
        if top_worker.requests_24h > 0 && u.worker_requests_24h > 0 {
            let share = (top_worker.requests_24h as f64 / u.worker_requests_24h as f64) * 100.0;
            if share >= 60.0 {
                insights.push(format!(
                    "Worker '{}' accounts for {:.0}% of account traffic ({} reqs/24h).",
                    top_worker.script_name,
                    share,
                    fmt_num(top_worker.requests_24h)
                ));
            }
        }
    }

    AccountCostForecast {
        account_id: snapshot.account.id.clone(),
        account_name: snapshot.account.name.clone(),
        plan,
        is_free_tier,
        projected_monthly_usd: total_usd,
        workers_requests_30d: workers_30d,
        workers_quota_pct,
        d1_rows_read_30d: d1_reads_30d,
        d1_reads_quota_pct,
        d1_rows_written_30d: d1_writes_30d,
        d1_writes_quota_pct,
        d1_storage_gb: round2(d1_storage_gb),
        d1_storage_quota_pct,
        r2_storage_gb: round2(r2_storage_gb),
        line_items,
        daily_trend: u.daily_trend.clone(),
        worker_breakdown: u.worker_breakdown.clone(),
        d1_breakdown: u.d1_breakdown.clone(),
        r2_breakdown: u.r2_breakdown.clone(),
        insights,
        updated_at: chrono::Utc::now().to_rfc3339(),
    }
}

pub fn evaluate_cost_and_audit_rules(
    snapshot: &AccountSnapshot,
    forecast: &AccountCostForecast,
    policy: &PolicyConfig,
) -> Vec<EvaluatedFinding> {
    let mut findings = Vec::new();
    let acc_id = &snapshot.account.id;
    let acc_name = &snapshot.account.name;

    let over_budget = !forecast.is_free_tier
        && forecast.projected_monthly_usd > policy.thresholds.monthly_budget_usd;
    let quota_warn = policy.thresholds.quota_warn_pct;
    let mut hot_quotas = Vec::new();
    if forecast.workers_quota_pct >= quota_warn {
        hot_quotas.push(format!(
            "Workers requests ({:.0}%{})",
            forecast.workers_quota_pct,
            if forecast.is_free_tier { " daily cap" } else { "" }
        ));
    }
    if forecast.d1_reads_quota_pct >= quota_warn {
        hot_quotas.push(format!(
            "D1 rows read ({:.0}%{})",
            forecast.d1_reads_quota_pct,
            if forecast.is_free_tier { " daily cap" } else { "" }
        ));
    }
    if forecast.d1_writes_quota_pct >= quota_warn {
        hot_quotas.push(format!(
            "D1 rows written ({:.0}%{})",
            forecast.d1_writes_quota_pct,
            if forecast.is_free_tier { " daily cap" } else { "" }
        ));
    }
    if forecast.d1_storage_quota_pct >= quota_warn {
        hot_quotas.push(format!("D1 storage ({:.0}%)", forecast.d1_storage_quota_pct));
    }

    if over_budget || !hot_quotas.is_empty() {
        let mut details = Vec::new();
        if over_budget {
            details.push(format!(
                "projected monthly spend ${:.2} exceeds budget ${:.2}",
                forecast.projected_monthly_usd, policy.thresholds.monthly_budget_usd
            ));
        }
        if !hot_quotas.is_empty() {
            details.push(format!("quotas nearing/over limit: {}", hot_quotas.join(", ")));
        }
        findings.push(EvaluatedFinding {
            fingerprint: make_fingerprint("CF-COST-001", acc_id, "account", acc_id),
            rule_id: "CF-COST-001".into(),
            severity: if over_budget || (forecast.is_free_tier && !hot_quotas.is_empty()) {
                Severity::High
            } else {
                Severity::Warning
            },
            category: "runtime".into(),
            account_id: acc_id.clone(),
            account_name: acc_name.clone(),
            app_id: None,
            app_name: None,
            resource_type: "account".into(),
            resource_id: acc_id.clone(),
            resource_name: acc_name.clone(),
            title: if forecast.is_free_tier {
                format!("Free Tier hard-limit alert on '{}'", acc_name)
            } else {
                format!(
                    "Burn-rate alert on '{}': ${:.2}/mo projected",
                    acc_name, forecast.projected_monthly_usd
                )
            },
            description: format!("Plan: {} — {}.", forecast.plan.workers_plan.to_uppercase(), details.join("; ")),
            why_it_matters: if forecast.is_free_tier {
                "Workers Free accounts hit hard daily cutoffs (429 / D1 errors) once limits are reached.".into()
            } else {
                "Unindexed D1 queries or runaway Worker loops can cause unexpected overage bills before the end of the billing cycle.".into()
            },
            remediation: "Open Cost & Activity to inspect the itemized ledger and per-Worker / per-D1 breakdown.".into(),
            dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/billing"),
        });
    }

    // CF-AUDIT-001: Sensitive infrastructure mutations in recent audit logs
    let sensitive: Vec<_> = snapshot
        .audit_logs
        .iter()
        .filter(|e| e.is_sensitive)
        .collect();
    if !sensitive.is_empty() {
        let sample = sensitive
            .iter()
            .take(3)
            .map(|e| format!("{} ({})", e.summary, e.actor_email))
            .collect::<Vec<_>>()
            .join("; ");

        findings.push(EvaluatedFinding {
            fingerprint: make_fingerprint("CF-AUDIT-001", acc_id, "audit_log", acc_id),
            rule_id: "CF-AUDIT-001".into(),
            severity: Severity::Medium,
            category: "security".into(),
            account_id: acc_id.clone(),
            account_name: acc_name.clone(),
            app_id: None,
            app_name: None,
            resource_type: "audit_log".into(),
            resource_id: acc_id.clone(),
            resource_name: format!("{} sensitive change(s) in 7d", sensitive.len()),
            title: format!(
                "{} sensitive Cloudflare config change(s) on '{}'",
                sensitive.len(),
                acc_name
            ),
            description: format!("Recent sensitive audit log activity: {sample}."),
            why_it_matters: "Unexpected DNS edits, secret rotations, or SSL/WAF changes can indicate unauthorized account access or accidental production drift.".into(),
            remediation: "Review the full 7-day Audit Activity explorer in Cost & Activity and inspect before/after diffs.".into(),
            dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/audit-log"),
        });
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloudflare::mock::demo_snapshots;

    #[test]
    fn projects_free_vs_paid_plans_and_generates_d1_insights() {
        let snapshots = demo_snapshots();
        let policy = PolicyConfig::default();

        // Personal Projects is on Workers Free in Demo Mode
        let free_fc = compute_cost_forecast(&snapshots[0], None);
        assert!(free_fc.is_free_tier);
        assert_eq!(free_fc.projected_monthly_usd, 0.0);
        assert!(free_fc.insights.iter().any(|i| i.contains("missing an index")));

        // Switching to Workers Paid calculates itemized overage > $5
        let paid_fc = compute_cost_forecast(&snapshots[0], Some("paid"));
        assert!(!paid_fc.is_free_tier);
        assert!(paid_fc.projected_monthly_usd > 5.0);
        assert!(paid_fc.line_items.len() >= 6);

        // Acme Client Prod is on Workers Paid ($5) + Pro Zone ($20) = >= $25
        let acme_fc = compute_cost_forecast(&snapshots[1], None);
        assert!(!acme_fc.is_free_tier);
        assert!(acme_fc.projected_monthly_usd >= 25.0);

        let findings = evaluate_cost_and_audit_rules(&snapshots[0], &free_fc, &policy);
        let ids: Vec<&str> = findings.iter().map(|f| f.rule_id.as_str()).collect();
        assert!(ids.contains(&"CF-COST-001"), "Expected CF-COST-001 in {ids:?}");
        assert!(ids.contains(&"CF-AUDIT-001"), "Expected CF-AUDIT-001 in {ids:?}");
    }
}
