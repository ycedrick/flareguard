import { useMemo, useState } from "react";
import {
  Clock,
  ExternalLink,
  Gauge,
  Lock,
  LockOpen,
  RefreshCw,
  ScrollText,
  Search,
  Sparkles,
  X,
  Zap,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { AiGatewayInfo, AiGatewayLogEntry } from "../types/flareguard";

interface AiGatewayPageProps {
  gateways: AiGatewayInfo[];
}

function formatNum(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return n.toLocaleString();
}

export function AiGatewayPage({ gateways }: AiGatewayPageProps) {
  const [inspecting, setInspecting] = useState<AiGatewayInfo | null>(null);
  const [logs, setLogs] = useState<AiGatewayLogEntry[]>([]);
  const [loadingLogs, setLoadingLogs] = useState(false);
  const [logsError, setLogsError] = useState<string | null>(null);
  const [logFilter, setLogFilter] = useState<"all" | "cached" | "errors">("all");
  const [logSearch, setLogSearch] = useState("");

  const totals = useMemo(() => {
    const reqs = gateways.reduce((s, g) => s + g.requests_24h, 0);
    const cached = gateways.reduce((s, g) => s + g.cached_requests_24h, 0);
    const cost = gateways.reduce((s, g) => s + g.estimated_cost_usd, 0);
    const savings = gateways.reduce((s, g) => s + g.estimated_savings_usd, 0);
    const cacheRate = reqs > 0 ? (cached / reqs) * 100 : 0;
    return { reqs, cached, cost, savings, cacheRate };
  }, [gateways]);

  const openLogs = async (gw: AiGatewayInfo) => {
    setInspecting(gw);
    setLogs([]);
    setLogsError(null);
    setLogFilter("all");
    setLogSearch("");
    setLoadingLogs(true);
    try {
      const res = await api.listAiGatewayLogs(gw.account_id, gw.id);
      setLogs(res);
    } catch (e) {
      setLogsError(String(e));
    } finally {
      setLoadingLogs(false);
    }
  };

  const filteredLogs = useMemo(() => {
    const q = logSearch.trim().toLowerCase();
    return logs.filter((l) => {
      if (logFilter === "cached" && !l.cached) return false;
      if (logFilter === "errors" && l.status_code < 400) return false;
      if (
        q &&
        !l.model.toLowerCase().includes(q) &&
        !l.provider.toLowerCase().includes(q) &&
        !l.path.toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [logs, logFilter, logSearch]);

  return (
    <div className="max-w-7xl mx-auto space-y-5">
      {/* Header */}
      <div className="bento-tile p-6 flex items-center justify-between gap-4 flex-wrap">
        <div>
          <h1 className="text-2xl font-bold tracking-tight flex items-center gap-2.5">
            <Sparkles style={{ color: "var(--accent)" }} className="w-6 h-6" />
            AI Gateway
          </h1>
          <p
            style={{ color: "var(--text-secondary)" }}
            className="text-sm mt-1"
          >
            Monitor Cloudflare AI Gateways, provider spend, cache savings,
            authentication/rate-limit guardrails, and recent LLM request logs.
          </p>
        </div>
        <span
          style={{
            backgroundColor: "var(--surface-elevated)",
            color: "var(--text-secondary)",
          }}
          className="text-xs font-semibold px-3 py-1.5 rounded-xl"
        >
          {gateways.length} gateway(s)
        </span>
      </div>

      {/* KPI Row */}
      <div className="grid grid-cols-2 lg:grid-cols-4 gap-4">
        <div className="bento-tile p-5 space-y-1">
          <div
            style={{ color: "var(--text-muted)" }}
            className="text-xs font-semibold uppercase tracking-wider"
          >
            Recent Requests
          </div>
          <div className="text-2xl font-bold font-mono">
            {formatNum(totals.reqs)}
          </div>
          <div style={{ color: "var(--text-muted)" }} className="text-xs">
            Across {gateways.length} gateway(s)
          </div>
        </div>

        <div className="bento-tile p-5 space-y-1">
          <div
            style={{ color: "var(--text-muted)" }}
            className="text-xs font-semibold uppercase tracking-wider"
          >
            Cache Hit Rate
          </div>
          <div
            style={{ color: "var(--sev-ok-fg)" }}
            className="text-2xl font-bold font-mono"
          >
            {totals.cacheRate.toFixed(1)}%
          </div>
          <div style={{ color: "var(--text-muted)" }} className="text-xs">
            {formatNum(totals.cached)} cached responses
          </div>
        </div>

        <div className="bento-tile p-5 space-y-1">
          <div
            style={{ color: "var(--text-muted)" }}
            className="text-xs font-semibold uppercase tracking-wider"
          >
            Est. LLM Spend
          </div>
          <div className="text-2xl font-bold font-mono">
            ${totals.cost.toFixed(2)}
          </div>
          <div style={{ color: "var(--text-muted)" }} className="text-xs">
            Provider billable window
          </div>
        </div>

        <div className="bento-tile p-5 space-y-1">
          <div
            style={{ color: "var(--text-muted)" }}
            className="text-xs font-semibold uppercase tracking-wider"
          >
            Cache Savings
          </div>
          <div
            style={{ color: "var(--accent)" }}
            className="text-2xl font-bold font-mono"
          >
            ${totals.savings.toFixed(2)}
          </div>
          <div style={{ color: "var(--text-muted)" }} className="text-xs">
            Saved by edge caching
          </div>
        </div>
      </div>

      {/* Gateways List */}
      {gateways.length === 0 ? (
        <div className="bento-tile p-12 text-center space-y-2">
          <Sparkles
            style={{ color: "var(--text-muted)" }}
            className="w-9 h-9 mx-auto opacity-60"
          />
          <div className="text-base font-semibold">
            No AI Gateways discovered
          </div>
          <p
            style={{ color: "var(--text-muted)" }}
            className="text-sm max-w-md mx-auto"
          >
            Create an AI Gateway in Cloudflare Dashboard or add the{" "}
            <code className="font-mono text-xs">Account → AI Gateway: Read</code>{" "}
            scope to your API token. You can also try Demo Mode on the Accounts
            page.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
          {gateways.map((gw) => {
            const cachePct =
              gw.requests_24h > 0
                ? (gw.cached_requests_24h / gw.requests_24h) * 100
                : 0;
            const errPct =
              gw.requests_24h > 0
                ? (gw.errors_24h / gw.requests_24h) * 100
                : 0;
            const totalProvReqs = gw.top_providers.reduce(
              (s, p) => s + p.requests,
              0
            );

            return (
              <div key={`${gw.account_id}:${gw.id}`} className="bento-tile p-6 space-y-5">
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2 flex-wrap">
                      <h2 className="text-base font-bold font-mono truncate">
                        {gw.name}
                      </h2>
                      <span
                        style={{
                          backgroundColor: "var(--surface-elevated)",
                          color: "var(--text-muted)",
                        }}
                        className="text-[11px] font-medium px-2 py-0.5 rounded-full"
                      >
                        {gw.account_name}
                      </span>
                    </div>
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-xs mt-1 flex items-center gap-3"
                    >
                      <span className="font-mono">
                        {formatNum(gw.requests_24h)} reqs
                      </span>
                      <span>•</span>
                      <span className="font-mono">
                        {formatNum(gw.tokens_24h)} tokens
                      </span>
                      <span>•</span>
                      <span className="font-mono">
                        {gw.avg_latency_ms.toFixed(0)} ms avg
                      </span>
                    </div>
                  </div>

                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      onClick={() => void openLogs(gw)}
                      className="px-3 py-1.5 rounded-xl text-xs font-semibold bento-btn-primary flex items-center gap-1.5 cursor-pointer"
                    >
                      <ScrollText className="w-3.5 h-3.5" />
                      Inspect Logs
                    </button>
                    <button
                      onClick={() =>
                        void api.openExternalUrl(
                          `https://dash.cloudflare.com/${gw.account_id}/ai/ai-gateway/gateways/${gw.id}`
                        )
                      }
                      className="p-1.5 rounded-xl bento-btn-tonal cursor-pointer"
                      title="Open in Cloudflare Dashboard"
                    >
                      <ExternalLink className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>

                {/* Guardrail Pills */}
                <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                  <div
                    style={
                      gw.authentication
                        ? {
                            backgroundColor: "var(--sev-ok-bg)",
                            color: "var(--sev-ok-fg)",
                          }
                        : {
                            backgroundColor: "var(--sev-critical-bg)",
                            color: "var(--sev-critical-fg)",
                          }
                    }
                    className="px-3 py-2 rounded-xl text-xs font-semibold flex items-center gap-1.5"
                  >
                    {gw.authentication ? (
                      <Lock className="w-3.5 h-3.5 shrink-0" />
                    ) : (
                      <LockOpen className="w-3.5 h-3.5 shrink-0" />
                    )}
                    <span>{gw.authentication ? "Auth ON" : "Auth OFF"}</span>
                  </div>

                  <div
                    style={
                      (gw.rate_limiting_limit ?? 0) > 0
                        ? {
                            backgroundColor: "var(--sev-ok-bg)",
                            color: "var(--sev-ok-fg)",
                          }
                        : {
                            backgroundColor: "var(--sev-high-bg)",
                            color: "var(--sev-high-fg)",
                          }
                    }
                    className="px-3 py-2 rounded-xl text-xs font-semibold flex items-center gap-1.5"
                  >
                    <Gauge className="w-3.5 h-3.5 shrink-0" />
                    <span className="truncate">
                      {(gw.rate_limiting_limit ?? 0) > 0
                        ? `${gw.rate_limiting_limit}/${gw.rate_limiting_interval ?? 60}s`
                        : "No Limit"}
                    </span>
                  </div>

                  <div
                    style={
                      gw.cache_ttl > 0
                        ? {
                            backgroundColor: "var(--sev-ok-bg)",
                            color: "var(--sev-ok-fg)",
                          }
                        : {
                            backgroundColor: "var(--sev-medium-bg)",
                            color: "var(--sev-medium-fg)",
                          }
                    }
                    className="px-3 py-2 rounded-xl text-xs font-semibold flex items-center gap-1.5"
                  >
                    <Zap className="w-3.5 h-3.5 shrink-0" />
                    <span>
                      {gw.cache_ttl > 0 ? `TTL ${gw.cache_ttl}s` : "Cache OFF"}
                    </span>
                  </div>

                  <div
                    style={
                      errPct >= 5
                        ? {
                            backgroundColor: "var(--sev-critical-bg)",
                            color: "var(--sev-critical-fg)",
                          }
                        : {
                            backgroundColor: "var(--surface-elevated)",
                            color: "var(--text-secondary)",
                          }
                    }
                    className="px-3 py-2 rounded-xl text-xs font-semibold flex items-center gap-1.5"
                  >
                    <Clock className="w-3.5 h-3.5 shrink-0" />
                    <span>{errPct.toFixed(1)}% err</span>
                  </div>
                </div>

                {/* Metrics Strip */}
                <div className="grid grid-cols-3 gap-2.5">
                  <div className="bento-subtile p-3">
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-[11px]"
                    >
                      Cache Hit
                    </div>
                    <div className="text-sm font-bold font-mono mt-0.5">
                      {cachePct.toFixed(1)}%
                    </div>
                  </div>
                  <div className="bento-subtile p-3">
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-[11px]"
                    >
                      Est. Cost
                    </div>
                    <div className="text-sm font-bold font-mono mt-0.5">
                      ${gw.estimated_cost_usd.toFixed(2)}
                    </div>
                  </div>
                  <div className="bento-subtile p-3">
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-[11px]"
                    >
                      Saved
                    </div>
                    <div
                      style={{ color: "var(--sev-ok-fg)" }}
                      className="text-sm font-bold font-mono mt-0.5"
                    >
                      ${gw.estimated_savings_usd.toFixed(2)}
                    </div>
                  </div>
                </div>

                {/* Provider Breakdown */}
                {gw.top_providers.length > 0 && (
                  <div className="space-y-2">
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-[11px] font-bold uppercase tracking-wider"
                    >
                      Provider Breakdown
                    </div>
                    <div className="space-y-2">
                      {gw.top_providers.map((p) => {
                        const pct =
                          totalProvReqs > 0
                            ? (p.requests / totalProvReqs) * 100
                            : 0;
                        return (
                          <div key={p.provider} className="space-y-1">
                            <div className="flex items-center justify-between text-xs">
                              <span className="font-mono font-semibold">
                                {p.provider}
                              </span>
                              <span
                                style={{ color: "var(--text-muted)" }}
                                className="font-mono text-[11px]"
                              >
                                {formatNum(p.requests)} reqs • $
                                {p.cost_usd.toFixed(2)}
                              </span>
                            </div>
                            <div
                              style={{ backgroundColor: "var(--surface-elevated)" }}
                              className="h-1.5 rounded-full overflow-hidden"
                            >
                              <div
                                style={{
                                  width: `${Math.max(4, pct)}%`,
                                  backgroundColor: "var(--accent)",
                                }}
                                className="h-full rounded-full"
                              />
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* AI Gateway Log Inspector Drawer */}
      {inspecting && (
        <div
          style={{ backgroundColor: "var(--drawer-backdrop)" }}
          className="fixed inset-0 z-50 flex justify-end p-4 backdrop-blur-xs"
          onClick={(e) => {
            if (e.target === e.currentTarget) setInspecting(null);
          }}
        >
          <div className="w-full max-w-5xl bento-tile h-full flex flex-col overflow-hidden">
            <div className="px-6 pt-5 pb-4 flex items-center justify-between gap-4">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <h2 className="text-base font-bold font-mono truncate">
                    {inspecting.name}
                  </h2>
                  <span
                    style={{
                      backgroundColor: "var(--accent-soft)",
                      color: "var(--accent)",
                    }}
                    className="text-[11px] font-bold uppercase px-2 py-0.5 rounded-full"
                  >
                    AI Log Inspector
                  </span>
                </div>
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="text-xs mt-0.5"
                >
                  {inspecting.account_name} • Recent LLM requests, tokens,
                  cache hits, and latency
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  onClick={() => void openLogs(inspecting)}
                  className="p-2 rounded-xl bento-btn-tonal cursor-pointer"
                  title="Refresh logs"
                >
                  <RefreshCw
                    className={`w-4 h-4 ${loadingLogs ? "animate-spin" : ""}`}
                  />
                </button>
                <button
                  onClick={() => setInspecting(null)}
                  className="p-2 rounded-xl bento-btn-tonal cursor-pointer"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>

            <div className="px-6 pb-3 flex items-center justify-between gap-3 flex-wrap">
              <div className="relative flex-1 min-w-48 max-w-sm">
                <Search
                  style={{ color: "var(--text-muted)" }}
                  className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2"
                />
                <input
                  type="text"
                  value={logSearch}
                  onChange={(e) => setLogSearch(e.target.value)}
                  placeholder="Search model, provider, or path…"
                  className="w-full bento-input pl-8 pr-3 py-1.5 text-xs"
                />
              </div>

              <div className="flex items-center gap-1.5">
                {(
                  [
                    { id: "all", label: `All (${logs.length})` },
                    {
                      id: "cached",
                      label: `Cached (${logs.filter((l) => l.cached).length})`,
                    },
                    {
                      id: "errors",
                      label: `Errors (${
                        logs.filter((l) => l.status_code >= 400).length
                      })`,
                    },
                  ] as const
                ).map((f) => {
                  const active = logFilter === f.id;
                  return (
                    <button
                      key={f.id}
                      onClick={() => setLogFilter(f.id)}
                      style={
                        active
                          ? {
                              backgroundColor: "var(--accent-soft)",
                              color: "var(--accent)",
                            }
                          : {
                              backgroundColor: "var(--surface-elevated)",
                              color: "var(--text-secondary)",
                            }
                      }
                      className="px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer"
                    >
                      {f.label}
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="flex-1 min-h-0 px-6 pb-6 overflow-hidden flex flex-col">
              {logsError && (
                <div
                  style={{
                    backgroundColor: "var(--sev-critical-bg)",
                    color: "var(--sev-critical-fg)",
                  }}
                  className="p-3.5 rounded-2xl text-xs font-semibold mb-3"
                >
                  {logsError}
                </div>
              )}

              {loadingLogs ? (
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="flex-1 bento-subtile flex items-center justify-center text-sm"
                >
                  Loading AI Gateway logs…
                </div>
              ) : filteredLogs.length === 0 ? (
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="flex-1 bento-subtile flex items-center justify-center text-sm"
                >
                  No logs match this filter.
                </div>
              ) : (
                <div className="flex-1 min-h-0 bento-subtile overflow-auto">
                  <table className="w-full text-left text-xs">
                    <thead className="sticky top-0 z-10">
                      <tr
                        style={{
                          backgroundColor: "var(--surface)",
                          color: "var(--text-muted)",
                        }}
                      >
                        <th className="px-3.5 py-2.5 font-bold">Time</th>
                        <th className="px-3.5 py-2.5 font-bold">Provider / Model</th>
                        <th className="px-3.5 py-2.5 font-bold">Status</th>
                        <th className="px-3.5 py-2.5 font-bold">Tokens</th>
                        <th className="px-3.5 py-2.5 font-bold">Latency</th>
                        <th className="px-3.5 py-2.5 font-bold">Cost</th>
                      </tr>
                    </thead>
                    <tbody>
                      {filteredLogs.map((l) => {
                        const isErr = l.status_code >= 400;
                        return (
                          <tr key={l.id} className="border-t border-white/5">
                            <td
                              style={{ color: "var(--text-muted)" }}
                              className="px-3.5 py-2.5 font-mono whitespace-nowrap"
                            >
                              {l.created_at
                                ? new Date(l.created_at).toLocaleTimeString()
                                : "—"}
                            </td>
                            <td className="px-3.5 py-2.5">
                              <div className="font-mono font-semibold">
                                {l.model}
                              </div>
                              <div
                                style={{ color: "var(--text-muted)" }}
                                className="text-[11px] font-mono"
                              >
                                {l.provider} • {l.path}
                              </div>
                            </td>
                            <td className="px-3.5 py-2.5 whitespace-nowrap">
                              <div className="flex items-center gap-1.5">
                                <span
                                  style={
                                    isErr
                                      ? {
                                          backgroundColor:
                                            "var(--sev-critical-bg)",
                                          color: "var(--sev-critical-fg)",
                                        }
                                      : {
                                          backgroundColor: "var(--sev-ok-bg)",
                                          color: "var(--sev-ok-fg)",
                                        }
                                  }
                                  className="px-2 py-0.5 rounded-md font-mono font-bold text-[11px]"
                                >
                                  {l.status_code}
                                </span>
                                {l.cached && (
                                  <span
                                    style={{
                                      backgroundColor: "var(--accent-soft)",
                                      color: "var(--accent)",
                                    }}
                                    className="px-2 py-0.5 rounded-md font-bold text-[10px]"
                                  >
                                    CACHED
                                  </span>
                                )}
                              </div>
                            </td>
                            <td className="px-3.5 py-2.5 font-mono whitespace-nowrap">
                              {l.tokens_in.toLocaleString()} →{" "}
                              {l.tokens_out.toLocaleString()}
                            </td>
                            <td className="px-3.5 py-2.5 font-mono whitespace-nowrap">
                              {l.duration_ms} ms
                            </td>
                            <td className="px-3.5 py-2.5 font-mono whitespace-nowrap">
                              ${l.cost_usd.toFixed(4)}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
