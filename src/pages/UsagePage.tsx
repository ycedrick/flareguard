import { useMemo, useState } from "react";
import {
  Activity,
  ChevronRight,
  Cpu,
  Database,
  DollarSign,
  Download,
  Globe,
  HardDrive,
  History,
  Lightbulb,
  Search,
  ShieldAlert,
  TrendingUp,
  Wand2,
} from "lucide-react";
import { AuditDetailDrawer } from "../components/AuditDetailDrawer";
import { api } from "../lib/tauri";
import type {
  AccountCostForecast,
  AuditEventRecord,
  DailyUsagePoint,
  DnsSnapshotSummary,
  EndpointCheckRecord,
  PolicyConfig,
  RemediationHistoryRecord,
} from "../types/flareguard";

interface UsagePageProps {
  forecasts: AccountCostForecast[];
  auditEvents: AuditEventRecord[];
  remediationHistory: RemediationHistoryRecord[];
  endpointChecks: EndpointCheckRecord[];
  dnsSnapshots: DnsSnapshotSummary[];
  policy: PolicyConfig;
  onRefresh: () => void;
}

function formatCompact(n: number): string {
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

function formatBytes(bytes: number): string {
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(2)} GB`;
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} MB`;
  if (bytes >= 1_000) return `${(bytes / 1_000).toFixed(0)} KB`;
  return `${bytes} B`;
}

function DailyTrendChart({
  data,
  metric,
}: {
  data: DailyUsagePoint[];
  metric: "requests" | "d1";
}) {
  if (data.length === 0) {
    return (
      <div
        style={{ color: "var(--text-muted)" }}
        className="bento-subtile p-6 text-center text-xs"
      >
        No 7-day trend data available yet.
      </div>
    );
  }

  const values = data.map((d) =>
    metric === "requests" ? d.worker_requests : d.d1_rows_read
  );
  const maxVal = Math.max(...values, 1);

  return (
    <div className="bento-subtile p-4 space-y-3">
      <svg
        viewBox={`0 0 ${data.length * 64} 110`}
        className="w-full h-28 overflow-visible"
        role="img"
        aria-label="7-day usage trend"
      >
        {data.map((pt, i) => {
          const val = values[i];
          const barH = Math.max(6, (val / maxVal) * 76);
          const x = i * 64 + 12;
          const y = 84 - barH;
          const isPeak = val === maxVal && maxVal > 0;
          return (
            <g key={pt.date}>
              <rect
                x={x}
                y={y}
                width={40}
                height={barH}
                rx={10}
                fill={isPeak ? "var(--accent)" : "var(--accent-soft)"}
              />
              <text
                x={x + 20}
                y={y - 6}
                textAnchor="middle"
                fill="var(--text-secondary)"
                fontSize="9.5"
                fontWeight="600"
              >
                {formatCompact(val)}
              </text>
              <text
                x={x + 20}
                y={102}
                textAnchor="middle"
                fill="var(--text-muted)"
                fontSize="9.5"
              >
                {pt.date.slice(5)}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}

export function UsagePage({
  forecasts,
  auditEvents,
  remediationHistory,
  endpointChecks,
  dnsSnapshots,
  policy,
  onRefresh,
}: UsagePageProps) {
  const [bindMsg, setBindMsg] = useState<string | null>(null);
  const [trendMetric, setTrendMetric] = useState<"requests" | "d1">("requests");
  const [resourceTab, setResourceTab] = useState<"workers" | "d1" | "r2">(
    "workers"
  );
  const [auditSearch, setAuditSearch] = useState("");
  const [auditFilter, setAuditFilter] = useState<
    "all" | "sensitive" | "dns" | "worker" | "secret" | "ssl"
  >("all");
  const [selectedEvent, setSelectedEvent] = useState<AuditEventRecord | null>(
    null
  );
  const [switchingPlanId, setSwitchingPlanId] = useState<string | null>(null);

  const totalSpend = forecasts.reduce(
    (sum, f) => sum + f.projected_monthly_usd,
    0
  );
  const sensitiveAuditCount = auditEvents.filter((e) => e.is_sensitive).length;

  const handlePlanChange = async (
    accountId: string,
    nextPlan: "free" | "paid"
  ) => {
    setSwitchingPlanId(accountId);
    try {
      await api.setAccountPlanOverride(accountId, nextPlan);
      onRefresh();
    } finally {
      setSwitchingPlanId(null);
    }
  };

  const filteredAudit = useMemo(() => {
    const q = auditSearch.trim().toLowerCase();
    return auditEvents.filter((ev) => {
      if (auditFilter === "sensitive" && !ev.is_sensitive) return false;
      const hay = `${ev.action_type} ${ev.resource_type} ${ev.summary} ${ev.actor_email} ${ev.resource_name ?? ""}`.toLowerCase();
      if (auditFilter === "dns" && !hay.includes("dns")) return false;
      if (auditFilter === "worker" && !hay.includes("worker")) return false;
      if (auditFilter === "secret" && !hay.includes("secret") && !hay.includes("token"))
        return false;
      if (
        auditFilter === "ssl" &&
        !hay.includes("ssl") &&
        !hay.includes("waf") &&
        !hay.includes("firewall")
      )
        return false;
      if (q && !hay.includes(q)) return false;
      return true;
    });
  }, [auditEvents, auditFilter, auditSearch]);

  // Aggregate per-resource breakdowns across visible accounts
  const allWorkers = useMemo(
    () =>
      forecasts
        .flatMap((f) =>
          f.worker_breakdown.map((w) => ({ ...w, account: f.account_name }))
        )
        .sort((a, b) => b.requests_24h - a.requests_24h),
    [forecasts]
  );

  const allD1s = useMemo(
    () =>
      forecasts
        .flatMap((f) =>
          f.d1_breakdown.map((d) => ({ ...d, account: f.account_name }))
        )
        .sort((a, b) => b.rows_read_24h - a.rows_read_24h),
    [forecasts]
  );

  const allR2s = useMemo(
    () =>
      forecasts
        .flatMap((f) =>
          f.r2_breakdown.map((r) => ({ ...r, account: f.account_name }))
        )
        .sort((a, b) => b.storage_bytes - a.storage_bytes),
    [forecasts]
  );

  return (
    <div className="max-w-7xl mx-auto space-y-5">
      {/* Header Tile */}
      <div className="bento-tile p-6 flex items-center justify-between gap-4 flex-wrap">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">
            Cost Intelligence &amp; Deep Activity
          </h1>
          <p
            style={{ color: "var(--text-secondary)" }}
            className="text-sm mt-1"
          >
            Plan-aware quotas (Workers Free vs. Paid + Zone plans), itemized
            cost ledgers, per-resource usage, and 7-day audit forensics.
          </p>
        </div>

        <div className="flex items-center gap-3">
          <div className="bento-subtile px-4 py-2.5 flex items-center gap-2.5">
            <DollarSign
              style={{ color: "var(--accent)" }}
              className="w-5 h-5"
            />
            <div>
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-[11px] font-medium"
              >
                Projected Monthly
              </div>
              <div className="text-lg font-bold">
                ${totalSpend.toFixed(2)}/mo
              </div>
            </div>
          </div>
          <div className="bento-subtile px-4 py-2.5 flex items-center gap-2.5">
            <ShieldAlert
              style={{ color: "var(--sev-high-fg)" }}
              className="w-5 h-5"
            />
            <div>
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-[11px] font-medium"
              >
                Sensitive (7d)
              </div>
              <div className="text-lg font-bold">{sensitiveAuditCount}</div>
            </div>
          </div>
        </div>
      </div>

      {/* Per-Account Plan, Itemized Ledger & 7-Day Chart */}
      {forecasts.length === 0 ? (
        <div className="bento-tile p-10 text-center space-y-2">
          <TrendingUp
            style={{ color: "var(--text-muted)" }}
            className="w-10 h-10 mx-auto"
          />
          <div className="text-base font-semibold">No usage forecasts yet</div>
          <div style={{ color: "var(--text-muted)" }} className="text-sm">
            Run a scan with a connected account or Demo Mode to inspect account
            plans, itemized costs, and 7-day trends.
          </div>
        </div>
      ) : (
        <div className="space-y-5">
          {forecasts.map((f) => {
            const overBudget =
              !f.is_free_tier &&
              f.projected_monthly_usd > policy.thresholds.monthly_budget_usd;
            return (
              <div key={f.account_id} className="bento-tile p-6 space-y-5">
                {/* Account Plan Header */}
                <div className="flex items-start justify-between gap-4 flex-wrap">
                  <div className="space-y-1.5">
                    <div className="flex items-center gap-2.5 flex-wrap">
                      <h2 className="text-lg font-bold">{f.account_name}</h2>
                      <span
                        style={
                          f.is_free_tier
                            ? {
                                backgroundColor: "var(--sev-warning-bg)",
                                color: "var(--sev-warning-fg)",
                              }
                            : {
                                backgroundColor: "var(--accent-soft)",
                                color: "var(--accent)",
                              }
                        }
                        className="text-xs font-bold px-2.5 py-0.5 rounded-full uppercase"
                      >
                        Workers {f.plan.workers_plan}
                      </span>
                      <span
                        style={{ color: "var(--text-muted)" }}
                        className="text-xs"
                      >
                        ({f.plan.plan_source})
                      </span>
                    </div>

                    {/* Zone Plan Pills */}
                    {f.plan.zone_plans.length > 0 && (
                      <div className="flex items-center gap-1.5 flex-wrap">
                        {f.plan.zone_plans.map((zp) => (
                          <span
                            key={zp.zone_name}
                            className="bento-subtile px-2.5 py-0.5 text-xs font-mono"
                          >
                            {zp.zone_name}:{" "}
                            <strong>
                              {zp.plan_name.replace(" Website", "")}
                            </strong>
                            {zp.monthly_price_usd > 0 &&
                              ` ($${zp.monthly_price_usd}/mo)`}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>

                  {/* Plan Switcher + Total Spend */}
                  <div className="flex items-center gap-3 flex-wrap">
                    <div
                      style={{ backgroundColor: "var(--surface-elevated)" }}
                      className="p-1 rounded-2xl flex items-center gap-1"
                    >
                      {(["free", "paid"] as const).map((tier) => {
                        const active = f.plan.workers_plan === tier;
                        return (
                          <button
                            key={tier}
                            disabled={switchingPlanId === f.account_id}
                            onClick={() => handlePlanChange(f.account_id, tier)}
                            style={
                              active
                                ? {
                                    backgroundColor: "var(--surface)",
                                    color: "var(--text-primary)",
                                  }
                                : { color: "var(--text-secondary)" }
                            }
                            className="px-3 py-1 rounded-xl text-xs font-semibold capitalize cursor-pointer"
                          >
                            {tier === "free" ? "Free ($0)" : "Paid ($5)"}
                          </button>
                        );
                      })}
                    </div>

                    <span
                      style={
                        overBudget
                          ? {
                              backgroundColor: "var(--sev-high-bg)",
                              color: "var(--sev-high-fg)",
                            }
                          : {
                              backgroundColor: "var(--sev-ok-bg)",
                              color: "var(--sev-ok-fg)",
                            }
                      }
                      className="px-3.5 py-1.5 rounded-full text-sm font-bold"
                    >
                      ${f.projected_monthly_usd.toFixed(2)}/mo
                    </span>
                  </div>
                </div>

                {/* Actionable Knowledge Insights */}
                {f.insights.length > 0 && (
                  <div
                    style={{ backgroundColor: "var(--accent-soft)" }}
                    className="p-4 rounded-2xl space-y-1.5"
                  >
                    <div
                      style={{ color: "var(--accent)" }}
                      className="text-xs font-bold uppercase tracking-wider flex items-center gap-1.5"
                    >
                      <Lightbulb className="w-3.5 h-3.5" />
                      Cost &amp; Performance Insights
                    </div>
                    {f.insights.map((ins, idx) => (
                      <div key={idx} className="text-xs font-medium">
                        • {ins}
                      </div>
                    ))}
                  </div>
                )}

                {/* 12-Col Split: Itemized Cost Ledger + 7-Day Trend Chart */}
                <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
                  {/* Itemized Ledger */}
                  <div className="lg:col-span-7 space-y-2">
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-xs font-bold uppercase tracking-wider px-1"
                    >
                      Itemized Quota &amp; Cost Ledger
                    </div>
                    <div className="space-y-2">
                      {f.line_items.map((item) => {
                        const clamped = Math.min(
                          100,
                          Math.max(0, item.quota_pct)
                        );
                        const barColor =
                          item.quota_pct >= 100
                            ? "var(--sev-critical-fg)"
                            : item.quota_pct >= policy.thresholds.quota_warn_pct
                              ? "var(--sev-high-fg)"
                              : "var(--accent)";
                        return (
                          <div
                            key={item.label}
                            className="bento-subtile px-4 py-3 space-y-1.5"
                          >
                            <div className="flex items-center justify-between gap-2 text-xs">
                              <div className="flex items-center gap-2 min-w-0">
                                <span
                                  style={{
                                    backgroundColor: "var(--surface)",
                                    color: "var(--text-muted)",
                                  }}
                                  className="px-2 py-0.5 rounded-lg font-semibold text-[11px]"
                                >
                                  {item.category}
                                </span>
                                <span className="font-semibold truncate">
                                  {item.label}
                                </span>
                                {item.is_hard_limit && (
                                  <span
                                    style={{
                                      color: "var(--sev-high-fg)",
                                    }}
                                    className="text-[10px] font-bold uppercase"
                                  >
                                    Hard Cap
                                  </span>
                                )}
                              </div>
                              <div className="flex items-center gap-3 shrink-0 font-mono">
                                <span style={{ color: "var(--text-muted)" }}>
                                  {item.projected_label} / {item.included_label}
                                </span>
                                <span className="font-bold w-14 text-right">
                                  ${item.estimated_usd.toFixed(2)}
                                </span>
                              </div>
                            </div>
                            {item.quota_pct > 0 && item.category !== "Plan" && item.category !== "Zones" && (
                              <div
                                style={{ backgroundColor: "var(--surface)" }}
                                className="w-full h-1.5 rounded-full overflow-hidden"
                              >
                                <div
                                  style={{
                                    width: `${clamped}%`,
                                    backgroundColor: barColor,
                                  }}
                                  className="h-full rounded-full"
                                />
                              </div>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  </div>

                  {/* 7-Day Daily Burn-Rate Chart */}
                  <div className="lg:col-span-5 space-y-2">
                    <div className="flex items-center justify-between px-1">
                      <span
                        style={{ color: "var(--text-muted)" }}
                        className="text-xs font-bold uppercase tracking-wider"
                      >
                        7-Day Daily Burn Rate
                      </span>
                      <div
                        style={{ backgroundColor: "var(--surface-elevated)" }}
                        className="p-0.5 rounded-xl flex items-center gap-0.5"
                      >
                        {(
                          [
                            { id: "requests", label: "Workers" },
                            { id: "d1", label: "D1 Reads" },
                          ] as const
                        ).map((m) => (
                          <button
                            key={m.id}
                            onClick={() => setTrendMetric(m.id)}
                            style={
                              trendMetric === m.id
                                ? {
                                    backgroundColor: "var(--surface)",
                                    color: "var(--text-primary)",
                                  }
                                : { color: "var(--text-secondary)" }
                            }
                            className="px-2.5 py-1 rounded-lg text-[11px] font-semibold cursor-pointer"
                          >
                            {m.label}
                          </button>
                        ))}
                      </div>
                    </div>
                    <DailyTrendChart
                      data={f.daily_trend}
                      metric={trendMetric}
                    />
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Fine-Grained Per-Resource Breakdown Bento Tile */}
      <div className="bento-tile p-6 space-y-4">
        <div className="flex items-center justify-between gap-4 flex-wrap">
          <div>
            <h2 className="text-lg font-bold">Per-Resource Usage Breakdown</h2>
            <p
              style={{ color: "var(--text-muted)" }}
              className="text-xs mt-0.5"
            >
              Sorted by heaviest consumption so you immediately see which
              Worker, D1 database, or R2 bucket drives usage.
            </p>
          </div>

          <div
            style={{ backgroundColor: "var(--surface-elevated)" }}
            className="p-1 rounded-2xl flex items-center gap-1"
          >
            {(
              [
                { id: "workers", label: `Workers (${allWorkers.length})`, icon: Cpu },
                { id: "d1", label: `D1 (${allD1s.length})`, icon: Database },
                { id: "r2", label: `R2 (${allR2s.length})`, icon: HardDrive },
              ] as const
            ).map((tab) => {
              const Icon = tab.icon;
              const active = resourceTab === tab.id;
              return (
                <button
                  key={tab.id}
                  onClick={() => setResourceTab(tab.id)}
                  style={
                    active
                      ? {
                          backgroundColor: "var(--surface)",
                          color: "var(--text-primary)",
                        }
                      : { color: "var(--text-secondary)" }
                  }
                  className="px-3.5 py-1.5 rounded-xl text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                >
                  <Icon className="w-3.5 h-3.5" />
                  {tab.label}
                </button>
              );
            })}
          </div>
        </div>

        {resourceTab === "workers" && (
          <div className="space-y-2">
            {allWorkers.length === 0 ? (
              <div
                style={{ color: "var(--text-muted)" }}
                className="bento-subtile p-5 text-xs"
              >
                No per-Worker analytics data yet.
              </div>
            ) : (
              allWorkers.map((w) => {
                const errPct =
                  w.requests_24h > 0
                    ? (w.errors_24h / w.requests_24h) * 100
                    : 0;
                return (
                  <div
                    key={`${w.account}-${w.script_name}`}
                    className="bento-subtile px-4 py-3.5 flex items-center justify-between gap-4 flex-wrap"
                  >
                    <div>
                      <div className="font-mono text-sm font-bold">
                        {w.script_name}
                      </div>
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-xs"
                      >
                        {w.account}
                      </div>
                    </div>
                    <div className="flex items-center gap-5 text-xs font-mono">
                      <div>
                        <span style={{ color: "var(--text-muted)" }}>24h: </span>
                        <strong>{formatCompact(w.requests_24h)}</strong>
                      </div>
                      <div>
                        <span style={{ color: "var(--text-muted)" }}>7d: </span>
                        <strong>{formatCompact(w.requests_7d)}</strong>
                      </div>
                      <div
                        style={{
                          color:
                            errPct > 2
                              ? "var(--sev-critical-fg)"
                              : "var(--text-secondary)",
                        }}
                      >
                        Errors: <strong>{errPct.toFixed(2)}%</strong>
                      </div>
                      <div>
                        <span style={{ color: "var(--text-muted)" }}>p99 CPU: </span>
                        <strong>{w.cpu_p99_ms.toFixed(1)} ms</strong>
                      </div>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        )}

        {resourceTab === "d1" && (
          <div className="space-y-2">
            {allD1s.length === 0 ? (
              <div
                style={{ color: "var(--text-muted)" }}
                className="bento-subtile p-5 text-xs"
              >
                No per-D1 analytics data yet.
              </div>
            ) : (
              allD1s.map((d) => {
                const hotScan = d.avg_rows_per_query >= 2500;
                return (
                  <div
                    key={d.database_id}
                    className="bento-subtile px-4 py-3.5 flex items-center justify-between gap-4 flex-wrap"
                  >
                    <div className="flex items-center gap-2.5">
                      <div>
                        <div className="font-mono text-sm font-bold">
                          {d.database_name}
                        </div>
                        <div
                          style={{ color: "var(--text-muted)" }}
                          className="text-xs"
                        >
                          {d.account} • {formatBytes(d.storage_bytes)}
                        </div>
                      </div>
                      {hotScan && (
                        <span
                          style={{
                            backgroundColor: "var(--sev-high-bg)",
                            color: "var(--sev-high-fg)",
                          }}
                          className="text-[11px] font-bold px-2 py-0.5 rounded-full"
                        >
                          High Rows/Query
                        </span>
                      )}
                    </div>
                    <div className="flex items-center gap-5 text-xs font-mono">
                      <div>
                        <span style={{ color: "var(--text-muted)" }}>Read 24h: </span>
                        <strong>{formatCompact(d.rows_read_24h)}</strong>
                      </div>
                      <div>
                        <span style={{ color: "var(--text-muted)" }}>Written 24h: </span>
                        <strong>{formatCompact(d.rows_written_24h)}</strong>
                      </div>
                      <div>
                        <span style={{ color: "var(--text-muted)" }}>Avg/Query: </span>
                        <strong
                          style={{
                            color: hotScan
                              ? "var(--sev-high-fg)"
                              : "var(--text-primary)",
                          }}
                        >
                          {d.avg_rows_per_query.toFixed(0)} rows
                        </strong>
                      </div>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        )}

        {resourceTab === "r2" && (
          <div className="space-y-2">
            {allR2s.length === 0 ? (
              <div
                style={{ color: "var(--text-muted)" }}
                className="bento-subtile p-5 text-xs"
              >
                No R2 bucket metrics yet.
              </div>
            ) : (
              allR2s.map((r) => (
                <div
                  key={`${r.account}-${r.bucket_name}`}
                  className="bento-subtile px-4 py-3.5 flex items-center justify-between gap-4 flex-wrap"
                >
                  <div>
                    <div className="font-mono text-sm font-bold">
                      {r.bucket_name}
                    </div>
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-xs"
                    >
                      {r.account} • {formatCompact(r.object_count)} objects
                    </div>
                  </div>
                  <div className="flex items-center gap-5 text-xs font-mono">
                    <div>
                      <span style={{ color: "var(--text-muted)" }}>Storage: </span>
                      <strong>{formatBytes(r.storage_bytes)}</strong>
                    </div>
                    <div>
                      <span style={{ color: "var(--text-muted)" }}>Class A (24h): </span>
                      <strong>{formatCompact(r.class_a_ops_24h)}</strong>
                    </div>
                    <div>
                      <span style={{ color: "var(--text-muted)" }}>Class B (24h): </span>
                      <strong>{formatCompact(r.class_b_ops_24h)}</strong>
                    </div>
                  </div>
                </div>
              ))
            )}
          </div>
        )}
      </div>

      {/* Bottom 2-Column Bento Row: 7-Day Audit Forensics Explorer + Remediation History */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        {/* Audit Forensics Explorer */}
        <div className="lg:col-span-7 bento-tile p-6 space-y-4">
          <div className="flex items-center justify-between gap-3 flex-wrap">
            <div className="flex items-center gap-2.5 text-base font-bold">
              <Activity style={{ color: "var(--accent)" }} className="w-5 h-5" />
              7-Day Audit Forensics ({filteredAudit.length})
            </div>

            <div className="relative min-w-48">
              <Search
                style={{ color: "var(--text-muted)" }}
                className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2"
              />
              <input
                type="text"
                value={auditSearch}
                onChange={(e) => setAuditSearch(e.target.value)}
                placeholder="Search actor, resource…"
                className="w-full bento-input pl-8 pr-3 py-1.5 text-xs"
              />
            </div>
          </div>

          <div className="flex items-center gap-1.5 flex-wrap">
            {(
              [
                { id: "all", label: "All" },
                { id: "sensitive", label: "Sensitive" },
                { id: "dns", label: "DNS" },
                { id: "worker", label: "Workers" },
                { id: "secret", label: "Secrets" },
                { id: "ssl", label: "SSL / WAF" },
              ] as const
            ).map((pill) => {
              const active = auditFilter === pill.id;
              return (
                <button
                  key={pill.id}
                  onClick={() => setAuditFilter(pill.id)}
                  style={
                    active
                      ? {
                          backgroundColor: "var(--accent-soft)",
                          color: "var(--accent)",
                        }
                      : undefined
                  }
                  className={`px-3 py-1 rounded-xl text-xs font-semibold cursor-pointer ${
                    active ? "" : "bento-subtile bento-interactive"
                  }`}
                >
                  {pill.label}
                </button>
              );
            })}
          </div>

          {filteredAudit.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="bento-subtile p-5 text-sm"
            >
              No audit log events match this filter (live logs require{" "}
              <span className="font-mono text-xs">Audit Logs:Read</span>).
            </div>
          ) : (
            <div className="space-y-2 max-h-[26rem] overflow-y-auto pr-1">
              {filteredAudit.map((ev) => (
                <button
                  key={ev.id}
                  onClick={() => setSelectedEvent(ev)}
                  className="w-full text-left bento-subtile bento-interactive p-3.5 flex items-center justify-between gap-3 cursor-pointer"
                >
                  <div className="min-w-0 space-y-1">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span className="text-sm font-semibold truncate">
                        {ev.summary}
                      </span>
                      {ev.is_sensitive && (
                        <span
                          style={{
                            backgroundColor: "var(--sev-medium-bg)",
                            color: "var(--sev-medium-fg)",
                          }}
                          className="text-[10px] font-bold uppercase px-2 py-0.5 rounded-full shrink-0"
                        >
                          Sensitive
                        </span>
                      )}
                      {ev.interface && (
                        <span
                          style={{
                            backgroundColor: "var(--surface)",
                            color: "var(--text-muted)",
                          }}
                          className="text-[10px] font-mono px-1.5 py-0.5 rounded shrink-0"
                        >
                          {ev.interface}
                        </span>
                      )}
                    </div>
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-xs flex items-center gap-2 flex-wrap"
                    >
                      <span>{ev.account_name}</span>
                      <span>•</span>
                      <span className="font-mono">{ev.actor_email}</span>
                      {ev.actor_ip && (
                        <>
                          <span>•</span>
                          <span className="font-mono">{ev.actor_ip}</span>
                        </>
                      )}
                      <span>•</span>
                      <span>
                        {ev.occurred_at
                          ? new Date(ev.occurred_at).toLocaleString()
                          : ""}
                      </span>
                    </div>
                  </div>
                  <ChevronRight
                    style={{ color: "var(--text-muted)" }}
                    className="w-4 h-4 shrink-0"
                  />
                </button>
              ))}
            </div>
          )}
        </div>

        {/* 1-Click Remediation History */}
        <div className="lg:col-span-5 bento-tile p-6 space-y-4">
          <div className="flex items-center gap-2.5 text-base font-bold">
            <History style={{ color: "var(--accent)" }} className="w-5 h-5" />
            1-Click Remediation Log ({remediationHistory.length})
          </div>
          {remediationHistory.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="bento-subtile p-5 text-sm flex items-center gap-2.5"
            >
              <Wand2 className="w-4 h-4 shrink-0" />
              No 1-click remediations applied yet. Open any supported finding in
              the Action Inbox to preview a dry-run diff.
            </div>
          ) : (
            <div className="space-y-2.5 max-h-[26rem] overflow-y-auto pr-1">
              {remediationHistory.map((item) => (
                <div key={item.id} className="bento-subtile p-3.5 space-y-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm font-semibold">
                      {item.action_summary}
                    </span>
                    <span
                      style={
                        item.status === "failed"
                          ? {
                              backgroundColor: "var(--sev-critical-bg)",
                              color: "var(--sev-critical-fg)",
                            }
                          : {
                              backgroundColor: "var(--sev-ok-bg)",
                              color: "var(--sev-ok-fg)",
                            }
                      }
                      className="text-[11px] font-semibold px-2 py-0.5 rounded-full uppercase shrink-0"
                    >
                      {item.status}
                    </span>
                  </div>
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs flex items-center gap-2 flex-wrap"
                  >
                    <span className="font-mono">{item.rule_id}</span>
                    <span>•</span>
                    <span>{item.resource_name}</span>
                    <span>•</span>
                    <span>{new Date(item.applied_at).toLocaleString()}</span>
                  </div>
                  {item.error_message && (
                    <div
                      style={{ color: "var(--sev-critical-fg)" }}
                      className="text-xs pt-1"
                    >
                      {item.error_message}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* v3.5 Operations Row: Live Endpoint Uptime + DNS Snapshots & BIND Backups */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        <div className="lg:col-span-6 bento-tile p-6 space-y-4">
          <div className="flex items-center gap-2.5 text-base font-bold">
            <Globe style={{ color: "var(--accent)" }} className="w-5 h-5" />
            Live Endpoint Uptime ({endpointChecks.length})
          </div>
          {endpointChecks.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="bento-subtile p-5 text-xs"
            >
              No custom domain endpoints probed yet. Run a scan to check live
              HTTP status and TTFB latency.
            </div>
          ) : (
            <div className="space-y-2">
              {endpointChecks.map((ep) => (
                <div
                  key={ep.domain}
                  className="bento-subtile px-4 py-3 flex items-center justify-between gap-3"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <span
                      style={{
                        backgroundColor: ep.ok
                          ? "var(--sev-ok-fg)"
                          : "var(--sev-critical-fg)",
                      }}
                      className="w-2.5 h-2.5 rounded-full shrink-0"
                    />
                    <div className="min-w-0">
                      <div className="font-mono text-xs font-bold truncate">
                        {ep.domain}
                      </div>
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-[11px] truncate"
                      >
                        {ep.error_message ?? ep.account_name}
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-2 font-mono text-xs shrink-0">
                    <span
                      style={
                        ep.ok
                          ? {
                              backgroundColor: "var(--sev-ok-bg)",
                              color: "var(--sev-ok-fg)",
                            }
                          : {
                              backgroundColor: "var(--sev-critical-bg)",
                              color: "var(--sev-critical-fg)",
                            }
                      }
                      className="px-2 py-0.5 rounded-full font-bold"
                    >
                      {ep.status_code ?? "ERR"}
                    </span>
                    <span style={{ color: "var(--text-muted)" }}>
                      {ep.latency_ms}ms
                    </span>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>

        <div className="lg:col-span-6 bento-tile p-6 space-y-4">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2.5 text-base font-bold">
              <Download style={{ color: "var(--accent)" }} className="w-5 h-5" />
              DNS Snapshots &amp; BIND Backups ({dnsSnapshots.length})
            </div>
          </div>

          {bindMsg && (
            <div
              style={{
                backgroundColor: "var(--sev-ok-bg)",
                color: "var(--sev-ok-fg)",
              }}
              className="px-3.5 py-2.5 rounded-2xl text-xs font-semibold break-all"
            >
              {bindMsg}
            </div>
          )}

          {dnsSnapshots.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="bento-subtile p-5 text-xs"
            >
              No Zone DNS snapshots captured yet.
            </div>
          ) : (
            <div className="space-y-2.5">
              {dnsSnapshots.map((snap) => (
                <div
                  key={snap.zone_id}
                  className="bento-subtile px-4 py-3.5 space-y-2"
                >
                  <div className="flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <div className="font-mono text-sm font-bold truncate">
                        {snap.zone_name}
                      </div>
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-[11px]"
                      >
                        {snap.record_count} record(s) • {snap.snapshot_count}{" "}
                        snapshot(s)
                      </div>
                    </div>
                    <button
                      onClick={async () => {
                        setBindMsg(null);
                        const dest = await api.pickSaveBindPath(snap.zone_name);
                        if (!dest) return;
                        await api.exportDnsBind(snap.zone_id, dest);
                        setBindMsg(`Exported BIND backup to ${dest}`);
                      }}
                      style={{ backgroundColor: "var(--surface)" }}
                      className="px-3 py-1.5 rounded-xl text-xs font-semibold bento-interactive flex items-center gap-1.5 cursor-pointer shrink-0"
                    >
                      <Download className="w-3.5 h-3.5" />
                      Export BIND
                    </button>
                  </div>

                  {snap.recent_diff.length > 0 && (
                    <div className="space-y-1 pt-1 font-mono text-[11px]">
                      {snap.recent_diff.slice(0, 3).map((d, idx) => (
                        <div
                          key={idx}
                          style={{
                            color:
                              d.change_type === "removed"
                                ? "var(--sev-critical-fg)"
                                : d.change_type === "added"
                                  ? "var(--sev-ok-fg)"
                                  : "var(--sev-medium-fg)",
                          }}
                        >
                          {d.summary}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      <AuditDetailDrawer
        event={selectedEvent}
        onClose={() => setSelectedEvent(null)}
      />
    </div>
  );
}
