use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::rules::{EvaluatedFinding, Severity};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyThresholds {
    pub worker_error_rate_pct: f64,
    pub worker_min_requests_1h: u64,
    pub d1_size_warn_pct: f64,
    pub d1_rows_read_1h_threshold: u64,
    pub queue_backlog_threshold: u64,
    pub token_expiry_warn_days: i64,
    pub monthly_budget_usd: f64,
    pub quota_warn_pct: f64,
}

impl Default for PolicyThresholds {
    fn default() -> Self {
        Self {
            worker_error_rate_pct: 2.0,
            worker_min_requests_1h: 50,
            d1_size_warn_pct: 80.0,
            d1_rows_read_1h_threshold: 5_000_000,
            queue_backlog_threshold: 500,
            token_expiry_warn_days: 14,
            monthly_budget_usd: 20.0,
            quota_warn_pct: 85.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyConfig {
    pub name: String,
    pub disabled_rules: Vec<String>,
    pub severity_overrides: HashMap<String, Severity>,
    pub thresholds: PolicyThresholds,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            name: "Default FlareGuard Policy".to_string(),
            disabled_rules: vec![],
            severity_overrides: HashMap::new(),
            thresholds: PolicyThresholds::default(),
        }
    }
}

/// Applies disabled rules and severity overrides from a PolicyConfig onto evaluated findings.
pub fn apply_policy(
    findings: Vec<EvaluatedFinding>,
    policy: &PolicyConfig,
) -> Vec<EvaluatedFinding> {
    let mut out: Vec<EvaluatedFinding> = findings
        .into_iter()
        .filter(|f| !policy.disabled_rules.contains(&f.rule_id))
        .map(|mut f| {
            if let Some(sev) = policy.severity_overrides.get(&f.rule_id) {
                f.severity = *sev;
            }
            f
        })
        .collect();

    out.sort_by(|a, b| {
        b.severity
            .rank()
            .cmp(&a.severity.rank())
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_finding(rule_id: &str, severity: Severity) -> EvaluatedFinding {
        EvaluatedFinding {
            fingerprint: format!("fp-{rule_id}"),
            rule_id: rule_id.into(),
            severity,
            category: "security".into(),
            account_id: "acc1".into(),
            account_name: "Personal".into(),
            app_id: None,
            app_name: None,
            resource_type: "zone".into(),
            resource_id: "z1".into(),
            resource_name: "example.com".into(),
            title: "Test".into(),
            description: "Desc".into(),
            why_it_matters: "Why".into(),
            remediation: "Fix".into(),
            dashboard_url: "https://dash.cloudflare.com".into(),
        }
    }

    #[test]
    fn filters_disabled_rules_and_overrides_severity() {
        let mut policy = PolicyConfig::default();
        policy.disabled_rules.push("CF-SEC-008".into());
        policy
            .severity_overrides
            .insert("CF-SEC-009".into(), Severity::Critical);

        let findings = vec![
            sample_finding("CF-SEC-008", Severity::Medium),
            sample_finding("CF-SEC-009", Severity::Medium),
        ];

        let applied = apply_policy(findings, &policy);
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].rule_id, "CF-SEC-009");
        assert_eq!(applied[0].severity, Severity::Critical);
    }
}
