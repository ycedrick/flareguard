import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  disable as disableAutostart,
  enable as enableAutostart,
  isEnabled as isAutostartEnabled,
} from "@tauri-apps/plugin-autostart";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AccountCostForecast,
  AccountRecord,
  AiGatewayInfo,
  AiGatewayLogEntry,
  AppRecord,
  AppSettings,
  AuditEventRecord,
  D1QueryResult,
  DashboardSummary,
  DnsSnapshotSummary,
  EndpointCheckRecord,
  FindingRecord,
  KvKeyEntry,
  KvValueResult,
  LocalWorkspaceRecord,
  PolicyConfig,
  PostureSnapshot,
  R2ObjectEntry,
  R2ObjectPreview,
  RemediationHistoryRecord,
  RemediationPreview,
  RemediationResult,
  RuleDefinition,
  ScanCompletedPayload,
  TailLogEvent,
  TailStatusPayload,
  TokenProfile,
  UpdateCheckResult,
  WebhookKind,
  WebhookProfile,
  WorkerDeploymentRecord,
} from "../types/flareguard";

export const api = {
  addToken: (label: string, token: string) =>
    invoke<TokenProfile>("add_token", { label, token }),

  listTokens: () => invoke<TokenProfile[]>("list_tokens"),

  removeToken: (tokenId: string) => invoke<void>("remove_token", { tokenId }),

  setDemoMode: (enabled: boolean) =>
    invoke<ScanCompletedPayload>("set_demo_mode", { enabled }),

  triggerScan: () => invoke<ScanCompletedPayload>("trigger_scan"),

  getDashboardSummary: (accountId: string | null) =>
    invoke<DashboardSummary>("get_dashboard_summary", { accountId }),

  listFindings: (accountId: string | null, includeTriaged: boolean) =>
    invoke<FindingRecord[]>("list_findings", { accountId, includeTriaged }),

  snoozeFinding: (fingerprint: string, hours: number, reason?: string) =>
    invoke<void>("snooze_finding", {
      fingerprint,
      hours,
      reason: reason ?? null,
    }),

  ignoreFinding: (fingerprint: string, reason: string) =>
    invoke<void>("ignore_finding", { fingerprint, reason }),

  reopenFinding: (fingerprint: string) =>
    invoke<void>("reopen_finding", { fingerprint }),

  listAccounts: () => invoke<AccountRecord[]>("list_accounts"),

  listApps: (accountId: string | null) =>
    invoke<AppRecord[]>("list_apps", { accountId }),

  listRules: () => invoke<RuleDefinition[]>("list_rules"),

  getSettings: () => invoke<AppSettings>("get_settings"),

  updateSettings: (settings: AppSettings) =>
    invoke<void>("update_settings", { settings }),

  clearCache: () => invoke<void>("clear_cache"),

  linkLocalWorkspace: (path: string) =>
    invoke<LocalWorkspaceRecord[]>("link_local_workspace", { path }),

  listLocalWorkspaces: () =>
    invoke<LocalWorkspaceRecord[]>("list_local_workspaces"),

  removeLocalWorkspace: (id: string) =>
    invoke<void>("remove_local_workspace", { id }),

  exportReport: (
    accountId: string | null,
    format: "markdown" | "json",
    destinationPath?: string | null
  ) =>
    invoke<string>("export_report", {
      accountId,
      format,
      destinationPath: destinationPath ?? null,
    }),

  pickFolder: async (): Promise<string | null> => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Select a Worker repo or parent folder (e.g. GitHub)",
    });
    return typeof selected === "string" ? selected : null;
  },

  pickSaveReportPath: async (
    format: "markdown" | "json"
  ): Promise<string | null> => {
    const ext = format === "json" ? "json" : "md";
    const date = new Date().toISOString().slice(0, 10);
    const selected = await saveDialog({
      defaultPath: `flareguard-report-${date}.${ext}`,
      filters: [
        {
          name: format === "json" ? "JSON Report" : "Markdown Report",
          extensions: [ext],
        },
      ],
    });
    return typeof selected === "string" ? selected : null;
  },

  previewRemediation: (fingerprint: string) =>
    invoke<RemediationPreview>("preview_remediation", { fingerprint }),

  applyRemediation: (fingerprint: string) =>
    invoke<RemediationResult>("apply_remediation", { fingerprint }),

  listRemediationHistory: () =>
    invoke<RemediationHistoryRecord[]>("list_remediation_history"),

  listCostForecasts: (accountId: string | null) =>
    invoke<AccountCostForecast[]>("list_cost_forecasts", { accountId }),

  listAuditEvents: (accountId: string | null) =>
    invoke<AuditEventRecord[]>("list_audit_events", { accountId }),

  getPolicyConfig: () => invoke<PolicyConfig>("get_policy_config"),

  updatePolicyConfig: (policy: PolicyConfig) =>
    invoke<ScanCompletedPayload>("update_policy_config", { policy }),

  exportPolicyPack: (destinationPath: string) =>
    invoke<void>("export_policy_pack", { destinationPath }),

  importPolicyPack: (sourcePath: string) =>
    invoke<PolicyConfig>("import_policy_pack", { sourcePath }),

  setAccountPlanOverride: (accountId: string, workersPlan: "free" | "paid") =>
    invoke<ScanCompletedPayload>("set_account_plan_override", {
      accountId,
      workersPlan,
    }),

  startWorkerTail: (accountId: string, scriptName: string) =>
    invoke<void>("start_worker_tail", { accountId, scriptName }),

  stopWorkerTail: () => invoke<void>("stop_worker_tail"),

  listPostureHistory: (accountId: string | null) =>
    invoke<PostureSnapshot[]>("list_posture_history", { accountId }),

  addWebhook: (
    name: string,
    kind: WebhookKind,
    url: string,
    minSeverity: "critical" | "high"
  ) =>
    invoke<WebhookProfile>("add_webhook", {
      name,
      kind,
      url,
      minSeverity,
    }),

  listWebhooks: () => invoke<WebhookProfile[]>("list_webhooks"),

  toggleWebhook: (id: string, enabled: boolean) =>
    invoke<void>("toggle_webhook", { id, enabled }),

  removeWebhook: (id: string) => invoke<void>("remove_webhook", { id }),

  testWebhook: (id: string) => invoke<string>("test_webhook", { id }),

  onTailEvent: (cb: (ev: TailLogEvent) => void): Promise<UnlistenFn> =>
    listen<TailLogEvent>("tail:event", (e) => cb(e.payload)),

  onTailStatus: (cb: (st: TailStatusPayload) => void): Promise<UnlistenFn> =>
    listen<TailStatusPayload>("tail:status", (e) => cb(e.payload)),

  queryD1Readonly: (
    accountId: string,
    databaseName: string,
    sql: string
  ) =>
    invoke<D1QueryResult>("query_d1_readonly", {
      accountId,
      databaseName,
      sql,
    }),

  listR2Objects: (accountId: string, bucketName: string) =>
    invoke<R2ObjectEntry[]>("list_r2_objects", { accountId, bucketName }),

  previewR2Object: (accountId: string, bucketName: string, key: string) =>
    invoke<R2ObjectPreview>("preview_r2_object", {
      accountId,
      bucketName,
      key,
    }),

  downloadR2Object: (
    accountId: string,
    bucketName: string,
    key: string,
    destinationPath: string
  ) =>
    invoke<string>("download_r2_object", {
      accountId,
      bucketName,
      key,
      destinationPath,
    }),

  pickSaveR2Path: async (key: string): Promise<string | null> => {
    const filename = key.split("/").pop() || "object.bin";
    const selected = await saveDialog({
      defaultPath: filename,
    });
    return typeof selected === "string" ? selected : null;
  },

  listWorkerDeployments: (accountId: string, scriptName: string) =>
    invoke<WorkerDeploymentRecord[]>("list_worker_deployments", {
      accountId,
      scriptName,
    }),

  rollbackWorkerDeployment: (
    accountId: string,
    scriptName: string,
    targetVersionId: string
  ) =>
    invoke<string>("rollback_worker_deployment", {
      accountId,
      scriptName,
      targetVersionId,
    }),

  listEndpointChecks: (accountId: string | null) =>
    invoke<EndpointCheckRecord[]>("list_endpoint_checks", { accountId }),

  listDnsSnapshots: (accountId: string | null) =>
    invoke<DnsSnapshotSummary[]>("list_dns_snapshots", { accountId }),

  exportDnsBind: (zoneId: string, destinationPath?: string | null) =>
    invoke<string>("export_dns_bind", {
      zoneId,
      destinationPath: destinationPath ?? null,
    }),

  listAiGateways: (accountId: string | null) =>
    invoke<AiGatewayInfo[]>("list_ai_gateways", { accountId }),

  listAiGatewayLogs: (accountId: string, gatewayId: string) =>
    invoke<AiGatewayLogEntry[]>("list_ai_gateway_logs", {
      accountId,
      gatewayId,
    }),

  listKvKeys: (
    accountId: string,
    namespaceName: string,
    prefix?: string | null
  ) =>
    invoke<KvKeyEntry[]>("list_kv_keys", {
      accountId,
      namespaceName,
      prefix: prefix ?? null,
    }),

  getKvValue: (accountId: string, namespaceName: string, key: string) =>
    invoke<KvValueResult>("get_kv_value", { accountId, namespaceName, key }),

  checkForUpdate: () => invoke<UpdateCheckResult>("check_for_update"),

  pickSaveBindPath: async (zoneName: string): Promise<string | null> => {
    const date = new Date().toISOString().slice(0, 10);
    const selected = await saveDialog({
      defaultPath: `${zoneName}-dns-${date}.txt`,
      filters: [{ name: "BIND Zone File", extensions: ["txt", "zone"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  getAutostartEnabled: async (): Promise<boolean> => {
    try {
      return await isAutostartEnabled();
    } catch {
      return false;
    }
  },

  setAutostartEnabled: async (enabled: boolean): Promise<boolean> => {
    if (enabled) {
      await enableAutostart();
    } else {
      await disableAutostart();
    }
    return await isAutostartEnabled();
  },

  pickPolicySavePath: async (): Promise<string | null> => {
    const selected = await saveDialog({
      defaultPath: "flareguard-policy.json",
      filters: [{ name: "Policy Pack JSON", extensions: ["json"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  pickPolicyOpenPath: async (): Promise<string | null> => {
    const selected = await openDialog({
      multiple: false,
      filters: [{ name: "Policy Pack JSON", extensions: ["json"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  openExternalUrl: async (url: string) => {
    try {
      await openUrl(url);
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  },

  onScanStarted: (cb: () => void): Promise<UnlistenFn> =>
    listen("scan:started", () => cb()),

  onScanCompleted: (
    cb: (payload: ScanCompletedPayload) => void
  ): Promise<UnlistenFn> =>
    listen<ScanCompletedPayload>("scan:completed", (e) => cb(e.payload)),

  onScanError: (cb: (msg: string) => void): Promise<UnlistenFn> =>
    listen<string>("scan:error", (e) => cb(e.payload)),
};
