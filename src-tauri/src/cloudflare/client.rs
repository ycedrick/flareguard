use chrono::{Duration, Utc};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use thiserror::Error;
use tracing::warn;

use super::types::{
    AccessAppInfo, AccountInfo, AccountPlanInfo, AccountSnapshot, AccountUsage24h, AiGatewayInfo,
    AiGatewayProviderStat, AuditLogEntry, CronTriggerInfo, D1Info, D1Metrics, D1UsageDetail,
    DailyUsagePoint, DnsRecordInfo, KvNamespaceInfo, PagesProjectInfo, QueueInfo, R2Info,
    R2UsageDetail, SslCertPackInfo, TokenVerification, WorkerBinding, WorkerInfo, WorkerMetrics,
    WorkerUsageDetail, ZoneInfo, ZonePlanSummary,
};

const SAAS_TAKEOVER_SUFFIXES: [&str; 9] = [
    ".github.io",
    ".herokuapp.com",
    ".vercel-dns.com",
    ".netlify.app",
    ".fly.dev",
    ".s3.amazonaws.com",
    ".azurewebsites.net",
    ".myshopify.com",
    ".surge.sh",
];

const CF_API_BASE: &str = "https://api.cloudflare.com/client/v4";

#[derive(Debug, Error)]
pub enum CloudflareError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Cloudflare API error: {0}")]
    Api(String),
    #[error("Unauthorized or invalid API token")]
    Unauthorized,
}

#[derive(Debug, Deserialize)]
struct CfResponse<T> {
    success: bool,
    result: Option<T>,
    errors: Option<Vec<CfApiError>>,
}

#[derive(Debug, Deserialize)]
struct CfApiError {
    code: Option<i64>,
    message: String,
}

pub struct CloudflareClient {
    http: Client,
    token: String,
}

impl CloudflareClient {
    pub fn new(token: String) -> Self {
        let http = Client::builder()
            .user_agent("FlareGuard/0.1.0")
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .expect("failed to build reqwest client");
        Self { http, token }
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
    ) -> Result<T, CloudflareError> {
        let url = format!("{CF_API_BASE}{path}");
        let resp = self
            .http
            .get(&url)
            .bearer_auth(&self.token)
            .send()
            .await?;

        if resp.status() == StatusCode::UNAUTHORIZED || resp.status() == StatusCode::FORBIDDEN {
            return Err(CloudflareError::Unauthorized);
        }

        let body: CfResponse<T> = resp.json().await?;
        if !body.success {
            let msg = body
                .errors
                .unwrap_or_default()
                .into_iter()
                .map(|e| format!("[{:?}] {}", e.code, e.message))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(CloudflareError::Api(if msg.is_empty() {
                format!("Request failed for {path}")
            } else {
                msg
            }));
        }

        body.result
            .ok_or_else(|| CloudflareError::Api(format!("Empty result for {path}")))
    }

    pub async fn verify_token(&self) -> Result<TokenVerification, CloudflareError> {
        #[derive(Deserialize)]
        struct VerifyPayload {
            id: String,
            status: String,
            expires_on: Option<String>,
        }

        let payload: VerifyPayload = self.get_json("/user/tokens/verify").await?;
        Ok(TokenVerification {
            id: payload.id,
            status: payload.status,
            expires_on: payload.expires_on,
        })
    }

    pub async fn list_accounts(&self) -> Result<Vec<AccountInfo>, CloudflareError> {
        #[derive(Deserialize)]
        struct RawAccount {
            id: String,
            name: String,
        }

        let raw: Vec<RawAccount> = self.get_json("/accounts?per_page=50").await?;
        Ok(raw
            .into_iter()
            .map(|a| AccountInfo {
                id: a.id,
                name: a.name,
            })
            .collect())
    }

    pub async fn collect_account_snapshot(
        &self,
        token_id: &str,
        token_label: &str,
        token_expires_at: Option<String>,
        account: AccountInfo,
    ) -> AccountSnapshot {
        let workers = self.fetch_workers(&account.id).await;
        let d1_databases = self.fetch_d1_databases(&account.id).await;
        let r2_buckets = self.fetch_r2_buckets(&account.id).await;
        let kv_namespaces = self.fetch_kv_namespaces(&account.id).await;
        let pages_projects = self.fetch_pages_projects(&account.id).await;
        let access_apps = self.fetch_access_apps(&account.id).await;
        let queues = self.fetch_queues(&account.id).await;
        let mut zones = self.fetch_zones(&account.id).await;
        self.probe_dangling_cnames(&mut zones, &workers).await;
        let ai_gateways = self.fetch_ai_gateways(&account.id, &account.name).await;
        let ssl_certs = self.fetch_ssl_certs(&zones).await;
        let plan = self.fetch_account_plan(&account.id, &zones).await;
        let audit_logs = self.fetch_audit_logs_7d(&account.id).await;
        let usage_24h = self
            .fetch_fine_grained_usage(&account.id, &d1_databases, &r2_buckets)
            .await;

        AccountSnapshot {
            token_id: token_id.to_string(),
            token_label: token_label.to_string(),
            token_expires_at,
            account,
            plan,
            workers,
            d1_databases,
            r2_buckets,
            kv_namespaces,
            pages_projects,
            access_apps,
            queues,
            zones,
            ai_gateways,
            ssl_certs,
            audit_logs,
            usage_24h,
        }
    }

    async fn fetch_workers(&self, account_id: &str) -> Vec<WorkerInfo> {
        #[derive(Deserialize)]
        struct RawScript {
            id: String,
        }

        let scripts: Vec<RawScript> = match self
            .get_json(&format!("/accounts/{account_id}/workers/scripts"))
            .await
        {
            Ok(s) => s,
            Err(e) => {
                warn!(account_id, "Skipping workers fetch: {e}");
                return vec![];
            }
        };

        // Fetch custom domains mapped to workers across the account
        let mut domain_map: HashMap<String, Vec<String>> = HashMap::new();
        if let Ok(domains_val) = self
            .get_json::<Vec<Value>>(&format!("/accounts/{account_id}/workers/domains"))
            .await
        {
            for d in domains_val {
                if let (Some(service), Some(hostname)) = (
                    d.get("service").and_then(Value::as_str),
                    d.get("hostname").and_then(Value::as_str),
                ) {
                    domain_map
                        .entry(service.to_string())
                        .or_default()
                        .push(hostname.to_string());
                }
            }
        }

        let analytics_map = self.fetch_worker_analytics_1h(account_id).await;
        let cron_analytics = self.fetch_cron_analytics_24h(account_id).await;

        let mut workers = Vec::with_capacity(scripts.len());
        for script in scripts {
            let workers_dev_enabled = self
                .get_json::<Value>(&format!(
                    "/accounts/{account_id}/workers/scripts/{}/subdomain",
                    script.id
                ))
                .await
                .ok()
                .and_then(|v| v.get("enabled").and_then(Value::as_bool))
                .unwrap_or(false);

            let bindings = self
                .fetch_worker_bindings(account_id, &script.id)
                .await;

            let cron_triggers = self
                .fetch_worker_crons(account_id, &script.id, &cron_analytics)
                .await;

            let custom_domains = domain_map.remove(&script.id).unwrap_or_default();
            let metrics = analytics_map.get(&script.id).cloned();

            workers.push(WorkerInfo {
                name: script.id,
                workers_dev_enabled,
                custom_domains,
                bindings,
                metrics,
                cron_triggers,
            });
        }

        workers
    }

    async fn fetch_worker_bindings(&self, account_id: &str, script_name: &str) -> Vec<WorkerBinding> {
        let settings = match self
            .get_json::<Value>(&format!(
                "/accounts/{account_id}/workers/scripts/{script_name}/settings"
            ))
            .await
        {
            Ok(v) => v,
            Err(_) => return vec![],
        };

        let Some(arr) = settings.get("bindings").and_then(Value::as_array) else {
            return vec![];
        };

        arr.iter()
            .filter_map(|b| {
                let name = b.get("name")?.as_str()?.to_string();
                let binding_type = b.get("type")?.as_str()?.to_string();
                let resource_id = b
                    .get("id")
                    .or_else(|| b.get("database_id"))
                    .or_else(|| b.get("namespace_id"))
                    .and_then(Value::as_str)
                    .map(String::from);
                let bucket_name = b
                    .get("bucket_name")
                    .and_then(Value::as_str)
                    .map(String::from);
                Some(WorkerBinding {
                    name,
                    binding_type,
                    resource_id,
                    bucket_name,
                })
            })
            .collect()
    }

    async fn fetch_d1_databases(&self, account_id: &str) -> Vec<D1Info> {
        #[derive(Deserialize)]
        struct RawD1 {
            uuid: String,
            name: String,
            file_size: Option<u64>,
            num_tables: Option<u64>,
        }

        let raw: Vec<RawD1> = match self
            .get_json(&format!("/accounts/{account_id}/d1/database?per_page=50"))
            .await
        {
            Ok(v) => v,
            Err(e) => {
                warn!(account_id, "Skipping D1 fetch: {e}");
                return vec![];
            }
        };

        let d1_metrics = self.fetch_d1_analytics_1h(account_id).await;

        raw.into_iter()
            .map(|d| {
                let metrics = d1_metrics.get(&d.uuid).cloned();
                D1Info {
                    uuid: d.uuid,
                    name: d.name,
                    file_size_bytes: d.file_size.unwrap_or(0),
                    num_tables: d.num_tables.unwrap_or(0),
                    metrics,
                }
            })
            .collect()
    }

    async fn fetch_r2_buckets(&self, account_id: &str) -> Vec<R2Info> {
        #[derive(Deserialize)]
        struct RawR2Wrapper {
            buckets: Option<Vec<RawR2Bucket>>,
        }
        #[derive(Deserialize)]
        struct RawR2Bucket {
            name: String,
        }

        let wrapper: RawR2Wrapper = match self
            .get_json(&format!("/accounts/{account_id}/r2/buckets"))
            .await
        {
            Ok(w) => w,
            Err(e) => {
                warn!(account_id, "Skipping R2 fetch: {e}");
                return vec![];
            }
        };

        let mut out = Vec::new();
        for bucket in wrapper.buckets.unwrap_or_default() {
            let r2_dev_enabled = self
                .get_json::<Value>(&format!(
                    "/accounts/{account_id}/r2/buckets/{}/domains/managed",
                    bucket.name
                ))
                .await
                .ok()
                .and_then(|v| v.get("enabled").and_then(Value::as_bool))
                .unwrap_or(false);

            let public_custom_domains = self
                .get_json::<Value>(&format!(
                    "/accounts/{account_id}/r2/buckets/{}/domains/custom",
                    bucket.name
                ))
                .await
                .ok()
                .and_then(|v| {
                    v.get("domains")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter(|d| {
                                    d.get("enabled").and_then(Value::as_bool).unwrap_or(false)
                                })
                                .filter_map(|d| d.get("domain").and_then(Value::as_str))
                                .map(String::from)
                                .collect::<Vec<_>>()
                        })
                })
                .unwrap_or_default();

            out.push(R2Info {
                name: bucket.name,
                r2_dev_enabled,
                public_custom_domains,
            });
        }

        out
    }

    async fn fetch_zones(&self, account_id: &str) -> Vec<ZoneInfo> {
        #[derive(Deserialize)]
        struct RawPlan {
            name: Option<String>,
            price: Option<f64>,
        }
        #[derive(Deserialize)]
        struct RawZone {
            id: String,
            name: String,
            plan: Option<RawPlan>,
        }

        let raw: Vec<RawZone> = match self
            .get_json(&format!(
                "/zones?account.id={account_id}&per_page=50&status=active"
            ))
            .await
        {
            Ok(z) => z,
            Err(e) => {
                warn!(account_id, "Skipping zones fetch: {e}");
                return vec![];
            }
        };

        let mut zones = Vec::with_capacity(raw.len());
        for z in raw {
            let mut ssl_mode = "unknown".to_string();
            let mut always_use_https = true;
            let mut min_tls_version = "1.2".to_string();
            let mut hsts_enabled = true;

            if let Ok(settings) = self
                .get_json::<Vec<Value>>(&format!("/zones/{}/settings", z.id))
                .await
            {
                for item in settings {
                    let id = item.get("id").and_then(Value::as_str).unwrap_or("");
                    match id {
                        "ssl" => {
                            if let Some(v) = item.get("value").and_then(Value::as_str) {
                                ssl_mode = v.to_string();
                            }
                        }
                        "always_use_https" => {
                            always_use_https =
                                item.get("value").and_then(Value::as_str) == Some("on");
                        }
                        "min_tls_version" => {
                            if let Some(v) = item.get("value").and_then(Value::as_str) {
                                min_tls_version = v.to_string();
                            }
                        }
                        "security_header" => {
                            hsts_enabled = item
                                .get("value")
                                .and_then(|v| v.get("strict_transport_security"))
                                .and_then(|s| s.get("enabled"))
                                .and_then(Value::as_bool)
                                .unwrap_or(false);
                        }
                        _ => {}
                    }
                }
            }

            let dnssec_status = self
                .get_json::<Value>(&format!("/zones/{}/dnssec", z.id))
                .await
                .ok()
                .and_then(|v| v.get("status").and_then(Value::as_str).map(String::from))
                .unwrap_or_else(|| "unknown".to_string());

            let (waf_checked, has_rate_limit_rule, has_waf_rule) =
                self.fetch_zone_waf_summary(&z.id).await;

            let dns_records = self
                .get_json::<Vec<Value>>(&format!("/zones/{}/dns_records?per_page=100", z.id))
                .await
                .ok()
                .map(|arr| {
                    arr.into_iter()
                        .filter_map(|r| {
                            Some(DnsRecordInfo {
                                id: r.get("id")?.as_str()?.to_string(),
                                record_type: r.get("type")?.as_str()?.to_string(),
                                name: r.get("name")?.as_str()?.to_string(),
                                content: r.get("content")?.as_str()?.to_string(),
                                proxied: r.get("proxied").and_then(Value::as_bool).unwrap_or(false),
                                dangling_status: None,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            let plan_name = z
                .plan
                .as_ref()
                .and_then(|p| p.name.clone())
                .unwrap_or_else(|| "Free Website".to_string());
            let plan_price_usd = z
                .plan
                .as_ref()
                .and_then(|p| p.price)
                .unwrap_or(0.0);

            zones.push(ZoneInfo {
                id: z.id,
                name: z.name,
                plan_name,
                plan_price_usd,
                ssl_mode,
                always_use_https,
                min_tls_version,
                hsts_enabled,
                dnssec_status,
                waf_checked,
                has_rate_limit_rule,
                has_waf_rule,
                dns_records,
            });
        }

        zones
    }

    async fn fetch_worker_analytics_1h(&self, account_id: &str) -> HashMap<String, WorkerMetrics> {
        let now = Utc::now();
        let since = (now - Duration::hours(1)).to_rfc3339();
        let until = now.to_rfc3339();

        let query = r#"
        query WorkerStats($accountTag: string!, $since: Time!, $until: Time!) {
          viewer {
            accounts(filter: { accountTag: $accountTag }) {
              workersInvocationsAdaptive(
                limit: 100
                filter: { datetime_geq: $since, datetime_leq: $until }
              ) {
                dimensions { scriptName }
                sum { requests errors }
                quantiles { cpuTimeP99 }
              }
            }
          }
        }
        "#;

        let body = json!({
            "query": query,
            "variables": {
                "accountTag": account_id,
                "since": since,
                "until": until,
            }
        });

        let mut map = HashMap::new();
        let Ok(resp) = self
            .http
            .post(format!("{CF_API_BASE}/graphql"))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
        else {
            return map;
        };

        let Ok(val) = resp.json::<Value>().await else {
            return map;
        };

        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/workersInvocationsAdaptive")
            .and_then(Value::as_array)
        {
            for g in groups {
                if let Some(name) = g.pointer("/dimensions/scriptName").and_then(Value::as_str) {
                    let requests = g.pointer("/sum/requests").and_then(Value::as_u64).unwrap_or(0);
                    let errors = g.pointer("/sum/errors").and_then(Value::as_u64).unwrap_or(0);
                    let cpu_p99 = g
                        .pointer("/quantiles/cpuTimeP99")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)
                        / 1000.0;
                    map.insert(
                        name.to_string(),
                        WorkerMetrics {
                            requests_1h: requests,
                            errors_1h: errors,
                            cpu_time_p99_ms: cpu_p99,
                        },
                    );
                }
            }
        }

        map
    }

    async fn fetch_d1_analytics_1h(&self, account_id: &str) -> HashMap<String, D1Metrics> {
        let now = Utc::now();
        let since = (now - Duration::hours(1)).to_rfc3339();
        let until = now.to_rfc3339();

        let query = r#"
        query D1Stats($accountTag: string!, $since: Time!, $until: Time!) {
          viewer {
            accounts(filter: { accountTag: $accountTag }) {
              d1AnalyticsAdaptiveGroups(
                limit: 100
                filter: { datetimeMinute_geq: $since, datetimeMinute_leq: $until }
              ) {
                dimensions { databaseId }
                sum { rowsRead rowsWritten }
              }
            }
          }
        }
        "#;

        let body = json!({
            "query": query,
            "variables": {
                "accountTag": account_id,
                "since": since,
                "until": until,
            }
        });

        let mut map = HashMap::new();
        let Ok(resp) = self
            .http
            .post(format!("{CF_API_BASE}/graphql"))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
        else {
            return map;
        };

        let Ok(val) = resp.json::<Value>().await else {
            return map;
        };

        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/d1AnalyticsAdaptiveGroups")
            .and_then(Value::as_array)
        {
            for g in groups {
                if let Some(db_id) = g.pointer("/dimensions/databaseId").and_then(Value::as_str) {
                    let rows_read_1h = g
                        .pointer("/sum/rowsRead")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let rows_written_1h = g
                        .pointer("/sum/rowsWritten")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    map.insert(
                        db_id.to_string(),
                        D1Metrics {
                            rows_read_1h,
                            rows_written_1h,
                        },
                    );
                }
            }
        }

        map
    }

    async fn fetch_zone_waf_summary(&self, zone_id: &str) -> (bool, bool, bool) {
        let Ok(rulesets) = self
            .get_json::<Vec<Value>>(&format!("/zones/{zone_id}/rulesets"))
            .await
        else {
            return (false, false, false);
        };

        let mut has_rate_limit = false;
        let mut has_waf = false;
        for rs in rulesets {
            let phase = rs.get("phase").and_then(Value::as_str).unwrap_or("");
            match phase {
                "http_ratelimit" => has_rate_limit = true,
                "http_request_firewall_managed" | "http_request_firewall_custom" => {
                    has_waf = true
                }
                _ => {}
            }
        }

        (true, has_rate_limit, has_waf)
    }

    async fn fetch_worker_crons(
        &self,
        account_id: &str,
        script_name: &str,
        cron_analytics: &HashMap<(String, String), (u64, u64)>,
    ) -> Vec<CronTriggerInfo> {
        let Ok(val) = self
            .get_json::<Value>(&format!(
                "/accounts/{account_id}/workers/scripts/{script_name}/schedules"
            ))
            .await
        else {
            return vec![];
        };

        let Some(arr) = val.get("schedules").and_then(Value::as_array) else {
            return vec![];
        };

        arr.iter()
            .filter_map(|item| {
                let cron = item.get("cron")?.as_str()?.to_string();
                let (executions_24h, failures_24h) = cron_analytics
                    .get(&(script_name.to_string(), cron.clone()))
                    .copied()
                    .unwrap_or((0, 0));
                Some(CronTriggerInfo {
                    cron,
                    executions_24h,
                    failures_24h,
                })
            })
            .collect()
    }

    async fn fetch_cron_analytics_24h(
        &self,
        account_id: &str,
    ) -> HashMap<(String, String), (u64, u64)> {
        let now = Utc::now();
        let since = (now - Duration::hours(24)).to_rfc3339();
        let until = now.to_rfc3339();

        let query = r#"
        query CronStats($accountTag: string!, $since: Time!, $until: Time!) {
          viewer {
            accounts(filter: { accountTag: $accountTag }) {
              workersCronTriggersAdaptive(
                limit: 200
                filter: { datetime_geq: $since, datetime_leq: $until }
              ) {
                dimensions { scriptName cron status }
                count
              }
            }
          }
        }
        "#;

        let body = json!({
            "query": query,
            "variables": {
                "accountTag": account_id,
                "since": since,
                "until": until,
            }
        });

        let mut map: HashMap<(String, String), (u64, u64)> = HashMap::new();
        let Ok(resp) = self
            .http
            .post(format!("{CF_API_BASE}/graphql"))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
        else {
            return map;
        };

        let Ok(val) = resp.json::<Value>().await else {
            return map;
        };

        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/workersCronTriggersAdaptive")
            .and_then(Value::as_array)
        {
            for g in groups {
                let script = g
                    .pointer("/dimensions/scriptName")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let cron = g
                    .pointer("/dimensions/cron")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let status = g
                    .pointer("/dimensions/status")
                    .and_then(Value::as_str)
                    .unwrap_or("ok");
                let count = g.get("count").and_then(Value::as_u64).unwrap_or(0);
                if !script.is_empty() && !cron.is_empty() {
                    let entry = map
                        .entry((script.to_string(), cron.to_string()))
                        .or_insert((0, 0));
                    entry.0 += count;
                    if status != "ok" {
                        entry.1 += count;
                    }
                }
            }
        }

        map
    }

    async fn fetch_queues(&self, account_id: &str) -> Vec<QueueInfo> {
        let Ok(raw) = self
            .get_json::<Vec<Value>>(&format!("/accounts/{account_id}/queues"))
            .await
        else {
            return vec![];
        };

        let backlog_map = self.fetch_queue_backlog_1h(account_id).await;

        raw.into_iter()
            .filter_map(|q| {
                let id = q.get("queue_id")?.as_str()?.to_string();
                let name = q.get("queue_name")?.as_str()?.to_string();
                let consumers = q.get("consumers").and_then(Value::as_array);
                let consumers_total = consumers.map(|c| c.len() as u64).unwrap_or(0);
                let has_dlq = consumers
                    .map(|arr| {
                        arr.iter().any(|c| {
                            c.get("dead_letter_queue")
                                .and_then(Value::as_str)
                                .map(|s| !s.is_empty())
                                .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false);
                let backlog_messages = backlog_map.get(&id).copied().unwrap_or(0);
                Some(QueueInfo {
                    id,
                    name,
                    consumers_total,
                    backlog_messages,
                    has_dlq,
                })
            })
            .collect()
    }

    async fn fetch_queue_backlog_1h(&self, account_id: &str) -> HashMap<String, u64> {
        let now = Utc::now();
        let since = (now - Duration::hours(1)).to_rfc3339();
        let until = now.to_rfc3339();

        let query = r#"
        query QueueBacklog($accountTag: string!, $since: Time!, $until: Time!) {
          viewer {
            accounts(filter: { accountTag: $accountTag }) {
              queuesBacklogAdaptiveGroups(
                limit: 100
                filter: { datetime_geq: $since, datetime_leq: $until }
              ) {
                dimensions { queueId }
                max { messages }
              }
            }
          }
        }
        "#;

        let body = json!({
            "query": query,
            "variables": {
                "accountTag": account_id,
                "since": since,
                "until": until,
            }
        });

        let mut map = HashMap::new();
        let Ok(resp) = self
            .http
            .post(format!("{CF_API_BASE}/graphql"))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
        else {
            return map;
        };

        let Ok(val) = resp.json::<Value>().await else {
            return map;
        };

        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/queuesBacklogAdaptiveGroups")
            .and_then(Value::as_array)
        {
            for g in groups {
                if let Some(qid) = g.pointer("/dimensions/queueId").and_then(Value::as_str) {
                    let msgs = g.pointer("/max/messages").and_then(Value::as_u64).unwrap_or(0);
                    map.insert(qid.to_string(), msgs);
                }
            }
        }

        map
    }

    async fn probe_dangling_cnames(&self, zones: &mut [ZoneInfo], workers: &[WorkerInfo]) {
        let worker_names: std::collections::HashSet<&str> =
            workers.iter().map(|w| w.name.as_str()).collect();

        for zone in zones.iter_mut() {
            for rec in zone.dns_records.iter_mut() {
                if rec.record_type != "CNAME" {
                    continue;
                }
                let target = rec.content.trim_end_matches('.').to_lowercase();

                // 1. Deterministic check for CNAMEs pointing to a deleted Worker in this account
                if target.ends_with(".workers.dev") && !worker_names.is_empty() {
                    if let Some(first_label) = target.split('.').next() {
                        if !worker_names.contains(first_label) {
                            rec.dangling_status = Some("missing_worker".to_string());
                            continue;
                        }
                    }
                }

                // 2. Fast 2s DNS resolution probe for known SaaS takeover suffixes
                if SAAS_TAKEOVER_SUFFIXES
                    .iter()
                    .any(|suffix| target.ends_with(suffix))
                {
                    let lookup = tokio::time::timeout(
                        std::time::Duration::from_secs(2),
                        tokio::net::lookup_host((target.as_str(), 443)),
                    )
                    .await;

                    if let Ok(Err(_)) = lookup {
                        rec.dangling_status = Some("nxdomain".to_string());
                    }
                }
            }
        }
    }

    async fn fetch_account_plan(
        &self,
        account_id: &str,
        zones: &[ZoneInfo],
    ) -> AccountPlanInfo {
        let zone_plans: Vec<ZonePlanSummary> = zones
            .iter()
            .map(|z| ZonePlanSummary {
                zone_name: z.name.clone(),
                plan_name: z.plan_name.clone(),
                monthly_price_usd: z.plan_price_usd,
            })
            .collect();

        if let Ok(subs) = self
            .get_json::<Vec<Value>>(&format!("/accounts/{account_id}/subscriptions"))
            .await
        {
            for s in subs {
                let state = s.get("state").and_then(Value::as_str).unwrap_or("");
                if state != "Paid" && state != "Provisioned" && state != "Active" {
                    continue;
                }
                let rate_id = s
                    .pointer("/rate_plan/id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_lowercase();
                let public_name = s
                    .pointer("/rate_plan/public_name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_lowercase();
                if rate_id.contains("workers_paid")
                    || public_name.contains("workers paid")
                    || public_name.contains("workers unbound")
                {
                    return AccountPlanInfo {
                        workers_plan: "paid".to_string(),
                        plan_source: "detected".to_string(),
                        zone_plans,
                    };
                }
                if public_name.contains("enterprise") {
                    return AccountPlanInfo {
                        workers_plan: "enterprise".to_string(),
                        plan_source: "detected".to_string(),
                        zone_plans,
                    };
                }
            }
            return AccountPlanInfo {
                workers_plan: "free".to_string(),
                plan_source: "detected".to_string(),
                zone_plans,
            };
        }

        AccountPlanInfo {
            workers_plan: "free".to_string(),
            plan_source: "inferred".to_string(),
            zone_plans,
        }
    }

    async fn fetch_audit_logs_7d(&self, account_id: &str) -> Vec<AuditLogEntry> {
        let since = (Utc::now() - Duration::days(7)).to_rfc3339();
        let Ok(raw) = self
            .get_json::<Vec<Value>>(&format!(
                "/accounts/{account_id}/audit_logs?since={since}&per_page=100"
            ))
            .await
        else {
            return vec![];
        };

        const SENSITIVE_KEYWORDS: [&str; 9] = [
            "dns",
            "secret",
            "token",
            "ssl",
            "waf",
            "firewall",
            "r2",
            "delete",
            "permission",
        ];

        raw.into_iter()
            .filter_map(|item| {
                let id = item.get("id")?.as_str()?.to_string();
                let action_type = item
                    .pointer("/action/type")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string();
                let action_result = item
                    .pointer("/action/result")
                    .and_then(Value::as_bool)
                    .map(|ok| if ok { "success" } else { "failure" })
                    .unwrap_or("success")
                    .to_string();
                let actor_email = item
                    .pointer("/actor/email")
                    .and_then(Value::as_str)
                    .unwrap_or("system")
                    .to_string();
                let actor_ip = item
                    .pointer("/actor/ip")
                    .and_then(Value::as_str)
                    .map(String::from);
                let interface = item
                    .get("interface")
                    .and_then(Value::as_str)
                    .map(String::from);
                let resource_type = item
                    .pointer("/resource/type")
                    .and_then(Value::as_str)
                    .unwrap_or("account")
                    .to_string();
                let resource_name = item
                    .pointer("/resource/id")
                    .and_then(Value::as_str)
                    .map(String::from);
                let old_value = item
                    .get("oldValue")
                    .filter(|v| !v.is_null() && v.as_str() != Some(""))
                    .map(|v| {
                        v.as_str()
                            .map(String::from)
                            .unwrap_or_else(|| serde_json::to_string_pretty(v).unwrap_or_default())
                    });
                let new_value = item
                    .get("newValue")
                    .filter(|v| !v.is_null() && v.as_str() != Some(""))
                    .map(|v| {
                        v.as_str()
                            .map(String::from)
                            .unwrap_or_else(|| serde_json::to_string_pretty(v).unwrap_or_default())
                    });
                let occurred_at = item
                    .get("when")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let combined = format!("{action_type} {resource_type}").to_lowercase();
                let is_sensitive = SENSITIVE_KEYWORDS.iter().any(|kw| combined.contains(kw));
                let summary = match &resource_name {
                    Some(rn) if !rn.is_empty() => format!("{action_type} on {resource_type} ({rn})"),
                    _ => format!("{action_type} on {resource_type}"),
                };
                Some(AuditLogEntry {
                    id,
                    action_type,
                    actor_email,
                    actor_ip,
                    interface,
                    action_result,
                    resource_type,
                    resource_name,
                    summary,
                    old_value,
                    new_value,
                    is_sensitive,
                    occurred_at,
                })
            })
            .collect()
    }

    async fn fetch_fine_grained_usage(
        &self,
        account_id: &str,
        d1_databases: &[D1Info],
        r2_buckets: &[R2Info],
    ) -> AccountUsage24h {
        let now = Utc::now();
        let since_24h = (now - Duration::hours(24)).to_rfc3339();
        let since_7d = (now - Duration::days(7)).to_rfc3339();
        let until = now.to_rfc3339();

        let d1_storage_bytes: u64 = d1_databases.iter().map(|d| d.file_size_bytes).sum();
        let d1_name_map: HashMap<&str, (&str, u64)> = d1_databases
            .iter()
            .map(|d| (d.uuid.as_str(), (d.name.as_str(), d.file_size_bytes)))
            .collect();

        let query = r#"
        query FineGrainedUsage(
          $accountTag: string!,
          $since24h: Time!,
          $since7d: Time!,
          $until: Time!
        ) {
          viewer {
            accounts(filter: { accountTag: $accountTag }) {
              workers24h: workersInvocationsAdaptive(
                limit: 100
                filter: { datetime_geq: $since24h, datetime_leq: $until }
              ) {
                dimensions { scriptName }
                sum { requests errors }
                quantiles { cpuTimeP50 cpuTimeP99 }
              }
              workers7d: workersInvocationsAdaptive(
                limit: 200
                filter: { datetime_geq: $since7d, datetime_leq: $until }
              ) {
                dimensions { scriptName date }
                sum { requests errors }
              }
              d1_24h: d1AnalyticsAdaptiveGroups(
                limit: 100
                filter: { datetimeMinute_geq: $since24h, datetimeMinute_leq: $until }
              ) {
                dimensions { databaseId }
                sum { rowsRead rowsWritten readQueries writeQueries }
              }
              d1_7d: d1AnalyticsAdaptiveGroups(
                limit: 200
                filter: { datetimeMinute_geq: $since7d, datetimeMinute_leq: $until }
              ) {
                dimensions { databaseId date }
                sum { rowsRead }
              }
              r2Ops24h: r2OperationsAdaptiveGroups(
                limit: 100
                filter: { datetime_geq: $since24h, datetime_leq: $until }
              ) {
                dimensions { bucketName actionType }
                sum { requests }
              }
              r2Storage: r2StorageAdaptiveGroups(
                limit: 100
                filter: { datetime_geq: $since24h, datetime_leq: $until }
              ) {
                dimensions { bucketName }
                max { payloadSize objectCount }
              }
            }
          }
        }
        "#;

        let body = json!({
            "query": query,
            "variables": {
                "accountTag": account_id,
                "since24h": since_24h,
                "since7d": since_7d,
                "until": until,
            }
        });

        let mut usage = AccountUsage24h {
            d1_storage_bytes,
            ..Default::default()
        };

        let Ok(resp) = self
            .http
            .post(format!("{CF_API_BASE}/graphql"))
            .bearer_auth(&self.token)
            .json(&body)
            .send()
            .await
        else {
            return usage;
        };

        let Ok(val) = resp.json::<Value>().await else {
            return usage;
        };

        // Track 7-day daily totals & per-script 7d requests
        let mut daily_map: HashMap<String, (u64, u64, u64)> = HashMap::new();
        let mut worker_7d_map: HashMap<String, u64> = HashMap::new();
        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/workers7d")
            .and_then(Value::as_array)
        {
            for g in groups {
                let script = g.pointer("/dimensions/scriptName").and_then(Value::as_str).unwrap_or("");
                let date = g.pointer("/dimensions/date").and_then(Value::as_str).unwrap_or("");
                let reqs = g.pointer("/sum/requests").and_then(Value::as_u64).unwrap_or(0);
                let errs = g.pointer("/sum/errors").and_then(Value::as_u64).unwrap_or(0);
                if !script.is_empty() {
                    *worker_7d_map.entry(script.to_string()).or_insert(0) += reqs;
                }
                if !date.is_empty() {
                    let e = daily_map.entry(date.to_string()).or_insert((0, 0, 0));
                    e.0 += reqs;
                    e.1 += errs;
                }
            }
        }

        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/workers24h")
            .and_then(Value::as_array)
        {
            for g in groups {
                let Some(script) = g.pointer("/dimensions/scriptName").and_then(Value::as_str) else {
                    continue;
                };
                let reqs = g.pointer("/sum/requests").and_then(Value::as_u64).unwrap_or(0);
                let errs = g.pointer("/sum/errors").and_then(Value::as_u64).unwrap_or(0);
                let p50_ms = g.pointer("/quantiles/cpuTimeP50").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
                let p99_ms = g.pointer("/quantiles/cpuTimeP99").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
                let est_cpu_ms = reqs as f64 * p50_ms.max(0.5);

                usage.worker_requests_24h += reqs;
                usage.worker_cpu_ms_24h += est_cpu_ms;
                usage.worker_breakdown.push(WorkerUsageDetail {
                    script_name: script.to_string(),
                    requests_24h: reqs,
                    requests_7d: worker_7d_map.get(script).copied().unwrap_or(reqs),
                    errors_24h: errs,
                    cpu_time_ms_24h: est_cpu_ms,
                    cpu_p99_ms: p99_ms,
                });
            }
            usage
                .worker_breakdown
                .sort_by(|a, b| b.requests_24h.cmp(&a.requests_24h));
        }

        // D1 7d & 24h
        let mut d1_7d_map: HashMap<String, u64> = HashMap::new();
        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/d1_7d")
            .and_then(Value::as_array)
        {
            for g in groups {
                let db_id = g.pointer("/dimensions/databaseId").and_then(Value::as_str).unwrap_or("");
                let date = g.pointer("/dimensions/date").and_then(Value::as_str).unwrap_or("");
                let rr = g.pointer("/sum/rowsRead").and_then(Value::as_u64).unwrap_or(0);
                if !db_id.is_empty() {
                    *d1_7d_map.entry(db_id.to_string()).or_insert(0) += rr;
                }
                if !date.is_empty() {
                    let e = daily_map.entry(date.to_string()).or_insert((0, 0, 0));
                    e.2 += rr;
                }
            }
        }

        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/d1_24h")
            .and_then(Value::as_array)
        {
            for g in groups {
                let Some(db_id) = g.pointer("/dimensions/databaseId").and_then(Value::as_str) else {
                    continue;
                };
                let rr = g.pointer("/sum/rowsRead").and_then(Value::as_u64).unwrap_or(0);
                let rw = g.pointer("/sum/rowsWritten").and_then(Value::as_u64).unwrap_or(0);
                let rq = g.pointer("/sum/readQueries").and_then(Value::as_u64).unwrap_or(0);
                let wq = g.pointer("/sum/writeQueries").and_then(Value::as_u64).unwrap_or(0);
                let queries = rq + wq;
                let avg = if queries > 0 {
                    rr as f64 / queries as f64
                } else {
                    0.0
                };
                let (db_name, storage) = d1_name_map
                    .get(db_id)
                    .copied()
                    .unwrap_or((db_id, 0));

                usage.d1_rows_read_24h += rr;
                usage.d1_rows_written_24h += rw;
                usage.d1_breakdown.push(D1UsageDetail {
                    database_id: db_id.to_string(),
                    database_name: db_name.to_string(),
                    rows_read_24h: rr,
                    rows_read_7d: d1_7d_map.get(db_id).copied().unwrap_or(rr),
                    rows_written_24h: rw,
                    queries_24h: queries,
                    avg_rows_per_query: (avg * 10.0).round() / 10.0,
                    storage_bytes: storage,
                });
            }
            usage
                .d1_breakdown
                .sort_by(|a, b| b.rows_read_24h.cmp(&a.rows_read_24h));
        }

        // R2 Storage & Class A/B ops
        let mut r2_map: HashMap<String, R2UsageDetail> = r2_buckets
            .iter()
            .map(|b| {
                (
                    b.name.clone(),
                    R2UsageDetail {
                        bucket_name: b.name.clone(),
                        storage_bytes: 0,
                        object_count: 0,
                        class_a_ops_24h: 0,
                        class_b_ops_24h: 0,
                    },
                )
            })
            .collect();

        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/r2Storage")
            .and_then(Value::as_array)
        {
            for g in groups {
                if let Some(name) = g.pointer("/dimensions/bucketName").and_then(Value::as_str) {
                    let bytes = g.pointer("/max/payloadSize").and_then(Value::as_u64).unwrap_or(0);
                    let objs = g.pointer("/max/objectCount").and_then(Value::as_u64).unwrap_or(0);
                    let entry = r2_map.entry(name.to_string()).or_insert_with(|| R2UsageDetail {
                        bucket_name: name.to_string(),
                        storage_bytes: 0,
                        object_count: 0,
                        class_a_ops_24h: 0,
                        class_b_ops_24h: 0,
                    });
                    entry.storage_bytes = entry.storage_bytes.max(bytes);
                    entry.object_count = entry.object_count.max(objs);
                }
            }
        }

        if let Some(groups) = val
            .pointer("/data/viewer/accounts/0/r2Ops24h")
            .and_then(Value::as_array)
        {
            for g in groups {
                if let Some(name) = g.pointer("/dimensions/bucketName").and_then(Value::as_str) {
                    let action = g.pointer("/dimensions/actionType").and_then(Value::as_str).unwrap_or("");
                    let reqs = g.pointer("/sum/requests").and_then(Value::as_u64).unwrap_or(0);
                    let entry = r2_map.entry(name.to_string()).or_insert_with(|| R2UsageDetail {
                        bucket_name: name.to_string(),
                        storage_bytes: 0,
                        object_count: 0,
                        class_a_ops_24h: 0,
                        class_b_ops_24h: 0,
                    });
                    if matches!(action, "GetObject" | "HeadObject" | "HeadBucket") {
                        entry.class_b_ops_24h += reqs;
                        usage.r2_class_b_24h += reqs;
                    } else {
                        entry.class_a_ops_24h += reqs;
                        usage.r2_class_a_24h += reqs;
                    }
                }
            }
        }

        usage.r2_storage_bytes = r2_map.values().map(|b| b.storage_bytes).sum();
        usage.r2_breakdown = r2_map.into_values().collect();
        usage
            .r2_breakdown
            .sort_by(|a, b| b.storage_bytes.cmp(&a.storage_bytes));

        let mut dates: Vec<String> = daily_map.keys().cloned().collect();
        dates.sort();
        usage.daily_trend = dates
            .into_iter()
            .map(|date| {
                let (reqs, errs, d1_rr) = daily_map[&date];
                DailyUsagePoint {
                    date,
                    worker_requests: reqs,
                    worker_errors: errs,
                    d1_rows_read: d1_rr,
                }
            })
            .collect();

        usage
    }

    pub async fn execute_mutation(
        &self,
        method: &str,
        path: &str,
        payload: &Value,
    ) -> Result<(), CloudflareError> {
        let url = format!("{CF_API_BASE}{path}");
        let req = match method {
            "POST" => self.http.post(&url),
            "PUT" => self.http.put(&url),
            _ => self.http.patch(&url),
        };

        let resp = req.bearer_auth(&self.token).json(payload).send().await?;
        if resp.status() == StatusCode::UNAUTHORIZED || resp.status() == StatusCode::FORBIDDEN {
            return Err(CloudflareError::Unauthorized);
        }

        let body: CfResponse<Value> = resp.json().await?;
        if !body.success {
            let msg = body
                .errors
                .unwrap_or_default()
                .into_iter()
                .map(|e| format!("[{:?}] {}", e.code, e.message))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(CloudflareError::Api(if msg.is_empty() {
                format!("Mutation failed for {path}")
            } else {
                msg
            }));
        }

        Ok(())
    }

    async fn fetch_kv_namespaces(&self, account_id: &str) -> Vec<KvNamespaceInfo> {
        #[derive(Deserialize)]
        struct RawKv {
            id: String,
            title: String,
        }
        let Ok(raw) = self
            .get_json::<Vec<RawKv>>(&format!(
                "/accounts/{account_id}/storage/kv/namespaces?per_page=100"
            ))
            .await
        else {
            return vec![];
        };
        raw.into_iter()
            .map(|k| KvNamespaceInfo {
                id: k.id,
                title: k.title,
            })
            .collect()
    }

    async fn fetch_pages_projects(&self, account_id: &str) -> Vec<PagesProjectInfo> {
        let Ok(raw) = self
            .get_json::<Vec<Value>>(&format!("/accounts/{account_id}/pages/projects"))
            .await
        else {
            return vec![];
        };

        raw.into_iter()
            .filter_map(|p| {
                let name = p.get("name")?.as_str()?.to_string();
                let subdomain = p
                    .get("subdomain")
                    .and_then(Value::as_str)
                    .map(String::from)
                    .unwrap_or_else(|| format!("{name}.pages.dev"));
                let custom_domains = p
                    .get("domains")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .filter(|d| !d.ends_with(".pages.dev"))
                            .map(String::from)
                            .collect()
                    })
                    .unwrap_or_default();
                let production_branch = p
                    .get("production_branch")
                    .and_then(Value::as_str)
                    .unwrap_or("main")
                    .to_string();
                let latest_deployment_status = p
                    .pointer("/latest_deployment/latest_stage/status")
                    .and_then(Value::as_str)
                    .unwrap_or("success")
                    .to_string();
                Some(PagesProjectInfo {
                    name,
                    subdomain,
                    custom_domains,
                    latest_deployment_status,
                    production_branch,
                })
            })
            .collect()
    }

    async fn fetch_access_apps(&self, account_id: &str) -> Vec<AccessAppInfo> {
        let Ok(raw) = self
            .get_json::<Vec<Value>>(&format!("/accounts/{account_id}/access/apps"))
            .await
        else {
            return vec![];
        };

        raw.into_iter()
            .filter_map(|a| {
                let id = a.get("id")?.as_str()?.to_string();
                let name = a.get("name")?.as_str()?.to_string();
                let domain = a.get("domain")?.as_str()?.to_string();
                let policies = a.get("policies").and_then(Value::as_array);
                let policies_count = policies.map(|p| p.len()).unwrap_or(0);
                let allows_everyone = policies
                    .map(|arr| {
                        arr.iter().any(|pol| {
                            let decision = pol
                                .get("decision")
                                .and_then(Value::as_str)
                                .unwrap_or("");
                            let has_everyone = pol
                                .get("include")
                                .and_then(Value::as_array)
                                .map(|inc| inc.iter().any(|r| r.get("everyone").is_some()))
                                .unwrap_or(false);
                            decision == "bypass" && has_everyone
                        })
                    })
                    .unwrap_or(false);
                Some(AccessAppInfo {
                    id,
                    name,
                    domain,
                    policies_count,
                    allows_everyone,
                })
            })
            .collect()
    }

    async fn fetch_ai_gateways(&self, account_id: &str, account_name: &str) -> Vec<AiGatewayInfo> {
        let Ok(raw) = self
            .get_json::<Vec<Value>>(&format!("/accounts/{account_id}/ai-gateway/gateways?per_page=50"))
            .await
        else {
            return vec![];
        };

        let mut gateways = Vec::new();
        for g in raw {
            let Some(id) = g.get("id").and_then(Value::as_str).map(ToString::to_string) else {
                continue;
            };
            let name = g
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_string();
            let authentication = g
                .get("authentication")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let cache_invalidate_on_update = g
                .get("cache_invalidate_on_update")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let cache_ttl = g.get("cache_ttl").and_then(Value::as_u64).unwrap_or(0);
            let collect_logs = g
                .get("collect_logs")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let rate_limiting_interval = g.get("rate_limiting_interval").and_then(Value::as_u64);
            let rate_limiting_limit = g.get("rate_limiting_limit").and_then(Value::as_u64);
            let rate_limiting_technique = g
                .get("rate_limiting_technique")
                .and_then(Value::as_str)
                .map(ToString::to_string);

            // Summarize recent logs (up to 50) for per-gateway metrics
            let mut requests_24h: u64 = 0;
            let mut cached_requests_24h: u64 = 0;
            let mut errors_24h: u64 = 0;
            let mut tokens_24h: u64 = 0;
            let mut estimated_cost_usd: f64 = 0.0;
            let mut estimated_savings_usd: f64 = 0.0;
            let mut latency_sum: u64 = 0;
            let mut provider_map: HashMap<String, (u64, f64)> = HashMap::new();

            if let Ok(logs) = self
                .get_json::<Vec<Value>>(&format!(
                    "/accounts/{account_id}/ai-gateway/gateways/{id}/logs?page=1&per_page=50&order_by=created_at&order_by_direction=desc"
                ))
                .await
            {
                for l in logs {
                    requests_24h += 1;
                    let cached = l.get("cached").and_then(Value::as_bool).unwrap_or(false);
                    let status = l.get("status_code").and_then(Value::as_u64).unwrap_or(200);
                    let duration = l.get("duration").and_then(Value::as_u64).unwrap_or(0);
                    let tokens_in = l.get("tokens_in").and_then(Value::as_u64).unwrap_or(0);
                    let tokens_out = l.get("tokens_out").and_then(Value::as_u64).unwrap_or(0);
                    let cost = l.get("cost").and_then(Value::as_f64).unwrap_or(0.0);
                    let provider = l
                        .get("provider")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown")
                        .to_string();

                    if cached {
                        cached_requests_24h += 1;
                        estimated_savings_usd += cost;
                    } else {
                        estimated_cost_usd += cost;
                    }
                    if status >= 400 {
                        errors_24h += 1;
                    }
                    tokens_24h += tokens_in + tokens_out;
                    latency_sum += duration;
                    let entry = provider_map.entry(provider).or_insert((0, 0.0));
                    entry.0 += 1;
                    entry.1 += cost;
                }
            }

            let avg_latency_ms = if requests_24h > 0 {
                (latency_sum as f64) / (requests_24h as f64)
            } else {
                0.0
            };

            let mut top_providers: Vec<AiGatewayProviderStat> = provider_map
                .into_iter()
                .map(|(provider, (requests, cost_usd))| AiGatewayProviderStat {
                    provider,
                    requests,
                    cost_usd: (cost_usd * 10000.0).round() / 10000.0,
                })
                .collect();
            top_providers.sort_by(|a, b| b.requests.cmp(&a.requests));

            gateways.push(AiGatewayInfo {
                id,
                account_id: account_id.to_string(),
                account_name: account_name.to_string(),
                name,
                authentication,
                cache_invalidate_on_update,
                cache_ttl,
                collect_logs,
                rate_limiting_interval,
                rate_limiting_limit,
                rate_limiting_technique,
                requests_24h,
                cached_requests_24h,
                errors_24h,
                tokens_24h,
                estimated_cost_usd: (estimated_cost_usd * 10000.0).round() / 10000.0,
                estimated_savings_usd: (estimated_savings_usd * 10000.0).round() / 10000.0,
                avg_latency_ms: (avg_latency_ms * 10.0).round() / 10.0,
                top_providers,
            });
        }

        gateways
    }

    async fn fetch_ssl_certs(&self, zones: &[ZoneInfo]) -> Vec<SslCertPackInfo> {
        let mut out = Vec::new();
        for z in zones {
            let Ok(packs) = self
                .get_json::<Vec<Value>>(&format!(
                    "/zones/{}/ssl/certificate_packs?status=all&per_page=20",
                    z.id
                ))
                .await
            else {
                continue;
            };
            for p in packs {
                let Some(id) = p.get("id").and_then(Value::as_str).map(ToString::to_string) else {
                    continue;
                };
                let status = p
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("active")
                    .to_string();
                let hosts = p
                    .get("hosts")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(ToString::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let expires_on = p
                    .pointer("/certificates/0/expires_on")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
                out.push(SslCertPackInfo {
                    id,
                    zone_id: z.id.clone(),
                    zone_name: z.name.clone(),
                    status,
                    hosts,
                    expires_on,
                });
            }
        }
        out
    }
}
