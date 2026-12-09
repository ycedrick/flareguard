export type Severity = "critical" | "high" | "medium" | "warning";

export type NavTab =
  | "inbox"
  | "apps"
  | "topology"
  | "ai"
  | "usage"
  | "accounts"
  | "rules"
  | "settings";

export type ThemeMode = "system" | "dark" | "light";
export type AccentColor = "orange" | "indigo" | "emerald" | "sky" | "rose";
export type UiScale = "compact" | "comfortable" | "large";
export type FontFamily = "sans" | "rounded" | "serif" | "mono";
export type CardStyle = "soft" | "crisp";

export interface TokenProfile {
  id: string;
  label: string;
  status: string;
  expires_at: string | null;
  last_verified_at: string | null;
  created_at: string;
}

export interface AccountRecord {
  id: string;
  token_id: string;
  name: string;
  worker_count: number;
  d1_count: number;
  r2_count: number;
  zone_count: number;
  open_findings: number;
  last_synced_at: string;
}

export interface AppRecord {
  id: string;
  account_id: string;
  account_name: string;
  name: string;
  kind: "worker_app" | "pages_app" | "standalone";
  workers: string[];
  d1_databases: string[];
  r2_buckets: string[];
  kv_namespaces: string[];
  zones: string[];
  domains: string[];
  open_findings: number;
  critical_findings: number;
  updated_at: string;
}

export interface FindingRecord {
  fingerprint: string;
  rule_id: string;
  severity: Severity;
  category: "security" | "runtime" | "drift";
  account_id: string;
  account_name: string;
  app_id: string | null;
  app_name: string | null;
  resource_type: string;
  resource_id: string;
  resource_name: string;
  title: string;
  description: string;
  why_it_matters: string;
  remediation: string;
  dashboard_url: string;
  state: string;
  first_seen_at: string;
  last_seen_at: string;
  triage_status: "snoozed" | "ignored" | null;
  triage_reason: string | null;
  snoozed_until: string | null;
}

export interface RuleDefinition {
  id: string;
  severity: Severity;
  category: "security" | "runtime" | "drift";
  resource_type: string;
  title: string;
  description: string;
}

export interface LocalWorkspaceRecord {
  id: string;
  name: string;
  root_path: string;
  config_path: string;
  worker_name: string;
  workers_dev: boolean | null;
  d1_bindings: string[];
  r2_bindings: string[];
  plain_vars: string[];
  last_parsed_at: string;
}

export interface AppSettings {
  poll_interval_minutes: number;
  notify_min_severity: "critical" | "high" | "off";
  demo_mode: boolean;
  theme: ThemeMode;
  accent_color: AccentColor;
  ui_scale: UiScale;
  font_family: FontFamily;
  card_style: CardStyle;
}

export interface DashboardSummary {
  critical: number;
  high: number;
  medium: number;
  warning: number;
  snoozed_or_ignored: number;
  total_accounts: number;
  total_apps: number;
  posture_score: number;
  posture_grade: string;
  last_scan_at: string | null;
  demo_mode: boolean;
}

export interface ScanCompletedPayload {
  summary: DashboardSummary;
  new_findings: number;
}

export interface RemediationPreview {
  fingerprint: string;
  rule_id: string;
  supported: boolean;
  title: string;
  http_method: string;
  endpoint: string;
  required_scope: string;
  current_state: string;
  proposed_state: string;
  payload: unknown;
  reversible_note: string;
}

export interface RemediationResult {
  success: boolean;
  message: string;
  simulated: boolean;
}

export interface RemediationHistoryRecord {
  id: number;
  fingerprint: string;
  rule_id: string;
  account_id: string;
  resource_name: string;
  action_summary: string;
  status: string;
  error_message: string | null;
  applied_at: string;
}

export interface ZonePlanSummary {
  zone_name: string;
  plan_name: string;
  monthly_price_usd: number;
}

export interface AccountPlanInfo {
  workers_plan: "free" | "paid" | "enterprise" | string;
  plan_source: "detected" | "override" | "inferred" | string;
  zone_plans: ZonePlanSummary[];
}

export interface CostLineItem {
  category: string;
  label: string;
  included_label: string;
  projected_label: string;
  quota_pct: number;
  estimated_usd: number;
  is_hard_limit: boolean;
}

export interface DailyUsagePoint {
  date: string;
  worker_requests: number;
  worker_errors: number;
  d1_rows_read: number;
}

export interface WorkerUsageDetail {
  script_name: string;
  requests_24h: number;
  requests_7d: number;
  errors_24h: number;
  cpu_time_ms_24h: number;
  cpu_p99_ms: number;
}

export interface D1UsageDetail {
  database_id: string;
  database_name: string;
  rows_read_24h: number;
  rows_read_7d: number;
  rows_written_24h: number;
  queries_24h: number;
  avg_rows_per_query: number;
  storage_bytes: number;
}

export interface R2UsageDetail {
  bucket_name: string;
  storage_bytes: number;
  object_count: number;
  class_a_ops_24h: number;
  class_b_ops_24h: number;
}

export interface AccountCostForecast {
  account_id: string;
  account_name: string;
  plan: AccountPlanInfo;
  is_free_tier: boolean;
  projected_monthly_usd: number;
  workers_requests_30d: number;
  workers_quota_pct: number;
  d1_rows_read_30d: number;
  d1_reads_quota_pct: number;
  d1_rows_written_30d: number;
  d1_writes_quota_pct: number;
  d1_storage_gb: number;
  d1_storage_quota_pct: number;
  r2_storage_gb: number;
  line_items: CostLineItem[];
  daily_trend: DailyUsagePoint[];
  worker_breakdown: WorkerUsageDetail[];
  d1_breakdown: D1UsageDetail[];
  r2_breakdown: R2UsageDetail[];
  insights: string[];
  updated_at: string;
}

export interface AuditEventRecord {
  id: string;
  account_id: string;
  account_name: string;
  action_type: string;
  actor_email: string;
  actor_ip: string | null;
  interface: string | null;
  action_result: string;
  resource_type: string;
  resource_name: string | null;
  summary: string;
  old_value: string | null;
  new_value: string | null;
  is_sensitive: boolean;
  occurred_at: string;
}

export interface PolicyThresholds {
  worker_error_rate_pct: number;
  worker_min_requests_1h: number;
  d1_size_warn_pct: number;
  d1_rows_read_1h_threshold: number;
  queue_backlog_threshold: number;
  token_expiry_warn_days: number;
  monthly_budget_usd: number;
  quota_warn_pct: number;
}

export interface PolicyConfig {
  name: string;
  disabled_rules: string[];
  severity_overrides: Record<string, Severity>;
  thresholds: PolicyThresholds;
}

export interface PostureSnapshot {
  date: string;
  account_id: string;
  score: number;
  grade: string;
  critical: number;
  high: number;
  medium: number;
  warning: number;
  projected_monthly_usd: number;
}

export type WebhookKind =
  | "discord"
  | "slack"
  | "telegram"
  | "teams"
  | "ntfy"
  | "generic";

export interface WebhookProfile {
  id: string;
  name: string;
  kind: WebhookKind;
  min_severity: "critical" | "high";
  enabled: boolean;
  created_at: string;
}

export interface TailConsoleLine {
  level: string;
  message: string;
}

export interface TailLogEvent {
  id: string;
  timestamp: string;
  script_name: string;
  outcome: string;
  method: string;
  url: string;
  status: number | null;
  logs: TailConsoleLine[];
  exceptions: string[];
}

export interface TailStatusPayload {
  active: boolean;
  script_name: string | null;
  message: string;
}

export interface D1QueryResult {
  columns: string[];
  rows: unknown[][];
  duration_ms: number;
  rows_read: number;
}

export interface R2ObjectEntry {
  key: string;
  size_bytes: number;
  etag: string;
  uploaded: string;
  content_type: string;
  storage_class: string;
}

export interface R2ObjectPreview {
  key: string;
  content_type: string;
  size_bytes: number;
  kind: "image" | "text" | "binary";
  data_url: string | null;
  text_content: string | null;
  note: string | null;
}

export interface WorkerDeploymentRecord {
  id: string;
  version_id: string;
  percentage: number;
  created_on: string;
  author_email: string;
  source: string;
  is_active: boolean;
}

export interface EndpointCheckRecord {
  domain: string;
  account_id: string;
  account_name: string;
  status_code: number | null;
  latency_ms: number;
  ok: boolean;
  error_message: string | null;
  checked_at: string;
}

export interface DnsDiffLine {
  change_type: "added" | "removed" | "modified";
  summary: string;
}

export interface DnsSnapshotSummary {
  zone_id: string;
  zone_name: string;
  account_id: string;
  account_name: string;
  record_count: number;
  snapshot_count: number;
  last_changed_at: string;
  recent_diff: DnsDiffLine[];
}

export interface AiGatewayProviderStat {
  provider: string;
  requests: number;
  cost_usd: number;
}

export interface AiGatewayInfo {
  id: string;
  account_id: string;
  account_name: string;
  name: string;
  authentication: boolean;
  cache_invalidate_on_update: boolean;
  cache_ttl: number;
  collect_logs: boolean;
  rate_limiting_interval: number | null;
  rate_limiting_limit: number | null;
  rate_limiting_technique: string | null;
  requests_24h: number;
  cached_requests_24h: number;
  errors_24h: number;
  tokens_24h: number;
  estimated_cost_usd: number;
  estimated_savings_usd: number;
  avg_latency_ms: number;
  top_providers: AiGatewayProviderStat[];
}

export interface AiGatewayLogEntry {
  id: string;
  created_at: string;
  provider: string;
  model: string;
  cached: boolean;
  status_code: number;
  duration_ms: number;
  tokens_in: number;
  tokens_out: number;
  cost_usd: number;
  path: string;
}

export interface KvKeyEntry {
  name: string;
  expiration: number | null;
  metadata: unknown | null;
}

export interface KvValueResult {
  key: string;
  value: string;
  is_json: boolean;
  size_bytes: number;
}

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
  notes: string;
}
