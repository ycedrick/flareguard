pub mod ai;
pub mod ops;
pub mod security;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::cloudflare::types::AccountSnapshot;
use crate::discovery::ResourceAppMap;
use crate::policy::PolicyConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Critical,
    High,
    Medium,
    Warning,
}

impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Severity::Critical => "critical",
            Severity::High => "high",
            Severity::Medium => "medium",
            Severity::Warning => "warning",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "critical" => Severity::Critical,
            "high" => Severity::High,
            "medium" => Severity::Medium,
            _ => Severity::Warning,
        }
    }

    pub fn rank(&self) -> u8 {
        match self {
            Severity::Critical => 4,
            Severity::High => 3,
            Severity::Medium => 2,
            Severity::Warning => 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleDefinition {
    pub id: String,
    pub severity: Severity,
    pub category: String,
    pub resource_type: String,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedFinding {
    pub fingerprint: String,
    pub rule_id: String,
    pub severity: Severity,
    pub category: String,
    pub account_id: String,
    pub account_name: String,
    pub app_id: Option<String>,
    pub app_name: Option<String>,
    pub resource_type: String,
    pub resource_id: String,
    pub resource_name: String,
    pub title: String,
    pub description: String,
    pub why_it_matters: String,
    pub remediation: String,
    pub dashboard_url: String,
}

pub fn make_fingerprint(
    rule_id: &str,
    account_id: &str,
    resource_type: &str,
    resource_id: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("{rule_id}|{account_id}|{resource_type}|{resource_id}"));
    hex::encode(hasher.finalize())
}

pub fn evaluate_account(
    snapshot: &AccountSnapshot,
    resource_map: &ResourceAppMap,
    policy: &PolicyConfig,
) -> Vec<EvaluatedFinding> {
    let mut findings = Vec::new();
    findings.extend(security::evaluate_security_rules(snapshot, resource_map, policy));
    findings.extend(ops::evaluate_ops_rules(snapshot, resource_map, policy));
    findings.extend(ai::evaluate_ai_rules(snapshot, policy));
    findings.sort_by(|a, b| {
        b.severity
            .rank()
            .cmp(&a.severity.rank())
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });
    findings
}

pub fn rule_catalog() -> Vec<RuleDefinition> {
    vec![
        RuleDefinition {
            id: "CF-SEC-001".into(),
            severity: Severity::Critical,
            category: "security".into(),
            resource_type: "worker".into(),
            title: "Worker exposed on *.workers.dev alongside custom domain".into(),
            description: "Flags Workers with a custom domain whose default *.workers.dev subdomain is still enabled, bypassing Zone WAF and Access rules.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-002".into(),
            severity: Severity::Critical,
            category: "security".into(),
            resource_type: "zone".into(),
            title: "Weak Zone SSL/TLS encryption mode".into(),
            description: "Flags zones set to 'off' or 'flexible' SSL instead of 'full' or 'strict'.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-003".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "zone".into(),
            title: "Always Use HTTPS disabled".into(),
            description: "Flags zones that do not automatically redirect HTTP requests to HTTPS.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-004".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "zone".into(),
            title: "Minimum TLS version below 1.2".into(),
            description: "Flags zones still allowing deprecated TLS 1.0 or TLS 1.1 connections.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-005".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "zone".into(),
            title: "HSTS disabled on Zone".into(),
            description: "Flags zones without HTTP Strict Transport Security enabled.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-006".into(),
            severity: Severity::Critical,
            category: "security".into(),
            resource_type: "r2".into(),
            title: "R2 bucket publicly accessible".into(),
            description: "Flags R2 buckets with r2.dev or public custom domains enabled.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-007".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "worker".into(),
            title: "Potential secret stored as plaintext Worker env var".into(),
            description: "Flags plain_text Worker bindings whose names match secret patterns (SECRET, KEY, TOKEN, PASSWORD).".into(),
        },
        RuleDefinition {
            id: "CF-SEC-008".into(),
            severity: Severity::Medium,
            category: "security".into(),
            resource_type: "zone".into(),
            title: "Zone DNSSEC not enabled".into(),
            description: "Flags zones where DNSSEC is disabled or inactive.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-009".into(),
            severity: Severity::Medium,
            category: "security".into(),
            resource_type: "dns_record".into(),
            title: "Unproxied A/AAAA record exposing origin IP".into(),
            description: "Flags grey-cloud (DNS-only) A/AAAA records that reveal origin server IPs directly.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-010".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "token".into(),
            title: "API Token expiring within 14 days".into(),
            description: "Warns before a connected Cloudflare API token expires so monitoring never silently breaks.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-011".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "zone".into(),
            title: "Zone missing Rate Limiting or WAF ruleset".into(),
            description: "Flags zones hosting public Worker/API domains without active Rate Limiting or Managed/Custom WAF rulesets.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-012".into(),
            severity: Severity::Critical,
            category: "security".into(),
            resource_type: "dns_record".into(),
            title: "Dangling CNAME record (subdomain takeover risk)".into(),
            description: "Flags CNAME records pointing to deleted Workers or unclaimed external SaaS targets returning NXDOMAIN.".into(),
        },
        RuleDefinition {
            id: "CF-OPS-001".into(),
            severity: Severity::Critical,
            category: "runtime".into(),
            resource_type: "worker".into(),
            title: "Worker 5xx / exception error-rate spike".into(),
            description: "Alerts when a Worker's 1-hour error rate exceeds 2.0% across at least 50 requests.".into(),
        },
        RuleDefinition {
            id: "CF-OPS-002".into(),
            severity: Severity::Warning,
            category: "runtime".into(),
            resource_type: "d1".into(),
            title: "D1 database size or read-row anomaly".into(),
            description: "Alerts when D1 storage exceeds 80% of 10 GB or 1-hour rows read exceeds 5M.".into(),
        },
        RuleDefinition {
            id: "CF-OPS-003".into(),
            severity: Severity::High,
            category: "runtime".into(),
            resource_type: "worker".into(),
            title: "Worker Cron Trigger failures".into(),
            description: "Alerts when scheduled Worker Cron Triggers fail executions in the last 24 hours.".into(),
        },
        RuleDefinition {
            id: "CF-OPS-004".into(),
            severity: Severity::Warning,
            category: "runtime".into(),
            resource_type: "queue".into(),
            title: "Queue backlog spike or missing Dead-Letter Queue".into(),
            description: "Flags Cloudflare Queues with growing unprocessed message backlogs or consumers without a Dead-Letter Queue.".into(),
        },
        RuleDefinition {
            id: "CF-DRIFT-001".into(),
            severity: Severity::High,
            category: "drift".into(),
            resource_type: "worker".into(),
            title: "Local wrangler config drifted from live Worker".into(),
            description: "Detects mismatches between local wrangler.toml / wrangler.jsonc settings (workers_dev, D1, R2 bindings) and deployed Cloudflare Workers.".into(),
        },
        RuleDefinition {
            id: "CF-AUDIT-001".into(),
            severity: Severity::Medium,
            category: "security".into(),
            resource_type: "audit_log".into(),
            title: "Sensitive Cloudflare config change in 24h audit logs".into(),
            description: "Surfaces sensitive DNS, secret, SSL, WAF, R2, or token mutations recorded in account audit logs over the last 24 hours.".into(),
        },
        RuleDefinition {
            id: "CF-COST-001".into(),
            severity: Severity::Warning,
            category: "runtime".into(),
            resource_type: "account".into(),
            title: "Projected monthly cost or quota burn-rate alert".into(),
            description: "Alerts when 30-day extrapolated spend exceeds your configured budget or included Workers/D1 quotas exceed the warning threshold.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-013".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "pages".into(),
            title: "Pages *.pages.dev preview URL unprotected by Access".into(),
            description: "Flags Cloudflare Pages projects using custom domains whose default *.pages.dev preview deployments have no Zero Trust Access policy.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-014".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "access".into(),
            title: "Zero Trust Access misconfiguration or unprotected admin/staging host".into(),
            description: "Flags Access apps with an Everyone bypass policy or admin/staging/internal subdomains lacking Cloudflare Access protection.".into(),
        },
        RuleDefinition {
            id: "CF-OPS-005".into(),
            severity: Severity::High,
            category: "runtime".into(),
            resource_type: "pages".into(),
            title: "Cloudflare Pages latest deployment failed".into(),
            description: "Alerts when a Pages project's most recent production deployment ended in failure.".into(),
        },
        RuleDefinition {
            id: "CF-OPS-006".into(),
            severity: Severity::Critical,
            category: "runtime".into(),
            resource_type: "endpoint".into(),
            title: "Custom domain endpoint unreachable or returning 5xx".into(),
            description: "Local HTTP edge probe detected a 5xx response or connection failure on a discovered custom domain.".into(),
        },
        RuleDefinition {
            id: "CF-SEC-015".into(),
            severity: Severity::Critical,
            category: "security".into(),
            resource_type: "zone".into(),
            title: "SSL/TLS certificate expired, failed, or expiring soon".into(),
            description: "Monitors Zone Edge Certificate packs for pending validation, failures, or expiration within 14 days.".into(),
        },
        RuleDefinition {
            id: "CF-AI-001".into(),
            severity: Severity::Critical,
            category: "security".into(),
            resource_type: "ai_gateway".into(),
            title: "AI Gateway authentication is disabled".into(),
            description: "Flags Cloudflare AI Gateways that do not require cf-aig-authorization, preventing unauthorized callers from using your gateway.".into(),
        },
        RuleDefinition {
            id: "CF-AI-002".into(),
            severity: Severity::High,
            category: "security".into(),
            resource_type: "ai_gateway".into(),
            title: "AI Gateway has no rate limiting configured".into(),
            description: "Flags AI Gateways without a request rate limit to guard against runaway LLM token bills.".into(),
        },
        RuleDefinition {
            id: "CF-AI-003".into(),
            severity: Severity::Medium,
            category: "runtime".into(),
            resource_type: "ai_gateway".into(),
            title: "AI Gateway caching disabled or elevated error rate".into(),
            description: "Alerts when an active AI Gateway has response caching disabled (TTL = 0) or >5% failed LLM requests.".into(),
        },
    ]
}
