import { useCallback, useEffect, useState } from "react";
import { CommandPalette } from "./components/CommandPalette";
import {
  DataExplorerDrawer,
  type DataExplorerTarget,
} from "./components/DataExplorerDrawer";
import { DeploymentsDrawer } from "./components/DeploymentsDrawer";
import { FindingDetailDrawer } from "./components/FindingDetailDrawer";
import { LiveTailDrawer } from "./components/LiveTailDrawer";
import { Sidebar } from "./components/Sidebar";
import { api } from "./lib/tauri";
import {
  applyAppearance,
  DEFAULT_APPEARANCE,
  hydrateInitialAppearance,
} from "./lib/theme";
import { AccountsPage } from "./pages/AccountsPage";
import { AiGatewayPage } from "./pages/AiGatewayPage";
import { AppsPage } from "./pages/AppsPage";
import { InboxPage } from "./pages/InboxPage";
import { RulesPage } from "./pages/RulesPage";
import { SettingsPage } from "./pages/SettingsPage";
import { TopologyPage } from "./pages/TopologyPage";
import { UsagePage } from "./pages/UsagePage";
import type {
  AccountCostForecast,
  AccountRecord,
  AiGatewayInfo,
  AppRecord,
  AppSettings,
  AuditEventRecord,
  DashboardSummary,
  DnsSnapshotSummary,
  EndpointCheckRecord,
  FindingRecord,
  LocalWorkspaceRecord,
  NavTab,
  PolicyConfig,
  PostureSnapshot,
  RemediationHistoryRecord,
  RuleDefinition,
  ThemeMode,
  TokenProfile,
  UpdateCheckResult,
  WebhookProfile,
} from "./types/flareguard";

const DEFAULT_POLICY: PolicyConfig = {
  name: "Default FlareGuard Policy",
  disabled_rules: [],
  severity_overrides: {},
  thresholds: {
    worker_error_rate_pct: 2.0,
    worker_min_requests_1h: 50,
    d1_size_warn_pct: 80.0,
    d1_rows_read_1h_threshold: 5_000_000,
    queue_backlog_threshold: 500,
    token_expiry_warn_days: 14,
    monthly_budget_usd: 20.0,
    quota_warn_pct: 85.0,
  },
};

export function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("inbox");
  const [selectedAccountId, setSelectedAccountId] = useState<string | null>(
    null
  );
  const [includeTriaged, setIncludeTriaged] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [cmdOpen, setCmdOpen] = useState(false);
  const [tailTarget, setTailTarget] = useState<{
    accountId: string;
    scriptName: string;
  } | null>(null);
  const [deployTarget, setDeployTarget] = useState<{
    accountId: string;
    scriptName: string;
  } | null>(null);
  const [explorerTarget, setExplorerTarget] =
    useState<DataExplorerTarget>(null);
  const [quickFinding, setQuickFinding] = useState<FindingRecord | null>(null);

  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [accounts, setAccounts] = useState<AccountRecord[]>([]);
  const [tokens, setTokens] = useState<TokenProfile[]>([]);
  const [apps, setApps] = useState<AppRecord[]>([]);
  const [findings, setFindings] = useState<FindingRecord[]>([]);
  const [rules, setRules] = useState<RuleDefinition[]>([]);
  const [workspaces, setWorkspaces] = useState<LocalWorkspaceRecord[]>([]);
  const [forecasts, setForecasts] = useState<AccountCostForecast[]>([]);
  const [auditEvents, setAuditEvents] = useState<AuditEventRecord[]>([]);
  const [remediationHistory, setRemediationHistory] = useState<
    RemediationHistoryRecord[]
  >([]);
  const [policy, setPolicy] = useState<PolicyConfig>(DEFAULT_POLICY);
  const [postureHistory, setPostureHistory] = useState<PostureSnapshot[]>([]);
  const [webhooks, setWebhooks] = useState<WebhookProfile[]>([]);
  const [endpointChecks, setEndpointChecks] = useState<EndpointCheckRecord[]>(
    []
  );
  const [dnsSnapshots, setDnsSnapshots] = useState<DnsSnapshotSummary[]>([]);
  const [aiGateways, setAiGateways] = useState<AiGatewayInfo[]>([]);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);

  const [settings, setSettings] = useState<AppSettings>(() => ({
    poll_interval_minutes: 15,
    notify_min_severity: "high",
    demo_mode: false,
    ...hydrateInitialAppearance(),
  }));

  // Global Cmd+K / Ctrl+K shortcut for Command Palette
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCmdOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    applyAppearance(settings);
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => {
      if (settings.theme === "system") {
        applyAppearance(settings);
      }
    };
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, [settings]);

  const loadAll = useCallback(async () => {
    try {
      const [
        sum,
        accs,
        toks,
        appList,
        findList,
        ruleList,
        appSettings,
        wsList,
        costList,
        auditList,
        remHistory,
        policyCfg,
        postureHist,
        hookList,
        epChecks,
        dnsSnaps,
        gwList,
      ] = await Promise.all([
        api.getDashboardSummary(selectedAccountId),
        api.listAccounts(),
        api.listTokens(),
        api.listApps(selectedAccountId),
        api.listFindings(selectedAccountId, includeTriaged),
        api.listRules(),
        api.getSettings(),
        api.listLocalWorkspaces(),
        api.listCostForecasts(selectedAccountId),
        api.listAuditEvents(selectedAccountId),
        api.listRemediationHistory(),
        api.getPolicyConfig(),
        api.listPostureHistory(selectedAccountId),
        api.listWebhooks(),
        api.listEndpointChecks(selectedAccountId),
        api.listDnsSnapshots(selectedAccountId),
        api.listAiGateways(selectedAccountId),
      ]);
      setSummary(sum);
      setAccounts(accs);
      setTokens(toks);
      setApps(appList);
      setFindings(findList);
      setRules(ruleList);
      setSettings({ ...DEFAULT_APPEARANCE, ...appSettings });
      setWorkspaces(wsList);
      setForecasts(costList);
      setAuditEvents(auditList);
      setRemediationHistory(remHistory);
      setPolicy(policyCfg);
      setPostureHistory(postureHist);
      setWebhooks(hookList);
      setEndpointChecks(epChecks);
      setDnsSnapshots(dnsSnaps);
      setAiGateways(gwList);
    } catch (e) {
      setErrorBanner(String(e));
    }
  }, [selectedAccountId, includeTriaged]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  // Passive check for newer GitHub Release once on startup
  useEffect(() => {
    void api
      .checkForUpdate()
      .then(setUpdateInfo)
      .catch(() => {});
  }, []);

  useEffect(() => {
    let unlistenStart: (() => void) | undefined;
    let unlistenDone: (() => void) | undefined;
    let unlistenErr: (() => void) | undefined;

    void (async () => {
      unlistenStart = await api.onScanStarted(() => {
        setScanning(true);
        setErrorBanner(null);
      });
      unlistenDone = await api.onScanCompleted(() => {
        setScanning(false);
        void loadAll();
      });
      unlistenErr = await api.onScanError((msg) => {
        setScanning(false);
        setErrorBanner(msg);
      });
    })();

    return () => {
      unlistenStart?.();
      unlistenDone?.();
      unlistenErr?.();
    };
  }, [loadAll]);

  const handleUpdateSettings = async (next: AppSettings) => {
    setSettings(next);
    applyAppearance(next);
    try {
      await api.updateSettings(next);
    } catch (e) {
      setErrorBanner(String(e));
    }
  };

  const handleUpdatePolicy = async (next: PolicyConfig) => {
    setPolicy(next);
    await api.updatePolicyConfig(next);
    await loadAll();
  };

  const handleCycleTheme = () => {
    const order: ThemeMode[] = ["system", "light", "dark"];
    const nextTheme =
      order[(order.indexOf(settings.theme) + 1) % order.length];
    void handleUpdateSettings({ ...settings, theme: nextTheme });
  };

  const handleTriggerScan = async () => {
    setScanning(true);
    setErrorBanner(null);
    try {
      await api.triggerScan();
      await loadAll();
    } catch (e) {
      setErrorBanner(String(e));
    } finally {
      setScanning(false);
    }
  };

  const handleToggleDemo = async (enabled: boolean) => {
    setScanning(true);
    setErrorBanner(null);
    try {
      await api.setDemoMode(enabled);
      setSelectedAccountId(null);
      await loadAll();
    } catch (e) {
      setErrorBanner(String(e));
    } finally {
      setScanning(false);
    }
  };

  const handleClearCache = async () => {
    await api.clearCache();
    await loadAll();
  };

  const handleStartTail = (accountId: string, scriptName: string) => {
    setTailTarget({ accountId, scriptName });
  };

  return (
    <div
      style={{ backgroundColor: "var(--canvas)", color: "var(--text-primary)" }}
      className="h-screen w-screen overflow-hidden flex p-4 gap-4"
    >
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        accounts={accounts}
        selectedAccountId={selectedAccountId}
        onSelectAccount={setSelectedAccountId}
        summary={summary}
        scanning={scanning}
        onTriggerScan={handleTriggerScan}
        theme={settings.theme}
        onCycleTheme={handleCycleTheme}
        onOpenCommandPalette={() => setCmdOpen(true)}
        aiGatewayCount={aiGateways.length}
        updateInfo={updateInfo}
      />

      <main className="flex-1 overflow-y-auto pr-1">
        {errorBanner && (
          <div
            style={{
              backgroundColor: "var(--sev-critical-bg)",
              color: "var(--sev-critical-fg)",
            }}
            className="max-w-7xl mx-auto mb-4 px-5 py-3.5 rounded-2xl text-sm font-medium flex items-center justify-between"
          >
            <span>{errorBanner}</span>
            <button
              onClick={() => setErrorBanner(null)}
              className="underline ml-4 cursor-pointer"
            >
              Dismiss
            </button>
          </div>
        )}

        {activeTab === "inbox" && (
          <InboxPage
            findings={findings}
            summary={summary}
            postureHistory={postureHistory}
            selectedAccountId={selectedAccountId}
            includeTriaged={includeTriaged}
            onToggleIncludeTriaged={setIncludeTriaged}
            onRefresh={loadAll}
            onEnableDemo={() => handleToggleDemo(true)}
            onGoToAccounts={() => setActiveTab("accounts")}
          />
        )}

        {activeTab === "apps" && (
          <AppsPage
            apps={apps}
            workspaces={workspaces}
            findings={findings}
            onRefresh={loadAll}
            onStartTail={handleStartTail}
            onOpenDeployments={(accountId, scriptName) =>
              setDeployTarget({ accountId, scriptName })
            }
            onOpenExplorer={setExplorerTarget}
          />
        )}

        {activeTab === "topology" && (
          <TopologyPage
            apps={apps}
            aiGateways={aiGateways}
            findings={findings}
            onStartTail={handleStartTail}
            onOpenFinding={setQuickFinding}
          />
        )}

        {activeTab === "ai" && <AiGatewayPage gateways={aiGateways} />}

        {activeTab === "usage" && (
          <UsagePage
            forecasts={forecasts}
            auditEvents={auditEvents}
            remediationHistory={remediationHistory}
            endpointChecks={endpointChecks}
            dnsSnapshots={dnsSnapshots}
            policy={policy}
            onRefresh={loadAll}
          />
        )}

        {activeTab === "accounts" && (
          <AccountsPage
            tokens={tokens}
            accounts={accounts}
            demoMode={settings.demo_mode}
            onRefresh={loadAll}
            onToggleDemo={handleToggleDemo}
          />
        )}

        {activeTab === "rules" && (
          <RulesPage
            rules={rules}
            policy={policy}
            onUpdatePolicy={handleUpdatePolicy}
            onRefresh={loadAll}
          />
        )}

        {activeTab === "settings" && (
          <SettingsPage
            settings={settings}
            webhooks={webhooks}
            updateInfo={updateInfo}
            onUpdateInfo={setUpdateInfo}
            onChangeSettings={handleUpdateSettings}
            onClearCache={handleClearCache}
            onRefresh={loadAll}
          />
        )}
      </main>

      <CommandPalette
        open={cmdOpen}
        onClose={() => setCmdOpen(false)}
        apps={apps}
        findings={findings}
        onNavigate={setActiveTab}
        onTriggerScan={handleTriggerScan}
        onCycleTheme={handleCycleTheme}
        onStartTail={handleStartTail}
        onOpenFinding={setQuickFinding}
      />

      <LiveTailDrawer
        target={tailTarget}
        onClose={() => setTailTarget(null)}
      />

      <DeploymentsDrawer
        target={deployTarget}
        onClose={() => setDeployTarget(null)}
        onRolledBack={loadAll}
      />

      <DataExplorerDrawer
        target={explorerTarget}
        onClose={() => setExplorerTarget(null)}
      />

      <FindingDetailDrawer
        finding={quickFinding}
        onClose={() => setQuickFinding(null)}
        onUpdated={loadAll}
      />
    </div>
  );
}
