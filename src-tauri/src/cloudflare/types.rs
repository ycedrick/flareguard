use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenVerification {
    pub id: String,
    pub status: String,
    pub expires_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZonePlanSummary {
    pub zone_name: String,
    pub plan_name: String,
    pub monthly_price_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountPlanInfo {
    pub workers_plan: String, // "free" | "paid" | "enterprise"
    pub plan_source: String,  // "detected" | "override" | "inferred"
    pub zone_plans: Vec<ZonePlanSummary>,
}

impl Default for AccountPlanInfo {
    fn default() -> Self {
        Self {
            workers_plan: "free".to_string(),
            plan_source: "inferred".to_string(),
            zone_plans: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerBinding {
    pub name: String,
    pub binding_type: String,
    pub resource_id: Option<String>,
    pub bucket_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerMetrics {
    pub requests_1h: u64,
    pub errors_1h: u64,
    pub cpu_time_p99_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CronTriggerInfo {
    pub cron: String,
    pub executions_24h: u64,
    pub failures_24h: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerInfo {
    pub name: String,
    pub workers_dev_enabled: bool,
    pub custom_domains: Vec<String>,
    pub bindings: Vec<WorkerBinding>,
    pub metrics: Option<WorkerMetrics>,
    pub cron_triggers: Vec<CronTriggerInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct D1Metrics {
    pub rows_read_1h: u64,
    pub rows_written_1h: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct D1Info {
    pub uuid: String,
    pub name: String,
    pub file_size_bytes: u64,
    pub num_tables: u64,
    pub metrics: Option<D1Metrics>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct R2Info {
    pub name: String,
    pub r2_dev_enabled: bool,
    pub public_custom_domains: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueInfo {
    pub id: String,
    pub name: String,
    pub consumers_total: u64,
    pub backlog_messages: u64,
    pub has_dlq: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsRecordInfo {
    pub id: String,
    pub record_type: String,
    pub name: String,
    pub content: String,
    pub proxied: bool,
    pub dangling_status: Option<String>, // "missing_worker" | "nxdomain"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoneInfo {
    pub id: String,
    pub name: String,
    pub plan_name: String,
    pub plan_price_usd: f64,
    pub ssl_mode: String,
    pub always_use_https: bool,
    pub min_tls_version: String,
    pub hsts_enabled: bool,
    pub dnssec_status: String,
    pub waf_checked: bool,
    pub has_rate_limit_rule: bool,
    pub has_waf_rule: bool,
    pub dns_records: Vec<DnsRecordInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: String,
    pub action_type: String,
    pub actor_email: String,
    pub actor_ip: Option<String>,
    pub interface: Option<String>,
    pub action_result: String,
    pub resource_type: String,
    pub resource_name: Option<String>,
    pub summary: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
    pub is_sensitive: bool,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerUsageDetail {
    pub script_name: String,
    pub requests_24h: u64,
    pub requests_7d: u64,
    pub errors_24h: u64,
    pub cpu_time_ms_24h: f64,
    pub cpu_p99_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct D1UsageDetail {
    pub database_id: String,
    pub database_name: String,
    pub rows_read_24h: u64,
    pub rows_read_7d: u64,
    pub rows_written_24h: u64,
    pub queries_24h: u64,
    pub avg_rows_per_query: f64,
    pub storage_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct R2UsageDetail {
    pub bucket_name: String,
    pub storage_bytes: u64,
    pub object_count: u64,
    pub class_a_ops_24h: u64,
    pub class_b_ops_24h: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyUsagePoint {
    pub date: String,
    pub worker_requests: u64,
    pub worker_errors: u64,
    pub d1_rows_read: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountUsage24h {
    pub worker_requests_24h: u64,
    pub worker_cpu_ms_24h: f64,
    pub d1_rows_read_24h: u64,
    pub d1_rows_written_24h: u64,
    pub d1_storage_bytes: u64,
    pub r2_storage_bytes: u64,
    pub r2_class_a_24h: u64,
    pub r2_class_b_24h: u64,
    pub daily_trend: Vec<DailyUsagePoint>,
    pub worker_breakdown: Vec<WorkerUsageDetail>,
    pub d1_breakdown: Vec<D1UsageDetail>,
    pub r2_breakdown: Vec<R2UsageDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PagesProjectInfo {
    pub name: String,
    pub subdomain: String,
    pub custom_domains: Vec<String>,
    pub latest_deployment_status: String, // "success" | "failure" | "unknown"
    pub production_branch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessAppInfo {
    pub id: String,
    pub name: String,
    pub domain: String,
    pub policies_count: usize,
    pub allows_everyone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KvNamespaceInfo {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiGatewayProviderStat {
    pub provider: String,
    pub requests: u64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiGatewayInfo {
    pub id: String,
    pub account_id: String,
    pub account_name: String,
    pub name: String,
    pub authentication: bool,
    pub cache_invalidate_on_update: bool,
    pub cache_ttl: u64,
    pub collect_logs: bool,
    pub rate_limiting_interval: Option<u64>,
    pub rate_limiting_limit: Option<u64>,
    pub rate_limiting_technique: Option<String>,
    pub requests_24h: u64,
    pub cached_requests_24h: u64,
    pub errors_24h: u64,
    pub tokens_24h: u64,
    pub estimated_cost_usd: f64,
    pub estimated_savings_usd: f64,
    pub avg_latency_ms: f64,
    pub top_providers: Vec<AiGatewayProviderStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiGatewayLogEntry {
    pub id: String,
    pub created_at: String,
    pub provider: String,
    pub model: String,
    pub cached: bool,
    pub status_code: u16,
    pub duration_ms: u64,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost_usd: f64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SslCertPackInfo {
    pub id: String,
    pub zone_id: String,
    pub zone_name: String,
    pub status: String,
    pub hosts: Vec<String>,
    pub expires_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSnapshot {
    pub token_id: String,
    pub token_label: String,
    pub token_expires_at: Option<String>,
    pub account: AccountInfo,
    pub plan: AccountPlanInfo,
    pub workers: Vec<WorkerInfo>,
    pub d1_databases: Vec<D1Info>,
    pub r2_buckets: Vec<R2Info>,
    pub kv_namespaces: Vec<KvNamespaceInfo>,
    pub pages_projects: Vec<PagesProjectInfo>,
    pub access_apps: Vec<AccessAppInfo>,
    pub queues: Vec<QueueInfo>,
    pub zones: Vec<ZoneInfo>,
    pub ai_gateways: Vec<AiGatewayInfo>,
    pub ssl_certs: Vec<SslCertPackInfo>,
    pub audit_logs: Vec<AuditLogEntry>,
    pub usage_24h: AccountUsage24h,
}
