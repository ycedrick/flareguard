use crate::cloudflare::types::AccountSnapshot;
use crate::policy::PolicyConfig;
use crate::rules::{make_fingerprint, EvaluatedFinding, Severity};

pub fn evaluate_ai_rules(
    snapshot: &AccountSnapshot,
    _policy: &PolicyConfig,
) -> Vec<EvaluatedFinding> {
    let mut findings = Vec::new();
    let acc_id = &snapshot.account.id;
    let acc_name = &snapshot.account.name;

    for gw in &snapshot.ai_gateways {
        // CF-AI-001: Unauthenticated AI Gateway
        if !gw.authentication {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-AI-001", acc_id, "ai_gateway", &gw.id),
                rule_id: "CF-AI-001".into(),
                severity: Severity::Critical,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: None,
                app_name: None,
                resource_type: "ai_gateway".into(),
                resource_id: gw.id.clone(),
                resource_name: gw.name.clone(),
                title: format!("AI Gateway '{}' has authentication disabled", gw.name),
                description: format!(
                    "Cloudflare AI Gateway '{}' does not require a cf-aig-authorization token.",
                    gw.name
                ),
                why_it_matters: "Anyone who discovers your account ID and gateway slug can route requests through it, polluting analytics, hitting rate limits, or consuming stored provider BYOK keys.".into(),
                remediation: "Enable 'Authenticated Gateway' under Cloudflare Dashboard → AI → AI Gateway → Settings and pass the cf-aig-authorization header from your Workers.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/ai/ai-gateway/gateways/{}/settings", gw.id),
            });
        }

        // CF-AI-002: No rate limiting configured on AI Gateway
        let has_rate_limit = gw.rate_limiting_limit.unwrap_or(0) > 0;
        if !has_rate_limit {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-AI-002", acc_id, "ai_gateway", &gw.id),
                rule_id: "CF-AI-002".into(),
                severity: Severity::High,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: None,
                app_name: None,
                resource_type: "ai_gateway".into(),
                resource_id: gw.id.clone(),
                resource_name: gw.name.clone(),
                title: format!("AI Gateway '{}' has no rate limiting configured", gw.name),
                description: format!(
                    "AI Gateway '{}' has no request rate limit set (currently handling {} recent requests).",
                    gw.name, gw.requests_24h
                ),
                why_it_matters: "Without gateway-level rate limiting, a buggy client loop or abusive user can rapidly rack up large OpenAI, Anthropic, or Gemini token bills.".into(),
                remediation: "Configure a sliding or fixed window rate limit under AI Gateway → Settings → Rate Limiting.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/ai/ai-gateway/gateways/{}/settings", gw.id),
            });
        }

        // CF-AI-003: Caching disabled or elevated LLM error rate
        let err_rate = if gw.requests_24h > 0 {
            (gw.errors_24h as f64) / (gw.requests_24h as f64)
        } else {
            0.0
        };
        if (gw.cache_ttl == 0 && gw.requests_24h >= 50) || (gw.requests_24h >= 20 && err_rate >= 0.05)
        {
            let reason = if gw.requests_24h >= 20 && err_rate >= 0.05 && gw.cache_ttl == 0 {
                format!(
                    "Caching is disabled (TTL = 0) and {:.1}% of recent LLM requests failed ({}/{}).",
                    err_rate * 100.0,
                    gw.errors_24h,
                    gw.requests_24h
                )
            } else if gw.requests_24h >= 20 && err_rate >= 0.05 {
                format!(
                    "{:.1}% of recent LLM requests failed ({}/{}).",
                    err_rate * 100.0,
                    gw.errors_24h,
                    gw.requests_24h
                )
            } else {
                format!(
                    "Response caching is disabled (TTL = 0) on an active gateway with {} recent requests.",
                    gw.requests_24h
                )
            };

            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-AI-003", acc_id, "ai_gateway", &gw.id),
                rule_id: "CF-AI-003".into(),
                severity: Severity::Medium,
                category: "runtime".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: None,
                app_name: None,
                resource_type: "ai_gateway".into(),
                resource_id: gw.id.clone(),
                resource_name: gw.name.clone(),
                title: format!("AI Gateway '{}' caching disabled or elevated error rate", gw.name),
                description: reason,
                why_it_matters: "Enabling response caching cuts repeat LLM latency and token spend, while elevated 4xx/5xx rates indicate provider quota exhaustion or malformed prompts.".into(),
                remediation: "Enable a default cache TTL in AI Gateway → Settings and inspect failed requests in FlareGuard's AI Gateway Log Inspector.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/ai/ai-gateway/gateways/{}/logs", gw.id),
            });
        }
    }

    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloudflare::mock::demo_snapshots;

    #[test]
    fn flags_unprotected_demo_ai_gateway_and_passes_hardened_gateway() {
        let snaps = demo_snapshots();
        let policy = PolicyConfig::default();

        // Personal Projects has workout-coach-gw (auth=false, no rate limit, cache_ttl=0 + 6.2% errors)
        let personal_findings = evaluate_ai_rules(&snaps[0], &policy);
        let ids: Vec<&str> = personal_findings.iter().map(|f| f.rule_id.as_str()).collect();
        assert!(ids.contains(&"CF-AI-001"));
        assert!(ids.contains(&"CF-AI-002"));
        assert!(ids.contains(&"CF-AI-003"));

        // Acme Client Production has acme-support-gw (auth=true, rate_limit=120, cache_ttl=3600, <1% errors)
        let acme_findings = evaluate_ai_rules(&snaps[1], &policy);
        assert!(acme_findings.is_empty());
    }
}
