import { useMemo, useState } from "react";
import {
  Activity,
  AlertOctagon,
  AlertTriangle,
  CheckCircle2,
  ChevronRight,
  Copy,
  Download,
  FileJson,
  FileText,
  Search,
  ShieldAlert,
  Sparkles,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import type {
  DashboardSummary,
  FindingRecord,
  PostureSnapshot,
  Severity,
} from "../types/flareguard";
import { FindingDetailDrawer } from "../components/FindingDetailDrawer";
import { SeverityBadge } from "../components/SeverityBadge";

interface InboxPageProps {
  findings: FindingRecord[];
  summary: DashboardSummary | null;
  postureHistory: PostureSnapshot[];
  selectedAccountId: string | null;
  includeTriaged: boolean;
  onToggleIncludeTriaged: (v: boolean) => void;
  onRefresh: () => void;
  onEnableDemo: () => void;
  onGoToAccounts: () => void;
}

export function InboxPage({
  findings,
  summary,
  postureHistory,
  selectedAccountId,
  includeTriaged,
  onToggleIncludeTriaged,
  onRefresh,
  onEnableDemo,
  onGoToAccounts,
}: InboxPageProps) {
  const [severityFilter, setSeverityFilter] = useState<Severity | "all">("all");
  const [categoryFilter, setCategoryFilter] = useState<
    "all" | "security" | "runtime" | "drift"
  >("all");
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState<FindingRecord | null>(null);
  const [exportOpen, setExportOpen] = useState(false);
  const [exportFormat, setExportFormat] = useState<"markdown" | "json">("markdown");
  const [exportStatus, setExportStatus] = useState<string | null>(null);

  const handleExportSave = async () => {
    setExportStatus(null);
    try {
      const dest = await api.pickSaveReportPath(exportFormat);
      if (!dest) return;
      await api.exportReport(selectedAccountId, exportFormat, dest);
      setExportStatus(`Saved report to ${dest}`);
    } catch (e) {
      setExportStatus(`Export failed: ${String(e)}`);
    }
  };

  const handleExportCopy = async () => {
    setExportStatus(null);
    try {
      const content = await api.exportReport(selectedAccountId, exportFormat, null);
      await navigator.clipboard.writeText(content);
      setExportStatus("Copied full report to clipboard!");
    } catch (e) {
      setExportStatus(`Copy failed: ${String(e)}`);
    }
  };

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return findings.filter((f) => {
      if (severityFilter !== "all" && f.severity !== severityFilter)
        return false;
      if (categoryFilter !== "all" && f.category !== categoryFilter)
        return false;
      if (q) {
        const hay =
          `${f.rule_id} ${f.title} ${f.account_name} ${f.app_name ?? ""} ${f.resource_name}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [findings, severityFilter, categoryFilter, search]);

  const noAccountsYet = (summary?.total_accounts ?? 0) === 0;
  const urgentCount = (summary?.critical ?? 0) + (summary?.high ?? 0);
  const allClear = urgentCount === 0 && (summary?.medium ?? 0) === 0;

  return (
    <div className="max-w-7xl mx-auto space-y-5">
      {/* Onboarding Empty State */}
      {noAccountsYet ? (
        <div className="bento-tile p-12 text-center space-y-5">
          <div
            style={{
              backgroundColor: "var(--accent-soft)",
              color: "var(--accent)",
            }}
            className="w-16 h-16 rounded-3xl flex items-center justify-center mx-auto"
          >
            <ShieldAlert className="w-8 h-8" />
          </div>
          <div className="space-y-2 max-w-lg mx-auto">
            <h1 className="text-2xl font-bold tracking-tight">
              Connect your Cloudflare accounts
            </h1>
            <p
              style={{ color: "var(--text-secondary)" }}
              className="text-sm leading-relaxed"
            >
              Add a read-only Cloudflare API token (stored exclusively in your
              OS Keychain) or explore realistic multi-account apps and security
              alerts right away in Demo Mode.
            </p>
          </div>
          <div className="flex items-center justify-center gap-3 pt-2">
            <button
              onClick={onGoToAccounts}
              className="px-5 py-3 text-sm font-semibold bento-btn-primary cursor-pointer"
            >
              Connect API Token
            </button>
            <button
              onClick={onEnableDemo}
              className="px-5 py-3 text-sm font-semibold bento-btn-tonal flex items-center gap-2 cursor-pointer"
            >
              <Sparkles
                style={{ color: "var(--accent)" }}
                className="w-4 h-4"
              />
              Try Demo Mode
            </button>
          </div>
        </div>
      ) : (
        <>
          {/* Top 12-Column Bento Overview Grid */}
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
            {/* Security Posture Hero Tile with 0-100 Score Ring & Trend Sparkline */}
            <div className="lg:col-span-5 bento-tile p-6 flex flex-col justify-between gap-5">
              <div className="flex items-start justify-between gap-4">
                <div className="space-y-1.5">
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs font-bold uppercase tracking-wider"
                  >
                    Security Posture Score
                  </div>
                  <h1 className="text-2xl font-bold tracking-tight">
                    {allClear
                      ? "All Systems Healthy"
                      : urgentCount > 0
                        ? `${urgentCount} Urgent Action${urgentCount === 1 ? "" : "s"}`
                        : "Minor Items to Review"}
                  </h1>
                  <p
                    style={{ color: "var(--text-secondary)" }}
                    className="text-sm"
                  >
                    Monitoring {summary?.total_accounts ?? 0} account
                    {summary?.total_accounts === 1 ? "" : "s"} and{" "}
                    {summary?.total_apps ?? 0} grouped app
                    {summary?.total_apps === 1 ? "" : "s"}.
                  </p>
                </div>

                {/* 0-100 Score Ring */}
                {(() => {
                  const score = summary?.posture_score ?? 100;
                  const grade = summary?.posture_grade ?? "A+";
                  const radius = 26;
                  const circ = 2 * Math.PI * radius;
                  const dash = circ - (score / 100) * circ;
                  const ringColor =
                    score >= 85
                      ? "var(--sev-ok-fg)"
                      : score >= 65
                        ? "var(--sev-medium-fg)"
                        : "var(--sev-critical-fg)";
                  return (
                    <div className="relative w-16 h-16 shrink-0 flex items-center justify-center">
                      <svg className="w-16 h-16 -rotate-90" viewBox="0 0 64 64">
                        <circle
                          cx="32"
                          cy="32"
                          r={radius}
                          fill="none"
                          stroke="var(--surface-elevated)"
                          strokeWidth="6"
                        />
                        <circle
                          cx="32"
                          cy="32"
                          r={radius}
                          fill="none"
                          stroke={ringColor}
                          strokeWidth="6"
                          strokeLinecap="round"
                          strokeDasharray={circ}
                          strokeDashoffset={dash}
                        />
                      </svg>
                      <div className="absolute inset-0 flex flex-col items-center justify-center">
                        <span className="text-sm font-extrabold leading-none">
                          {score}
                        </span>
                        <span
                          style={{ color: ringColor }}
                          className="text-[10px] font-bold mt-0.5"
                        >
                          {grade}
                        </span>
                      </div>
                    </div>
                  );
                })()}
              </div>

              {/* Posture History Sparkline */}
              {postureHistory.length >= 2 && (
                <div className="bento-subtile px-4 py-3 space-y-1.5">
                  <div className="flex items-center justify-between text-[11px]">
                    <span
                      style={{ color: "var(--text-muted)" }}
                      className="font-semibold"
                    >
                      Posture Trend ({postureHistory.length}d)
                    </span>
                    <span
                      style={{ color: "var(--accent)" }}
                      className="font-mono font-bold"
                    >
                      {postureHistory[0].score} →{" "}
                      {postureHistory[postureHistory.length - 1].score}
                    </span>
                  </div>
                  <svg viewBox="0 0 240 36" className="w-full h-9 overflow-visible">
                    <polyline
                      fill="none"
                      stroke="var(--accent)"
                      strokeWidth="2.5"
                      strokeLinecap="round"
                      strokeLinejoin="round"
                      points={postureHistory
                        .map((pt, i) => {
                          const x =
                            (i / Math.max(1, postureHistory.length - 1)) * 236 +
                            2;
                          const y = 32 - (pt.score / 100) * 28;
                          return `${x.toFixed(1)},${y.toFixed(1)}`;
                        })
                        .join(" ")}
                    />
                  </svg>
                </div>
              )}

              <div className="grid grid-cols-2 gap-3">
                <div className="bento-subtile p-3.5">
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs font-medium"
                  >
                    Active Issues
                  </div>
                  <div className="text-2xl font-bold mt-0.5">
                    {(summary?.critical ?? 0) +
                      (summary?.high ?? 0) +
                      (summary?.medium ?? 0) +
                      (summary?.warning ?? 0)}
                  </div>
                </div>
                <div className="bento-subtile p-3.5">
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs font-medium"
                  >
                    Snoozed / Ignored
                  </div>
                  <div className="text-2xl font-bold mt-0.5">
                    {summary?.snoozed_or_ignored ?? 0}
                  </div>
                </div>
              </div>
            </div>

            {/* 2x2 Severity Bento Tiles */}
            <div className="lg:col-span-7 grid grid-cols-2 gap-4">
              {(
                [
                  {
                    key: "critical" as const,
                    label: "Critical",
                    value: summary?.critical ?? 0,
                    bg: "var(--sev-critical-bg)",
                    fg: "var(--sev-critical-fg)",
                    icon: AlertOctagon,
                    hint: "Immediate exposure or outage",
                  },
                  {
                    key: "high" as const,
                    label: "High",
                    value: summary?.high ?? 0,
                    bg: "var(--sev-high-bg)",
                    fg: "var(--sev-high-fg)",
                    icon: ShieldAlert,
                    hint: "TLS, HTTPS, secrets, tokens",
                  },
                  {
                    key: "medium" as const,
                    label: "Medium",
                    value: summary?.medium ?? 0,
                    bg: "var(--sev-medium-bg)",
                    fg: "var(--sev-medium-fg)",
                    icon: AlertTriangle,
                    hint: "DNSSEC & origin hygiene",
                  },
                  {
                    key: "warning" as const,
                    label: "Runtime Warning",
                    value: summary?.warning ?? 0,
                    bg: "var(--sev-warning-bg)",
                    fg: "var(--sev-warning-fg)",
                    icon: Activity,
                    hint: "Quota & D1 read spikes",
                  },
                ] as const
              ).map((tile) => {
                const Icon = tile.icon;
                const active = severityFilter === tile.key;
                return (
                  <button
                    key={tile.key}
                    onClick={() =>
                      setSeverityFilter(active ? "all" : tile.key)
                    }
                    style={
                      active
                        ? { boxShadow: `inset 0 0 0 2px ${tile.fg}` }
                        : undefined
                    }
                    className="bento-tile bento-interactive p-5 text-left flex flex-col justify-between gap-4 cursor-pointer"
                  >
                    <div className="flex items-center justify-between w-full">
                      <span
                        style={{ color: "var(--text-secondary)" }}
                        className="text-sm font-semibold"
                      >
                        {tile.label}
                      </span>
                      <div
                        style={{ backgroundColor: tile.bg, color: tile.fg }}
                        className="w-9 h-9 rounded-xl flex items-center justify-center"
                      >
                        <Icon className="w-4 h-4" />
                      </div>
                    </div>
                    <div>
                      <div
                        style={{ color: tile.fg }}
                        className="text-3xl font-bold tracking-tight"
                      >
                        {tile.value}
                      </div>
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-xs mt-1"
                      >
                        {tile.hint}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Action Inbox Bento Tile */}
          <div className="bento-tile p-6 space-y-5">
            <div className="flex items-center justify-between gap-4 flex-wrap">
              <div>
                <h2 className="text-lg font-bold tracking-tight">
                  Action Inbox
                </h2>
                <p
                  style={{ color: "var(--text-muted)" }}
                  className="text-xs mt-0.5"
                >
                  Click any finding for remediation steps, Cloudflare dashboard
                  deep-links, or snooze/ignore controls.
                </p>
              </div>

              <div className="flex items-center gap-2.5 flex-wrap">
                <div className="relative min-w-64">
                  <Search
                    style={{ color: "var(--text-muted)" }}
                    className="w-4 h-4 absolute left-3.5 top-1/2 -translate-y-1/2"
                  />
                  <input
                    type="text"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Search rules, apps, resources…"
                    className="w-full bento-input pl-10 pr-4 py-2 text-sm"
                  />
                </div>

                {/* Category Pill Segmented Control */}
                <div
                  style={{ backgroundColor: "var(--surface-elevated)" }}
                  className="p-1 rounded-2xl flex items-center gap-1"
                >
                  {(
                    [
                      { id: "all", label: "All" },
                      { id: "security", label: "Security" },
                      { id: "runtime", label: "Runtime" },
                      { id: "drift", label: "Drift" },
                    ] as const
                  ).map((cat) => {
                    const isActive = categoryFilter === cat.id;
                    return (
                      <button
                        key={cat.id}
                        onClick={() => setCategoryFilter(cat.id)}
                        style={
                          isActive
                            ? {
                                backgroundColor: "var(--surface)",
                                color: "var(--text-primary)",
                              }
                            : { color: "var(--text-secondary)" }
                        }
                        className="px-3 py-1.5 rounded-xl text-xs font-semibold transition-colors cursor-pointer"
                      >
                        {cat.label}
                      </button>
                    );
                  })}
                </div>

                <label
                  style={{ color: "var(--text-secondary)" }}
                  className="flex items-center gap-2 text-xs font-medium px-3 py-2 rounded-xl bento-subtile cursor-pointer select-none"
                >
                  <input
                    type="checkbox"
                    checked={includeTriaged}
                    onChange={(e) => onToggleIncludeTriaged(e.target.checked)}
                    style={{ accentColor: "var(--accent)" }}
                    className="rounded"
                  />
                  Show Snoozed / Ignored
                </label>

                <button
                  onClick={() => {
                    setExportStatus(null);
                    setExportOpen(true);
                  }}
                  className="flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bento-btn-tonal cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5" />
                  Export Report
                </button>
              </div>
            </div>

            {filtered.length === 0 ? (
              <div className="bento-subtile p-12 text-center space-y-2">
                <CheckCircle2
                  style={{ color: "var(--sev-ok-fg)" }}
                  className="w-10 h-10 mx-auto"
                />
                <div className="text-base font-semibold">
                  All clear for this filter
                </div>
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="text-sm"
                >
                  No active issues match your current account and filter
                  selection.
                </div>
              </div>
            ) : (
              <div className="space-y-2">
                {filtered.map((f) => (
                  <button
                    key={f.fingerprint}
                    onClick={() => setSelected(f)}
                    className={`w-full text-left px-4 py-4 rounded-2xl bento-subtile bento-interactive flex items-center justify-between gap-4 cursor-pointer ${
                      f.triage_status ? "opacity-55" : ""
                    }`}
                  >
                    <div className="min-w-0 space-y-1.5">
                      <div className="flex items-center gap-2.5 flex-wrap">
                        <SeverityBadge severity={f.severity} />
                        <span
                          style={{ color: "var(--text-muted)" }}
                          className="font-mono text-xs font-semibold"
                        >
                          {f.rule_id}
                        </span>
                        <span className="text-sm font-semibold truncate">
                          {f.title}
                        </span>
                        {f.triage_status && (
                          <span
                            style={{
                              backgroundColor: "var(--surface)",
                              color: "var(--text-muted)",
                            }}
                            className="text-[11px] uppercase tracking-wider px-2 py-0.5 rounded-full font-semibold"
                          >
                            {f.triage_status}
                          </span>
                        )}
                      </div>
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="flex items-center gap-2 text-xs flex-wrap"
                      >
                        <span className="font-medium">{f.account_name}</span>
                        <span>•</span>
                        <span style={{ color: "var(--text-secondary)" }}>
                          {f.app_name ?? "Account-level"}
                        </span>
                        <span>•</span>
                        <span className="font-mono">{f.resource_name}</span>
                      </div>
                    </div>
                    <ChevronRight
                      style={{ color: "var(--text-muted)" }}
                      className="w-5 h-5 shrink-0"
                    />
                  </button>
                ))}
              </div>
            )}
          </div>
        </>
      )}

      <FindingDetailDrawer
        finding={selected}
        onClose={() => setSelected(null)}
        onUpdated={onRefresh}
      />

      {/* Export Report Bento Modal */}
      {exportOpen && (
        <div
          style={{ backgroundColor: "var(--drawer-backdrop)" }}
          className="fixed inset-0 z-50 flex items-center justify-center p-4 backdrop-blur-xs"
          onClick={(e) => {
            if (e.target === e.currentTarget) setExportOpen(false);
          }}
        >
          <div className="w-full max-w-md bento-tile p-6 space-y-5">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="text-lg font-bold">Export Posture Report</h2>
                <p
                  style={{ color: "var(--text-secondary)" }}
                  className="text-xs mt-0.5"
                >
                  Includes executive summary, app inventory, active findings,
                  and triage notes for your current account scope.
                </p>
              </div>
              <button
                onClick={() => setExportOpen(false)}
                className="p-2 rounded-xl bento-btn-tonal cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-2 gap-3">
              {(
                [
                  {
                    id: "markdown" as const,
                    label: "Markdown (.md)",
                    desc: "Human-readable report",
                    icon: FileText,
                  },
                  {
                    id: "json" as const,
                    label: "JSON (.json)",
                    desc: "Structured snapshot",
                    icon: FileJson,
                  },
                ] as const
              ).map((fmt) => {
                const Icon = fmt.icon;
                const active = exportFormat === fmt.id;
                return (
                  <button
                    key={fmt.id}
                    onClick={() => setExportFormat(fmt.id)}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--accent-soft)",
                            color: "var(--accent)",
                            boxShadow: "inset 0 0 0 2px var(--accent)",
                          }
                        : undefined
                    }
                    className={`p-4 rounded-2xl text-left space-y-1.5 cursor-pointer ${
                      active ? "" : "bento-subtile bento-interactive"
                    }`}
                  >
                    <Icon className="w-5 h-5" />
                    <div className="text-sm font-bold">{fmt.label}</div>
                    <div
                      style={{
                        color: active ? "var(--accent)" : "var(--text-muted)",
                      }}
                      className="text-xs opacity-90"
                    >
                      {fmt.desc}
                    </div>
                  </button>
                );
              })}
            </div>

            {exportStatus && (
              <div className="bento-subtile p-3.5 text-xs font-medium break-all">
                {exportStatus}
              </div>
            )}

            <div className="flex items-center gap-2.5 pt-1">
              <button
                onClick={handleExportCopy}
                className="flex-1 flex items-center justify-center gap-2 px-4 py-2.5 text-sm font-semibold bento-btn-tonal cursor-pointer"
              >
                <Copy className="w-4 h-4" />
                Copy
              </button>
              <button
                onClick={handleExportSave}
                className="flex-1 flex items-center justify-center gap-2 px-4 py-2.5 text-sm font-semibold bento-btn-primary cursor-pointer"
              >
                <Download className="w-4 h-4" />
                Save File…
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
