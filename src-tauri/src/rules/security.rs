use chrono::{DateTime, Duration, Utc};

use crate::cloudflare::types::AccountSnapshot;
use crate::discovery::ResourceAppMap;
use crate::policy::PolicyConfig;
use crate::rules::{make_fingerprint, EvaluatedFinding, Severity};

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

fn looks_like_secret_name(name: &str) -> bool {
    let upper = name.to_uppercase();
    if upper.contains("PUBLIC") || upper.contains("SITE_KEY") || upper.contains("PUBLISHABLE") {
        return false;
    }
    const PATTERNS: [&str; 8] = [
        "SECRET",
        "API_KEY",
        "PRIVATE_KEY",
        "_KEY",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "CREDENTIAL",
    ];
    PATTERNS.iter().any(|p| upper.contains(p))
}

pub fn evaluate_security_rules(
    snapshot: &AccountSnapshot,
    resource_map: &ResourceAppMap,
    policy: &PolicyConfig,
) -> Vec<EvaluatedFinding> {
    let mut findings = Vec::new();
    let acc_id = &snapshot.account.id;
    let acc_name = &snapshot.account.name;

    // Worker rules: CF-SEC-001, CF-SEC-007
    for worker in &snapshot.workers {
        let (app_id, app_name) = lookup_app(resource_map, "worker", &worker.name);
        let worker_url = format!(
            "https://dash.cloudflare.com/{acc_id}/workers/services/view/{}/production/settings",
            worker.name
        );

        if worker.workers_dev_enabled && !worker.custom_domains.is_empty() {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-001", acc_id, "worker", &worker.name),
                rule_id: "CF-SEC-001".into(),
                severity: Severity::Critical,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: app_id.clone(),
                app_name: app_name.clone(),
                resource_type: "worker".into(),
                resource_id: worker.name.clone(),
                resource_name: worker.name.clone(),
                title: format!("'{}' exposes *.workers.dev alongside custom domain", worker.name),
                description: format!(
                    "Worker '{}' is attached to custom domain(s) [{}], but its default *.workers.dev route is still enabled.",
                    worker.name,
                    worker.custom_domains.join(", ")
                ),
                why_it_matters: "Attackers can hit the *.workers.dev URL directly and bypass Zone-level WAF, Rate Limiting, Bot Management, and Cloudflare Access policies.".into(),
                remediation: "Set `workers_dev = false` in wrangler.toml / wrangler.jsonc and redeploy, or use 1-Click Fix below.".into(),
                dashboard_url: worker_url.clone(),
            });
        }

        for binding in &worker.bindings {
            if binding.binding_type == "plain_text" && looks_like_secret_name(&binding.name) {
                let res_id = format!("{}:{}", worker.name, binding.name);
                findings.push(EvaluatedFinding {
                    fingerprint: make_fingerprint("CF-SEC-007", acc_id, "worker", &res_id),
                    rule_id: "CF-SEC-007".into(),
                    severity: Severity::High,
                    category: "security".into(),
                    account_id: acc_id.clone(),
                    account_name: acc_name.clone(),
                    app_id: app_id.clone(),
                    app_name: app_name.clone(),
                    resource_type: "worker".into(),
                    resource_id: res_id,
                    resource_name: format!("{} ({})", worker.name, binding.name),
                    title: format!("Plaintext var '{}' looks like a secret", binding.name),
                    description: format!(
                        "Worker '{}' defines '{}' as a plaintext environment variable instead of an encrypted Worker Secret.",
                        worker.name, binding.name
                    ),
                    why_it_matters: "Plaintext vars are readable in the Cloudflare Dashboard, API responses, and source configs, increasing credential leakage risk.".into(),
                    remediation: format!(
                        "Remove '{}' from [vars] in wrangler config and store it encrypted via: npx wrangler secret put {}",
                        binding.name, binding.name
                    ),
                    dashboard_url: worker_url.clone(),
                });
            }
        }
    }

    // R2 rules: CF-SEC-006
    for bucket in &snapshot.r2_buckets {
        if bucket.r2_dev_enabled || !bucket.public_custom_domains.is_empty() {
            let (app_id, app_name) = lookup_app(resource_map, "r2", &bucket.name);
            let mut vectors = Vec::new();
            if bucket.r2_dev_enabled {
                vectors.push("r2.dev subdomain".to_string());
            }
            if !bucket.public_custom_domains.is_empty() {
                vectors.push(format!(
                    "custom domain(s): {}",
                    bucket.public_custom_domains.join(", ")
                ));
            }
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-006", acc_id, "r2", &bucket.name),
                rule_id: "CF-SEC-006".into(),
                severity: Severity::Critical,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id,
                app_name,
                resource_type: "r2".into(),
                resource_id: bucket.name.clone(),
                resource_name: bucket.name.clone(),
                title: format!("R2 bucket '{}' has public internet access", bucket.name),
                description: format!(
                    "Bucket '{}' is publicly reachable via {}.",
                    bucket.name,
                    vectors.join(" and ")
                ),
                why_it_matters: "Anyone on the internet can fetch objects from this bucket without authentication. If this bucket stores private uploads or invoices, data is exposed.".into(),
                remediation: "Disable public access in R2 → Bucket → Settings → Public access (or use 1-Click Fix for r2.dev), or click 'Ignore' if intentionally public.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/r2/default/buckets/{}/settings", bucket.name),
            });
        }
    }

    // Zone rules: CF-SEC-002, 003, 004, 005, 008, 009, 011, 012
    for zone in &snapshot.zones {
        let (app_id, app_name) = lookup_app(resource_map, "zone", &zone.id);
        let ssl_url = format!("https://dash.cloudflare.com/{acc_id}/{}/ssl-tls", zone.name);
        let edge_cert_url = format!(
            "https://dash.cloudflare.com/{acc_id}/{}/ssl-tls/edge-certificates",
            zone.name
        );
        let dns_url = format!(
            "https://dash.cloudflare.com/{acc_id}/{}/dns/records",
            zone.name
        );

        if zone.ssl_mode == "off" || zone.ssl_mode == "flexible" {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-002", acc_id, "zone", &zone.id),
                rule_id: "CF-SEC-002".into(),
                severity: Severity::Critical,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: app_id.clone(),
                app_name: app_name.clone(),
                resource_type: "zone".into(),
                resource_id: zone.id.clone(),
                resource_name: zone.name.clone(),
                title: format!("Zone '{}' uses '{}' SSL/TLS mode", zone.name, zone.ssl_mode),
                description: format!(
                    "Zone '{}' is configured with SSL/TLS mode '{}' instead of Full or Full (Strict).",
                    zone.name, zone.ssl_mode
                ),
                why_it_matters: "Flexible or Off SSL sends unencrypted HTTP traffic between Cloudflare and your origin, exposing session cookies and payloads to interception.".into(),
                remediation: "Switch SSL/TLS encryption mode to 'Full (Strict)' under Zone → SSL/TLS → Overview (or use 1-Click Fix).".into(),
                dashboard_url: ssl_url.clone(),
            });
        }

        if !zone.always_use_https {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-003", acc_id, "zone", &zone.id),
                rule_id: "CF-SEC-003".into(),
                severity: Severity::High,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: app_id.clone(),
                app_name: app_name.clone(),
                resource_type: "zone".into(),
                resource_id: zone.id.clone(),
                resource_name: zone.name.clone(),
                title: format!("Always Use HTTPS is disabled on '{}'", zone.name),
                description: format!("Plaintext HTTP requests to '{}' are not automatically redirected to HTTPS.", zone.name),
                why_it_matters: "Clients connecting over plain HTTP can leak cookies, auth headers, or credentials before upgrading to HTTPS.".into(),
                remediation: "Enable 'Always Use HTTPS' under Zone → SSL/TLS → Edge Certificates (or use 1-Click Fix).".into(),
                dashboard_url: edge_cert_url.clone(),
            });
        }

        if zone.min_tls_version == "1.0" || zone.min_tls_version == "1.1" {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-004", acc_id, "zone", &zone.id),
                rule_id: "CF-SEC-004".into(),
                severity: Severity::High,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: app_id.clone(),
                app_name: app_name.clone(),
                resource_type: "zone".into(),
                resource_id: zone.id.clone(),
                resource_name: zone.name.clone(),
                title: format!("Zone '{}' allows deprecated TLS {}", zone.name, zone.min_tls_version),
                description: format!(
                    "Minimum TLS version on '{}' is set to {}, which is deprecated and insecure.",
                    zone.name, zone.min_tls_version
                ),
                why_it_matters: "TLS 1.0 and 1.1 have known cryptographic vulnerabilities and fail modern security compliance checks.".into(),
                remediation: "Raise 'Minimum TLS Version' to TLS 1.2 or TLS 1.3 under Zone → SSL/TLS → Edge Certificates (or use 1-Click Fix).".into(),
                dashboard_url: edge_cert_url.clone(),
            });
        }

        if !zone.hsts_enabled {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-005", acc_id, "zone", &zone.id),
                rule_id: "CF-SEC-005".into(),
                severity: Severity::High,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: app_id.clone(),
                app_name: app_name.clone(),
                resource_type: "zone".into(),
                resource_id: zone.id.clone(),
                resource_name: zone.name.clone(),
                title: format!("HSTS is disabled on '{}'", zone.name),
                description: format!("Zone '{}' does not send Strict-Transport-Security headers.", zone.name),
                why_it_matters: "Without HSTS, browsers may attempt initial plaintext HTTP requests, leaving users vulnerable to SSL stripping attacks.".into(),
                remediation: "Enable HSTS under Zone → SSL/TLS → Edge Certificates (or use 1-Click Fix).".into(),
                dashboard_url: edge_cert_url.clone(),
            });
        }

        if zone.dnssec_status != "active" && zone.dnssec_status != "unknown" {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-008", acc_id, "zone", &zone.id),
                rule_id: "CF-SEC-008".into(),
                severity: Severity::Medium,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: app_id.clone(),
                app_name: app_name.clone(),
                resource_type: "zone".into(),
                resource_id: zone.id.clone(),
                resource_name: zone.name.clone(),
                title: format!("DNSSEC is {} on '{}'", zone.dnssec_status, zone.name),
                description: format!("Zone '{}' does not have active DNSSEC signing.", zone.name),
                why_it_matters: "DNSSEC prevents DNS spoofing and cache poisoning by cryptographically authenticating DNS responses.".into(),
                remediation: "Enable DNSSEC under Zone → DNS → Settings (or use 1-Click Fix) and publish the DS record at your registrar.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/{}/dns/settings", zone.name),
            });
        }

        for rec in &zone.dns_records {
            if (rec.record_type == "A" || rec.record_type == "AAAA") && !rec.proxied {
                findings.push(EvaluatedFinding {
                    fingerprint: make_fingerprint("CF-SEC-009", acc_id, "dns_record", &rec.id),
                    rule_id: "CF-SEC-009".into(),
                    severity: Severity::Medium,
                    category: "security".into(),
                    account_id: acc_id.clone(),
                    account_name: acc_name.clone(),
                    app_id: app_id.clone(),
                    app_name: app_name.clone(),
                    resource_type: "dns_record".into(),
                    resource_id: rec.id.clone(),
                    resource_name: format!("{} ({})", rec.name, rec.record_type),
                    title: format!("Unproxied {} record '{}' exposes origin IP", rec.record_type, rec.name),
                    description: format!(
                        "DNS record '{}' ({} → {}) is set to DNS-only (grey cloud).",
                        rec.name, rec.record_type, rec.content
                    ),
                    why_it_matters: "Exposing your origin IP allows attackers to bypass Cloudflare DDoS mitigation and WAF directly.".into(),
                    remediation: "Toggle Proxy (orange cloud) on in Zone → DNS → Records, or ignore with reason if this host serves non-HTTP traffic.".into(),
                    dashboard_url: dns_url.clone(),
                });
            }

            if rec.record_type == "CNAME" {
                if let Some(dangling) = &rec.dangling_status {
                    let reason_text = if dangling == "missing_worker" {
                        format!(
                            "CNAME '{}' points to '{}', which does not match any active Worker in this account.",
                            rec.name, rec.content
                        )
                    } else {
                        format!(
                            "CNAME '{}' points to external SaaS target '{}' which failed DNS resolution (NXDOMAIN).",
                            rec.name, rec.content
                        )
                    };
                    findings.push(EvaluatedFinding {
                        fingerprint: make_fingerprint("CF-SEC-012", acc_id, "dns_record", &rec.id),
                        rule_id: "CF-SEC-012".into(),
                        severity: Severity::Critical,
                        category: "security".into(),
                        account_id: acc_id.clone(),
                        account_name: acc_name.clone(),
                        app_id: app_id.clone(),
                        app_name: app_name.clone(),
                        resource_type: "dns_record".into(),
                        resource_id: rec.id.clone(),
                        resource_name: format!("{} → {}", rec.name, rec.content),
                        title: format!("Dangling CNAME '{}' (subdomain takeover risk)", rec.name),
                        description: reason_text,
                        why_it_matters: "An attacker can register the unclaimed external service or subdomain and serve phishing/malicious content on your trusted domain.".into(),
                        remediation: "Delete the stale CNAME record under Zone → DNS → Records, or reclaim the target service immediately.".into(),
                        dashboard_url: dns_url.clone(),
                    });
                }
            }
        }

        let has_worker_domain = snapshot.workers.iter().any(|w| {
            w.custom_domains
                .iter()
                .any(|d| d == &zone.name || d.ends_with(&format!(".{}", zone.name)))
        });
        if zone.waf_checked && has_worker_domain && (!zone.has_rate_limit_rule || !zone.has_waf_rule) {
            let mut missing = Vec::new();
            if !zone.has_rate_limit_rule {
                missing.push("Rate Limiting");
            }
            if !zone.has_waf_rule {
                missing.push("WAF ruleset");
            }
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-011", acc_id, "zone", &zone.id),
                rule_id: "CF-SEC-011".into(),
                severity: Severity::High,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: app_id.clone(),
                app_name: app_name.clone(),
                resource_type: "zone".into(),
                resource_id: zone.id.clone(),
                resource_name: zone.name.clone(),
                title: format!("Zone '{}' missing {} on API/Worker domain", zone.name, missing.join(" & ")),
                description: format!(
                    "Zone '{}' serves public Worker custom domains but has no active {}.",
                    zone.name,
                    missing.join(" or ")
                ),
                why_it_matters: "Without Rate Limiting and WAF rules, public API and auth endpoints are exposed to brute-force, credential stuffing, and request-flood billing spikes.".into(),
                remediation: "Add a Rate Limiting rule (e.g. on /auth or /api/*) and enable Managed/Custom WAF rules under Zone → Security → WAF.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/{}/security/waf", zone.name),
            });
        }
    }

    // CF-SEC-013: Pages *.pages.dev exposed alongside custom domains without Access
    for page in &snapshot.pages_projects {
        if !page.custom_domains.is_empty() {
            let protected_by_access = snapshot
                .access_apps
                .iter()
                .any(|a| a.domain.contains(&page.subdomain) && !a.allows_everyone);
            if !protected_by_access {
                let (app_id, app_name) = lookup_app(resource_map, "pages", &page.name);
                findings.push(EvaluatedFinding {
                    fingerprint: make_fingerprint("CF-SEC-013", acc_id, "pages", &page.name),
                    rule_id: "CF-SEC-013".into(),
                    severity: Severity::High,
                    category: "security".into(),
                    account_id: acc_id.clone(),
                    account_name: acc_name.clone(),
                    app_id,
                    app_name,
                    resource_type: "pages".into(),
                    resource_id: page.name.clone(),
                    resource_name: page.subdomain.clone(),
                    title: format!("Pages '{}' exposes {} without Access", page.name, page.subdomain),
                    description: format!(
                        "Pages project '{}' serves custom domain(s) [{}], while its preview/default domain '{}' has no Cloudflare Access policy.",
                        page.name,
                        page.custom_domains.join(", "),
                        page.subdomain
                    ),
                    why_it_matters: "Unprotected *.pages.dev preview URLs bypass Zone WAF rules and can expose unreleased staging builds to search engines or attackers.".into(),
                    remediation: "Enable Cloudflare Access for preview deployments under Pages → Project → Settings → General → Access policy.".into(),
                    dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/pages/view/{}/settings/general", page.name),
                });
            }
        }
    }

    // CF-SEC-014: Zero Trust Access overly broad Everyone bypass policy
    for app in &snapshot.access_apps {
        if app.allows_everyone {
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-014", acc_id, "access", &app.id),
                rule_id: "CF-SEC-014".into(),
                severity: Severity::High,
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: None,
                app_name: None,
                resource_type: "access".into(),
                resource_id: app.id.clone(),
                resource_name: format!("{} ({})", app.name, app.domain),
                title: format!("Access app '{}' has an 'Everyone' bypass policy", app.name),
                description: format!(
                    "Zero Trust Access application '{}' protecting '{}' includes a Bypass policy for Everyone.",
                    app.name, app.domain
                ),
                why_it_matters: "A Bypass-Everyone rule effectively disables Zero Trust authentication, leaving internal/admin tools open to the public internet.".into(),
                remediation: "Replace the Bypass-Everyone rule with an Allow policy scoped to your email domain or identity provider in Zero Trust → Access → Applications.".into(),
                dashboard_url: format!("https://one.dash.cloudflare.com/{acc_id}/access/apps"),
            });
        }
    }

    // CF-SEC-015: SSL/TLS certificate expired, failed, or expiring within 14 days
    for cert in &snapshot.ssl_certs {
        let unhealthy_status = matches!(
            cert.status.as_str(),
            "pending_validation" | "validation_timed_out" | "expired" | "deletion_timed_out"
        );
        let mut expiring_days: Option<i64> = None;
        if let Some(exp_str) = &cert.expires_on {
            if let Ok(exp_dt) = DateTime::parse_from_rfc3339(exp_str) {
                let days = (exp_dt.with_timezone(&Utc) - Utc::now()).num_days();
                if days <= 14 {
                    expiring_days = Some(days);
                }
            }
        }

        if unhealthy_status || expiring_days.is_some() {
            let is_critical = unhealthy_status || expiring_days.unwrap_or(14) <= 3;
            let title = if unhealthy_status {
                format!(
                    "SSL certificate on '{}' is in '{}' state",
                    cert.zone_name, cert.status
                )
            } else {
                let d = expiring_days.unwrap_or(0).max(0);
                format!(
                    "SSL certificate on '{}' expires in {} day(s)",
                    cert.zone_name, d
                )
            };
            findings.push(EvaluatedFinding {
                fingerprint: make_fingerprint("CF-SEC-015", acc_id, "ssl_cert", &cert.id),
                rule_id: "CF-SEC-015".into(),
                severity: if is_critical { Severity::Critical } else { Severity::High },
                category: "security".into(),
                account_id: acc_id.clone(),
                account_name: acc_name.clone(),
                app_id: None,
                app_name: None,
                resource_type: "zone".into(),
                resource_id: cert.zone_id.clone(),
                resource_name: cert.zone_name.clone(),
                title,
                description: format!(
                    "Certificate pack '{}' covering [{}] has status '{}' and expires on {}.",
                    cert.id,
                    cert.hosts.join(", "),
                    cert.status,
                    cert.expires_on.as_deref().unwrap_or("unknown")
                ),
                why_it_matters: "An expired or failed edge certificate causes browsers and API clients to reject HTTPS connections to your domain.".into(),
                remediation: "Inspect Edge Certificates in Cloudflare Dashboard → SSL/TLS → Edge Certificates and verify domain validation TXT/CNAME records.".into(),
                dashboard_url: format!("https://dash.cloudflare.com/{acc_id}/{}/ssl-tls/edge-certificates", cert.zone_name),
            });
        }
    }

    // CF-SEC-010: API Token expiring within policy threshold
    if let Some(expires_str) = &snapshot.token_expires_at {
        if let Ok(expires_at) = DateTime::parse_from_rfc3339(expires_str) {
            let remaining = expires_at.with_timezone(&Utc) - Utc::now();
            if remaining <= Duration::days(policy.thresholds.token_expiry_warn_days.max(1)) {
                let days_left = remaining.num_days().max(0);
                findings.push(EvaluatedFinding {
                    fingerprint: make_fingerprint("CF-SEC-010", acc_id, "token", &snapshot.token_id),
                    rule_id: "CF-SEC-010".into(),
                    severity: Severity::High,
                    category: "security".into(),
                    account_id: acc_id.clone(),
                    account_name: acc_name.clone(),
                    app_id: None,
                    app_name: None,
                    resource_type: "token".into(),
                    resource_id: snapshot.token_id.clone(),
                    resource_name: snapshot.token_label.clone(),
                    title: format!("API token '{}' expires in {} day(s)", snapshot.token_label, days_left),
                    description: format!(
                        "Connected token '{}' is scheduled to expire on {}.",
                        snapshot.token_label,
                        expires_at.format("%Y-%m-%d")
                    ),
                    why_it_matters: "Once this token expires, FlareGuard will stop receiving security and health alerts for its accounts.".into(),
                    remediation: "Create a fresh read-only token in Cloudflare Profile → API Tokens and replace it on the Accounts page.".into(),
                    dashboard_url: "https://dash.cloudflare.com/profile/api-tokens".into(),
                });
            }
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
    fn detects_all_security_rules_on_demo_personal_account() {
        let snapshots = demo_snapshots();
        let (_, map) = discover_apps(&snapshots[0]);
        let findings = evaluate_security_rules(&snapshots[0], &map, &PolicyConfig::default());
        let ids: Vec<&str> = findings.iter().map(|f| f.rule_id.as_str()).collect();

        for expected in [
            "CF-SEC-001",
            "CF-SEC-002",
            "CF-SEC-003",
            "CF-SEC-004",
            "CF-SEC-005",
            "CF-SEC-006",
            "CF-SEC-007",
            "CF-SEC-008",
            "CF-SEC-009",
            "CF-SEC-010",
            "CF-SEC-011",
            "CF-SEC-012",
        ] {
            assert!(ids.contains(&expected), "Expected {expected} to trigger, got {ids:?}");
        }
    }

    #[test]
    fn secret_name_heuristic_avoids_public_keys() {
        assert!(looks_like_secret_name("BETTER_AUTH_SECRET"));
        assert!(looks_like_secret_name("OPENAI_API_KEY"));
        assert!(!looks_like_secret_name("TURNSTILE_SITE_KEY"));
        assert!(!looks_like_secret_name("NEXT_PUBLIC_API_KEY"));
        assert!(!looks_like_secret_name("ENVIRONMENT"));
    }
}
