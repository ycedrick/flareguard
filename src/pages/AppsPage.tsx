import { useMemo, useState } from "react";
import {
  Boxes,
  ChevronDown,
  ChevronRight,
  Cpu,
  Database,
  ExternalLink,
  FolderGit2,
  FolderPlus,
  GitCompareArrows,
  Globe,
  HardDrive,
  History,
  KeyRound,
  Layers,
  Radio,
  Search,
  ShieldAlert,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import type { DataExplorerTarget } from "../components/DataExplorerDrawer";
import { api } from "../lib/tauri";
import type {
  AppRecord,
  FindingRecord,
  LocalWorkspaceRecord,
} from "../types/flareguard";

interface AppsPageProps {
  apps: AppRecord[];
  workspaces: LocalWorkspaceRecord[];
  findings: FindingRecord[];
  onRefresh: () => void;
  onStartTail: (accountId: string, scriptName: string) => void;
  onOpenDeployments: (accountId: string, scriptName: string) => void;
  onOpenExplorer: (target: DataExplorerTarget) => void;
}

type AppFilter = "all" | "production" | "staging" | "issues" | "standalone";

function isStagingApp(app: AppRecord): boolean {
  if (app.kind === "standalone") return false;
  const n = app.name.toLowerCase();
  return (
    n.includes("staging") ||
    n.endsWith("-dev") ||
    n.includes("-dev-") ||
    n.includes("preview")
  );
}

export function AppsPage({
  apps,
  workspaces,
  findings,
  onRefresh,
  onStartTail,
  onOpenDeployments,
  onOpenExplorer,
}: AppsPageProps) {
  const [linking, setLinking] = useState(false);
  const [wsMessage, setWsMessage] = useState<string | null>(null);
  const [wsError, setWsError] = useState<string | null>(null);
  const [wsExpanded, setWsExpanded] = useState(false);

  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<AppFilter>("all");
  const [collapsedAccounts, setCollapsedAccounts] = useState<
    Record<string, boolean>
  >({});

  const handleLinkFolder = async () => {
    setWsError(null);
    setWsMessage(null);
    try {
      const folder = await api.pickFolder();
      if (!folder) return;
      setLinking(true);
      const found = await api.linkLocalWorkspace(folder);
      setWsMessage(
        `Linked ${found.length} wrangler config${found.length === 1 ? "" : "s"} and checked for drift.`
      );
      setWsExpanded(true);
      onRefresh();
    } catch (e) {
      setWsError(String(e));
    } finally {
      setLinking(false);
    }
  };

  const handleRemoveWorkspace = async (id: string) => {
    setWsError(null);
    try {
      await api.removeLocalWorkspace(id);
      onRefresh();
    } catch (e) {
      setWsError(String(e));
    }
  };

  const driftWorkerNames = useMemo(
    () =>
      new Set(
        findings
          .filter((f) => f.rule_id === "CF-DRIFT-001" && !f.triage_status)
          .map((f) => f.resource_name)
      ),
    [findings]
  );

  const filteredApps = useMemo(() => {
    const q = search.trim().toLowerCase();
    return apps.filter((app) => {
      if (filter === "production" && (isStagingApp(app) || app.kind === "standalone")) {
        return false;
      }
      if (filter === "staging" && !isStagingApp(app)) {
        return false;
      }
      if (filter === "issues" && app.open_findings === 0) {
        return false;
      }
      if (filter === "standalone" && app.kind !== "standalone") {
        return false;
      }
      if (q) {
        const hay = [
          app.name,
          app.account_name,
          ...app.workers,
          ...app.d1_databases,
          ...app.r2_buckets,
          ...(app.kv_namespaces ?? []),
          ...app.domains,
          ...app.zones,
        ]
          .join(" ")
          .toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [apps, filter, search]);

  // Group filtered apps cleanly by Cloudflare Account
  const groupedByAccount = useMemo(() => {
    const map = new Map<
      string,
      { accountId: string; accountName: string; apps: AppRecord[] }
    >();
    for (const app of filteredApps) {
      let group = map.get(app.account_id);
      if (!group) {
        group = {
          accountId: app.account_id,
          accountName: app.account_name,
          apps: [],
        };
        map.set(app.account_id, group);
      }
      group.apps.push(app);
    }
    return Array.from(map.values()).sort((a, b) =>
      a.accountName.localeCompare(b.accountName)
    );
  }, [filteredApps]);

  const toggleAccount = (accountId: string) => {
    setCollapsedAccounts((prev) => ({
      ...prev,
      [accountId]: !prev[accountId],
    }));
  };

  const driftCount = workspaces.filter((ws) =>
    driftWorkerNames.has(ws.worker_name)
  ).length;

  return (
    <div className="max-w-7xl mx-auto space-y-5">
      {/* Header + Filter Bar Tile */}
      <div className="bento-tile p-6 space-y-4">
        <div className="flex items-center justify-between gap-4 flex-wrap">
          <div>
            <h1 className="text-2xl font-bold tracking-tight">
              Discovered Apps
            </h1>
            <p
              style={{ color: "var(--text-secondary)" }}
              className="text-sm mt-1"
            >
              Grouped by Cloudflare account with direct{" "}
              <code className="font-mono text-xs">Tail</code>,{" "}
              <code className="font-mono text-xs">Deploys</code>,{" "}
              <code className="font-mono text-xs">D1</code>, and{" "}
              <code className="font-mono text-xs">R2</code> controls.
            </p>
          </div>
          <div className="bento-subtile px-4 py-2 text-sm font-semibold">
            {filteredApps.length} of {apps.length} App
            {apps.length === 1 ? "" : "s"}
          </div>
        </div>

        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="relative flex-1 min-w-56 max-w-sm">
            <Search
              style={{ color: "var(--text-muted)" }}
              className="w-4 h-4 absolute left-3.5 top-1/2 -translate-y-1/2"
            />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search app, worker, D1, R2, or domain…"
              className="w-full bento-input pl-10 pr-4 py-2 text-sm"
            />
          </div>

          <div
            style={{ backgroundColor: "var(--surface-elevated)" }}
            className="p-1 rounded-2xl flex items-center gap-1 flex-wrap"
          >
            {(
              [
                { id: "all", label: "All" },
                { id: "production", label: "Production" },
                { id: "staging", label: "Staging" },
                { id: "issues", label: "Has Issues" },
                { id: "standalone", label: "Standalone" },
              ] as const
            ).map((pill) => {
              const active = filter === pill.id;
              return (
                <button
                  key={pill.id}
                  onClick={() => setFilter(pill.id)}
                  style={
                    active
                      ? {
                          backgroundColor: "var(--surface)",
                          color: "var(--text-primary)",
                        }
                      : { color: "var(--text-secondary)" }
                  }
                  className="px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer transition-colors"
                >
                  {pill.label}
                </button>
              );
            })}
          </div>
        </div>
      </div>

      {/* Compact Collapsible Local Wrangler Workspaces Bar */}
      <div className="bento-tile px-5 py-4 space-y-3.5">
        <div className="flex items-center justify-between gap-4 flex-wrap">
          <button
            onClick={() => setWsExpanded((v) => !v)}
            className="flex items-center gap-3 text-left cursor-pointer"
          >
            <div
              style={{
                backgroundColor: "var(--accent-soft)",
                color: "var(--accent)",
              }}
              className="w-9 h-9 rounded-2xl flex items-center justify-center shrink-0"
            >
              <FolderGit2 className="w-4 h-4" />
            </div>
            <div>
              <div className="flex items-center gap-2 flex-wrap">
                <span className="text-sm font-bold">
                  Local Wrangler Workspaces ({workspaces.length})
                </span>
                {workspaces.length > 0 && (
                  <span
                    style={
                      driftCount > 0
                        ? {
                            backgroundColor: "var(--sev-high-bg)",
                            color: "var(--sev-high-fg)",
                          }
                        : {
                            backgroundColor: "var(--sev-ok-bg)",
                            color: "var(--sev-ok-fg)",
                          }
                    }
                    className="text-[11px] font-semibold px-2 py-0.5 rounded-full"
                  >
                    {driftCount > 0
                      ? `${driftCount} drifted`
                      : "All in sync"}
                  </span>
                )}
                {wsExpanded ? (
                  <ChevronDown
                    style={{ color: "var(--text-muted)" }}
                    className="w-4 h-4"
                  />
                ) : (
                  <ChevronRight
                    style={{ color: "var(--text-muted)" }}
                    className="w-4 h-4"
                  />
                )}
              </div>
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-xs"
              >
                Click to {wsExpanded ? "hide" : "manage"} linked{" "}
                <span className="font-mono">wrangler.toml/jsonc</span> repos
              </div>
            </div>
          </button>

          <button
            onClick={handleLinkFolder}
            disabled={linking}
            className="flex items-center gap-2 px-4 py-2 text-xs font-semibold bento-btn-primary disabled:opacity-50 cursor-pointer"
          >
            <FolderPlus className="w-4 h-4" />
            {linking ? "Scanning Folder…" : "Link Local Folder"}
          </button>
        </div>

        {wsMessage && (
          <div
            style={{
              backgroundColor: "var(--sev-ok-bg)",
              color: "var(--sev-ok-fg)",
            }}
            className="px-4 py-2.5 rounded-2xl text-xs font-semibold"
          >
            {wsMessage}
          </div>
        )}

        {wsError && (
          <div
            style={{
              backgroundColor: "var(--sev-critical-bg)",
              color: "var(--sev-critical-fg)",
            }}
            className="px-4 py-2.5 rounded-2xl text-xs font-semibold"
          >
            {wsError}
          </div>
        )}

        {wsExpanded && workspaces.length > 0 && (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-1">
            {workspaces.map((ws) => {
              const hasDrift = driftWorkerNames.has(ws.worker_name);
              return (
                <div
                  key={ws.id}
                  className="bento-subtile px-4 py-3 flex items-center justify-between gap-3"
                >
                  <div className="min-w-0 space-y-0.5">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span className="font-mono text-xs font-bold truncate">
                        {ws.worker_name}
                      </span>
                      {hasDrift ? (
                        <span
                          style={{
                            backgroundColor: "var(--sev-high-bg)",
                            color: "var(--sev-high-fg)",
                          }}
                          className="text-[10px] font-semibold px-2 py-0.5 rounded-full"
                        >
                          Drift Detected
                        </span>
                      ) : (
                        <span
                          style={{
                            backgroundColor: "var(--sev-ok-bg)",
                            color: "var(--sev-ok-fg)",
                          }}
                          className="text-[10px] font-semibold px-2 py-0.5 rounded-full"
                        >
                          In Sync
                        </span>
                      )}
                    </div>
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="font-mono text-[11px] truncate"
                      title={ws.config_path}
                    >
                      {ws.config_path}
                    </div>
                  </div>

                  <button
                    onClick={() => handleRemoveWorkspace(ws.id)}
                    style={{ color: "var(--sev-critical-fg)" }}
                    className="p-2 rounded-xl bento-interactive cursor-pointer shrink-0"
                    title="Unlink workspace"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Account-Grouped App Sections */}
      {groupedByAccount.length === 0 ? (
        <div className="bento-tile p-12 text-center space-y-2">
          <Boxes
            style={{ color: "var(--text-muted)" }}
            className="w-10 h-10 mx-auto"
          />
          <div className="text-base font-semibold">
            {apps.length === 0
              ? "No apps discovered yet"
              : "No apps match this filter"}
          </div>
          <div style={{ color: "var(--text-muted)" }} className="text-sm">
            {apps.length === 0
              ? "Connect a Cloudflare token or enable Demo Mode to see your apps grouped automatically."
              : "Try clearing the search query or switching the environment pill above."}
          </div>
        </div>
      ) : (
        <div className="space-y-6">
          {groupedByAccount.map((group) => {
            const collapsed = Boolean(collapsedAccounts[group.accountId]);
            const groupIssues = group.apps.reduce(
              (sum, a) => sum + a.open_findings,
              0
            );
            return (
              <section key={group.accountId} className="space-y-3.5">
                {/* Account Section Header */}
                <button
                  onClick={() => toggleAccount(group.accountId)}
                  className="w-full flex items-center justify-between gap-3 px-2 py-1 cursor-pointer group"
                >
                  <div className="flex items-center gap-2.5">
                    {collapsed ? (
                      <ChevronRight
                        style={{ color: "var(--text-muted)" }}
                        className="w-4 h-4"
                      />
                    ) : (
                      <ChevronDown
                        style={{ color: "var(--text-muted)" }}
                        className="w-4 h-4"
                      />
                    )}
                    <h2 className="text-base font-bold tracking-tight">
                      {group.accountName}
                    </h2>
                    <span
                      style={{
                        backgroundColor: "var(--surface)",
                        color: "var(--text-muted)",
                      }}
                      className="text-xs font-semibold px-2.5 py-0.5 rounded-full"
                    >
                      {group.apps.length} app
                      {group.apps.length === 1 ? "" : "s"}
                    </span>
                  </div>

                  {groupIssues > 0 ? (
                    <span
                      style={{
                        backgroundColor: "var(--sev-high-bg)",
                        color: "var(--sev-high-fg)",
                      }}
                      className="text-xs font-semibold px-2.5 py-0.5 rounded-full"
                    >
                      {groupIssues} open issue{groupIssues === 1 ? "" : "s"}
                    </span>
                  ) : (
                    <span
                      style={{
                        backgroundColor: "var(--sev-ok-bg)",
                        color: "var(--sev-ok-fg)",
                      }}
                      className="text-xs font-semibold px-2.5 py-0.5 rounded-full"
                    >
                      All Healthy
                    </span>
                  )}
                </button>

                {!collapsed && (
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
                    {group.apps.map((app) => {
                      const healthy = app.open_findings === 0;
                      const staging = isStagingApp(app);
                      const linkedWs = workspaces.find((ws) =>
                        app.workers.includes(ws.worker_name)
                      );
                      const hasDrift = linkedWs
                        ? driftWorkerNames.has(linkedWs.worker_name)
                        : false;

                      return (
                        <div
                          key={app.id}
                          className="bento-tile p-6 flex flex-col gap-4"
                        >
                          <div className="flex items-start justify-between gap-3">
                            <div className="min-w-0">
                              <div className="flex items-center gap-2 flex-wrap">
                                <h3 className="text-base font-bold truncate">
                                  {app.name}
                                </h3>
                                {staging && (
                                  <span
                                    style={{
                                      backgroundColor: "var(--sev-medium-bg)",
                                      color: "var(--sev-medium-fg)",
                                    }}
                                    className="text-[10px] uppercase tracking-wider px-2 py-0.5 rounded-full font-bold"
                                  >
                                    Staging
                                  </span>
                                )}
                                {app.kind === "standalone" && (
                                  <span
                                    style={{
                                      backgroundColor: "var(--surface-elevated)",
                                      color: "var(--text-muted)",
                                    }}
                                    className="text-[10px] uppercase tracking-wider px-2 py-0.5 rounded-full font-bold"
                                  >
                                    Unbound
                                  </span>
                                )}
                                {app.kind === "pages_app" && (
                                  <span
                                    style={{
                                      backgroundColor: "var(--sev-warning-bg)",
                                      color: "var(--sev-warning-fg)",
                                    }}
                                    className="inline-flex items-center gap-1 text-[10px] uppercase tracking-wider px-2 py-0.5 rounded-full font-bold"
                                  >
                                    <Layers className="w-3 h-3" />
                                    Pages
                                  </span>
                                )}
                                {linkedWs && (
                                  <span
                                    style={
                                      hasDrift
                                        ? {
                                            backgroundColor: "var(--sev-high-bg)",
                                            color: "var(--sev-high-fg)",
                                          }
                                        : {
                                            backgroundColor: "var(--accent-soft)",
                                            color: "var(--accent)",
                                          }
                                    }
                                    className="inline-flex items-center gap-1 text-[11px] font-semibold px-2 py-0.5 rounded-full"
                                  >
                                    <GitCompareArrows className="w-3 h-3" />
                                    {hasDrift ? "Wrangler Drift" : "Repo Linked"}
                                  </span>
                                )}
                              </div>
                            </div>

                            {healthy ? (
                              <span
                                style={{
                                  backgroundColor: "var(--sev-ok-bg)",
                                  color: "var(--sev-ok-fg)",
                                }}
                                className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold shrink-0"
                              >
                                <ShieldCheck className="w-3.5 h-3.5" />
                                Healthy
                              </span>
                            ) : (
                              <span
                                style={
                                  app.critical_findings > 0
                                    ? {
                                        backgroundColor:
                                          "var(--sev-critical-bg)",
                                        color: "var(--sev-critical-fg)",
                                      }
                                    : {
                                        backgroundColor: "var(--sev-high-bg)",
                                        color: "var(--sev-high-fg)",
                                      }
                                }
                                className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold shrink-0"
                              >
                                <ShieldAlert className="w-3.5 h-3.5" />
                                {app.open_findings} issue
                                {app.open_findings === 1 ? "" : "s"}
                              </span>
                            )}
                          </div>

                          {/* Structured Full-Width Resource Rows */}
                          <div className="space-y-2">
                            {app.workers.map((w) => (
                              <div
                                key={`w-${w}`}
                                className="bento-subtile px-3.5 py-2.5 flex items-center justify-between gap-3"
                              >
                                <div className="flex items-center gap-2.5 min-w-0">
                                  <div
                                    style={{
                                      backgroundColor: "var(--accent-soft)",
                                      color: "var(--accent)",
                                    }}
                                    className="w-7 h-7 rounded-xl flex items-center justify-center shrink-0"
                                  >
                                    <Cpu className="w-3.5 h-3.5" />
                                  </div>
                                  <div className="min-w-0">
                                    <div className="font-mono text-xs font-bold truncate">
                                      {w}
                                    </div>
                                    <div
                                      style={{ color: "var(--text-muted)" }}
                                      className="text-[11px]"
                                    >
                                      Worker
                                    </div>
                                  </div>
                                </div>

                                <div className="flex items-center gap-1.5 shrink-0">
                                  <button
                                    onClick={() =>
                                      onStartTail(app.account_id, w)
                                    }
                                    style={{
                                      backgroundColor: "var(--accent-soft)",
                                      color: "var(--accent)",
                                    }}
                                    className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl text-xs font-semibold cursor-pointer hover:brightness-110 transition-all"
                                    title="Stream live Worker logs"
                                  >
                                    <Radio className="w-3.5 h-3.5" />
                                    Tail
                                  </button>
                                  <button
                                    onClick={() =>
                                      onOpenDeployments(app.account_id, w)
                                    }
                                    style={{
                                      backgroundColor: "var(--surface-active)",
                                      color: "var(--text-primary)",
                                    }}
                                    className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl text-xs font-semibold cursor-pointer hover:brightness-110 transition-all"
                                    title="View deployments & rollback"
                                  >
                                    <History className="w-3.5 h-3.5" />
                                    Deploys
                                  </button>
                                </div>
                              </div>
                            ))}

                            {app.d1_databases.map((d) => (
                              <div
                                key={`d1-${d}`}
                                className="bento-subtile px-3.5 py-2.5 flex items-center justify-between gap-3"
                              >
                                <div className="flex items-center gap-2.5 min-w-0">
                                  <div
                                    style={{
                                      backgroundColor: "var(--sev-warning-bg)",
                                      color: "var(--sev-warning-fg)",
                                    }}
                                    className="w-7 h-7 rounded-xl flex items-center justify-center shrink-0"
                                  >
                                    <Database className="w-3.5 h-3.5" />
                                  </div>
                                  <div className="min-w-0">
                                    <div className="font-mono text-xs font-bold truncate">
                                      {d}
                                    </div>
                                    <div
                                      style={{ color: "var(--text-muted)" }}
                                      className="text-[11px]"
                                    >
                                      D1 Database
                                    </div>
                                  </div>
                                </div>

                                <button
                                  onClick={() =>
                                    onOpenExplorer({
                                      kind: "d1",
                                      accountId: app.account_id,
                                      name: d,
                                    })
                                  }
                                  style={{
                                    backgroundColor: "var(--sev-warning-bg)",
                                    color: "var(--sev-warning-fg)",
                                  }}
                                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer hover:brightness-110 transition-all shrink-0"
                                  title="Inspect schema, indexes & read-only SQL"
                                >
                                  <Search className="w-3.5 h-3.5" />
                                  Inspect
                                </button>
                              </div>
                            ))}

                            {app.r2_buckets.map((r) => (
                              <div
                                key={`r2-${r}`}
                                className="bento-subtile px-3.5 py-2.5 flex items-center justify-between gap-3"
                              >
                                <div className="flex items-center gap-2.5 min-w-0">
                                  <div
                                    style={{
                                      backgroundColor: "var(--sev-medium-bg)",
                                      color: "var(--sev-medium-fg)",
                                    }}
                                    className="w-7 h-7 rounded-xl flex items-center justify-center shrink-0"
                                  >
                                    <HardDrive className="w-3.5 h-3.5" />
                                  </div>
                                  <div className="min-w-0">
                                    <div className="font-mono text-xs font-bold truncate">
                                      {r}
                                    </div>
                                    <div
                                      style={{ color: "var(--text-muted)" }}
                                      className="text-[11px]"
                                    >
                                      R2 Bucket
                                    </div>
                                  </div>
                                </div>

                                <button
                                  onClick={() =>
                                    onOpenExplorer({
                                      kind: "r2",
                                      accountId: app.account_id,
                                      name: r,
                                    })
                                  }
                                  style={{
                                    backgroundColor: "var(--sev-medium-bg)",
                                    color: "var(--sev-medium-fg)",
                                  }}
                                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer hover:brightness-110 transition-all shrink-0"
                                  title="Browse R2 bucket objects"
                                >
                                  <Search className="w-3.5 h-3.5" />
                                  Browse
                                </button>
                              </div>
                            ))}

                            {app.kv_namespaces &&
                              app.kv_namespaces.map((kv) => (
                                <div
                                  key={`kv-${kv}`}
                                  className="bento-subtile px-3.5 py-2.5 flex items-center justify-between gap-3"
                                >
                                  <div className="flex items-center gap-2.5 min-w-0">
                                    <div
                                      style={{
                                        backgroundColor: "var(--accent-soft)",
                                        color: "var(--accent)",
                                      }}
                                      className="w-7 h-7 rounded-xl flex items-center justify-center shrink-0"
                                    >
                                      <KeyRound className="w-3.5 h-3.5" />
                                    </div>
                                    <div className="min-w-0">
                                      <div className="font-mono text-xs font-bold truncate">
                                        {kv}
                                      </div>
                                      <div
                                        style={{ color: "var(--text-muted)" }}
                                        className="text-[11px]"
                                      >
                                        KV Namespace
                                      </div>
                                    </div>
                                  </div>

                                  <button
                                    onClick={() =>
                                      onOpenExplorer({
                                        kind: "kv",
                                        accountId: app.account_id,
                                        name: kv,
                                      })
                                    }
                                    style={{
                                      backgroundColor: "var(--accent-soft)",
                                      color: "var(--accent)",
                                    }}
                                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer hover:brightness-110 transition-all shrink-0"
                                    title="Browse KV namespace keys & values"
                                  >
                                    <Search className="w-3.5 h-3.5" />
                                    Browse
                                  </button>
                                </div>
                              ))}
                          </div>

                          {/* Domains & Zones Footer */}
                          {(app.domains.length > 0 || app.zones.length > 0) && (
                            <div className="flex flex-wrap items-center gap-2 pt-1">
                              {app.domains.map((d) => (
                                <button
                                  key={d}
                                  onClick={() =>
                                    api.openExternalUrl(`https://${d}`)
                                  }
                                  style={{
                                    backgroundColor: "var(--sev-ok-bg)",
                                    color: "var(--sev-ok-fg)",
                                  }}
                                  className="inline-flex items-center gap-1.5 font-mono text-xs font-semibold px-2.5 py-1 rounded-xl cursor-pointer hover:brightness-110 transition-all"
                                  title={`Open https://${d}`}
                                >
                                  <Globe className="w-3 h-3" />
                                  {d}
                                  <ExternalLink className="w-2.5 h-2.5 opacity-75" />
                                </button>
                              ))}
                              {app.zones
                                .filter((z) => !app.domains.includes(z))
                                .map((z) => (
                                  <span
                                    key={z}
                                    style={{ color: "var(--text-muted)" }}
                                    className="font-mono text-xs px-2.5 py-1 rounded-xl bento-subtile"
                                  >
                                    Zone: {z}
                                  </span>
                                ))}
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                )}
              </section>
            );
          })}
        </div>
      )}
    </div>
  );
}
