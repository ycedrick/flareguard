import { useMemo, useState } from "react";
import {
  Cpu,
  Database,
  GitFork,
  Globe,
  HardDrive,
  Layers,
  Radio,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import type {
  AiGatewayInfo,
  AppRecord,
  FindingRecord,
} from "../types/flareguard";

interface TopologyPageProps {
  apps: AppRecord[];
  aiGateways: AiGatewayInfo[];
  findings: FindingRecord[];
  onStartTail: (accountId: string, scriptName: string) => void;
  onOpenFinding: (finding: FindingRecord) => void;
}

interface TopoNode {
  id: string;
  lane: 0 | 1 | 2 | 3; // 0: Edge, 1: Domains/Zones, 2: Compute (Workers/Pages), 3: Data & AI (D1/R2/KV/AI)
  label: string;
  sublabel: string;
  kind: "edge" | "zone" | "worker" | "pages" | "d1" | "r2" | "kv" | "ai";
  accountId: string;
  status: "healthy" | "warning" | "critical";
  relatedFindings: FindingRecord[];
  x: number;
  y: number;
}

interface TopoEdge {
  from: string;
  to: string;
  danger?: boolean;
}

export function TopologyPage({
  apps,
  aiGateways,
  findings,
  onStartTail,
  onOpenFinding,
}: TopologyPageProps) {
  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(null);

  const { nodes, edges, svgHeight, laneX } = useMemo(() => {
    const laneX = [104, 344, 594, 846];
    const nodeMap = new Map<string, Omit<TopoNode, "x" | "y">>();
    const edgeList: TopoEdge[] = [];

    const activeFindings = findings.filter((f) => !f.triage_status);

    const matchesExactResource = (resourceName: string, target: string) =>
      resourceName === target ||
      resourceName.startsWith(`${target}:`) ||
      resourceName.startsWith(`${target} (`) ||
      resourceName.startsWith(`${target}/`);

    const statusFor = (rel: FindingRecord[]): "healthy" | "warning" | "critical" => {
      if (rel.some((f) => f.severity === "critical")) return "critical";
      if (rel.some((f) => f.severity === "high" || f.severity === "medium"))
        return "warning";
      return "healthy";
    };

    if (apps.length > 0) {
      nodeMap.set("edge:internet", {
        id: "edge:internet",
        lane: 0,
        label: "Public Internet",
        sublabel: "HTTPS / Edge Traffic",
        kind: "edge",
        accountId: apps[0].account_id,
        status: "healthy",
        relatedFindings: [],
      });
    }

    for (const app of apps) {
      const appFindings = activeFindings.filter(
        (f) => f.account_id === app.account_id && f.app_id === app.id
      );

      // Compute node (Worker or Pages)
      const computeIds: string[] = [];
      if (app.kind === "pages_app") {
        const pid = `pages:${app.account_id}:${app.name}`;
        nodeMap.set(pid, {
          id: pid,
          lane: 2,
          label: app.name,
          sublabel: "Cloudflare Pages",
          kind: "pages",
          accountId: app.account_id,
          status: statusFor(appFindings),
          relatedFindings: appFindings,
        });
        computeIds.push(pid);
      } else {
        for (const w of app.workers) {
          const wid = `worker:${app.account_id}:${w}`;
          const wf = activeFindings.filter(
            (f) =>
              f.account_id === app.account_id &&
              matchesExactResource(f.resource_name, w)
          );
          const hasBypass = wf.some((f) => f.rule_id === "CF-SEC-001");
          nodeMap.set(wid, {
            id: wid,
            lane: 2,
            label: w,
            sublabel: hasBypass ? "Worker (workers.dev exposed!)" : "Cloudflare Worker",
            kind: "worker",
            accountId: app.account_id,
            status: statusFor(wf),
            relatedFindings: wf,
          });
          computeIds.push(wid);

          if (hasBypass) {
            edgeList.push({ from: "edge:internet", to: wid, danger: true });
          }
        }
      }

      // Zones / Domains (Lane 1)
      const zoneKeys = app.zones.length > 0 ? app.zones : app.domains.slice(0, 1);
      for (const z of zoneKeys) {
        const zid = `zone:${app.account_id}:${z}`;
        if (!nodeMap.has(zid)) {
          const zf = activeFindings.filter(
            (f) =>
              f.account_id === app.account_id &&
              (matchesExactResource(f.resource_name, z) ||
                f.resource_name.endsWith(`.${z}`))
          );
          nodeMap.set(zid, {
            id: zid,
            lane: 1,
            label: z,
            sublabel: "Zone / Domain",
            kind: "zone",
            accountId: app.account_id,
            status: statusFor(zf),
            relatedFindings: zf,
          });
          edgeList.push({ from: "edge:internet", to: zid });
        }
        for (const cid of computeIds) {
          edgeList.push({ from: zid, to: cid });
        }
      }

      // Data / Storage (Lane 3): D1, R2, KV
      for (const d1 of app.d1_databases) {
        const did = `d1:${app.account_id}:${d1}`;
        const df = activeFindings.filter(
          (f) => f.account_id === app.account_id && f.resource_name === d1
        );
        nodeMap.set(did, {
          id: did,
          lane: 3,
          label: d1,
          sublabel: "D1 SQLite",
          kind: "d1",
          accountId: app.account_id,
          status: statusFor(df),
          relatedFindings: df,
        });
        for (const cid of computeIds) {
          edgeList.push({ from: cid, to: did });
        }
      }

      for (const r2 of app.r2_buckets) {
        const rid = `r2:${app.account_id}:${r2}`;
        const rf = activeFindings.filter(
          (f) => f.account_id === app.account_id && f.resource_name === r2
        );
        nodeMap.set(rid, {
          id: rid,
          lane: 3,
          label: r2,
          sublabel: "R2 Bucket",
          kind: "r2",
          accountId: app.account_id,
          status: statusFor(rf),
          relatedFindings: rf,
        });
        for (const cid of computeIds) {
          edgeList.push({ from: cid, to: rid });
        }
      }

      for (const kv of app.kv_namespaces) {
        const kid = `kv:${app.account_id}:${kv}`;
        nodeMap.set(kid, {
          id: kid,
          lane: 3,
          label: kv,
          sublabel: "KV Namespace",
          kind: "kv",
          accountId: app.account_id,
          status: "healthy",
          relatedFindings: [],
        });
        for (const cid of computeIds) {
          edgeList.push({ from: cid, to: kid });
        }
      }
    }

    // AI Gateways (Lane 3) connected from the primary worker of the same account
    for (const gw of aiGateways) {
      const aid = `ai:${gw.account_id}:${gw.id}`;
      const af = activeFindings.filter(
        (f) => f.account_id === gw.account_id && f.resource_type === "ai_gateway" && f.resource_name === gw.name
      );
      nodeMap.set(aid, {
        id: aid,
        lane: 3,
        label: gw.name,
        sublabel: gw.authentication ? "AI Gateway (Auth ON)" : "AI Gateway (Unauth!)",
        kind: "ai",
        accountId: gw.account_id,
        status: statusFor(af),
        relatedFindings: af,
      });
      const workerInAccount = Array.from(nodeMap.values()).find(
        (n) => n.kind === "worker" && n.accountId === gw.account_id
      );
      if (workerInAccount) {
        edgeList.push({ from: workerInAccount.id, to: aid });
      }
    }

    // Layout nodes vertically per lane with dedicated top header space
    const byLane: [
      Omit<TopoNode, "x" | "y">[],
      Omit<TopoNode, "x" | "y">[],
      Omit<TopoNode, "x" | "y">[],
      Omit<TopoNode, "x" | "y">[],
    ] = [[], [], [], []];

    for (const n of nodeMap.values()) {
      byLane[n.lane].push(n);
    }

    const headerOffset = 46;
    const maxRows = Math.max(
      1,
      byLane[0].length,
      byLane[1].length,
      byLane[2].length,
      byLane[3].length
    );
    const bodyHeight = Math.max(320, maxRows * 78 + 32);
    const height = headerOffset + bodyHeight;
    const positioned: TopoNode[] = [];

    byLane.forEach((laneNodes, laneIdx) => {
      const gap = bodyHeight / (laneNodes.length + 1);
      laneNodes.forEach((n, idx) => {
        positioned.push({
          ...n,
          x: laneX[laneIdx],
          y: Math.round(headerOffset + gap * (idx + 1)),
        });
      });
    });

    return { nodes: positioned, edges: edgeList, svgHeight: height, laneX };
  }, [apps, aiGateways, findings]);

  const nodeById = useMemo(
    () => new Map(nodes.map((n) => [n.id, n])),
    [nodes]
  );
  const selectedNode = selectedNodeId
    ? nodeById.get(selectedNodeId) ?? null
    : null;

  const statusColor = (status: TopoNode["status"]) =>
    status === "critical"
      ? "var(--sev-critical-fg)"
      : status === "warning"
        ? "var(--sev-high-fg)"
        : "var(--sev-ok-fg)";

  const iconFor = (kind: TopoNode["kind"]) => {
    switch (kind) {
      case "worker":
        return Cpu;
      case "pages":
        return Layers;
      case "d1":
        return Database;
      case "r2":
        return HardDrive;
      case "ai":
        return Sparkles;
      default:
        return Globe;
    }
  };

  return (
    <div className="max-w-7xl mx-auto space-y-5">
      <div className="bento-tile p-6 flex items-center justify-between gap-4 flex-wrap">
        <div>
          <h1 className="text-2xl font-bold tracking-tight flex items-center gap-2.5">
            <GitFork style={{ color: "var(--accent)" }} className="w-6 h-6" />
            Interactive Topology Map
          </h1>
          <p
            style={{ color: "var(--text-secondary)" }}
            className="text-sm mt-1"
          >
            Live architecture graph connecting Edge → Zones → Workers &amp; Pages →
            D1, R2, and KV. Dashed red lines indicate direct{" "}
            <code className="font-mono text-xs">*.workers.dev</code> WAF
            bypasses.
          </p>
        </div>

        <div className="flex items-center gap-3 text-xs font-semibold">
          <span className="flex items-center gap-1.5">
            <span
              style={{ backgroundColor: "var(--sev-ok-fg)" }}
              className="w-2.5 h-2.5 rounded-full"
            />
            Healthy
          </span>
          <span className="flex items-center gap-1.5">
            <span
              style={{ backgroundColor: "var(--sev-high-fg)" }}
              className="w-2.5 h-2.5 rounded-full"
            />
            Warning
          </span>
          <span className="flex items-center gap-1.5">
            <span
              style={{ backgroundColor: "var(--sev-critical-fg)" }}
              className="w-2.5 h-2.5 rounded-full"
            />
            Critical
          </span>
        </div>
      </div>

      {nodes.length === 0 ? (
        <div className="bento-tile p-12 text-center space-y-2">
          <GitFork
            style={{ color: "var(--text-muted)" }}
            className="w-10 h-10 mx-auto"
          />
          <div className="text-base font-semibold">No topology to map yet</div>
          <div style={{ color: "var(--text-muted)" }} className="text-sm">
            Connect a Cloudflare account or enable Demo Mode to visualize your
            live infrastructure graph.
          </div>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5 items-start">
          {/* Interactive SVG Canvas */}
          <div className="lg:col-span-8 bento-tile p-4 sm:p-5 overflow-hidden">
            <svg
              viewBox={`0 0 960 ${svgHeight}`}
              className="w-full h-auto block"
            >
              {/* Lane Headers aligned directly over each column */}
              {["EDGE", "ZONES / DOMAINS", "WORKERS & PAGES", "D1 / R2 / KV / AI"].map(
                (title, idx) => (
                  <text
                    key={title}
                    x={laneX[idx]}
                    y={24}
                    textAnchor="middle"
                    fill="var(--text-muted)"
                    fontSize="11"
                    fontWeight="700"
                    letterSpacing="0.08em"
                  >
                    {title}
                  </text>
                )
              )}

              {/* Connectors */}
              {edges.map((edge, idx) => {
                const a = nodeById.get(edge.from);
                const b = nodeById.get(edge.to);
                if (!a || !b) return null;
                const x1 = a.x + 84;
                const y1 = a.y;
                const x2 = b.x - 84;
                const y2 = b.y;
                const midX = (x1 + x2) / 2;
                const isConnected =
                  selectedNodeId !== null &&
                  (edge.from === selectedNodeId || edge.to === selectedNodeId);
                const dimmed = selectedNodeId !== null && !isConnected;
                return (
                  <path
                    key={idx}
                    d={`M ${x1} ${y1} C ${midX} ${y1}, ${midX} ${y2}, ${x2} ${y2}`}
                    fill="none"
                    stroke={
                      edge.danger
                        ? "var(--sev-critical-fg)"
                        : isConnected
                        ? "var(--accent)"
                        : "var(--text-muted)"
                    }
                    strokeWidth={edge.danger ? 2.5 : isConnected ? 2.25 : 1.5}
                    strokeOpacity={
                      dimmed ? 0.14 : edge.danger ? 0.92 : isConnected ? 0.9 : 0.35
                    }
                    strokeDasharray={edge.danger ? "6 4" : undefined}
                  />
                );
              })}

              {/* Nodes */}
              {nodes.map((node) => {
                const selected = selectedNodeId === node.id;
                const col = statusColor(node.status);
                return (
                  <g
                    key={node.id}
                    transform={`translate(${node.x - 84}, ${node.y - 28})`}
                    onClick={() => setSelectedNodeId(node.id)}
                    className="cursor-pointer"
                  >
                    <rect
                      width={168}
                      height={56}
                      rx={16}
                      fill="var(--surface-elevated)"
                      stroke={selected ? "var(--accent)" : col}
                      strokeWidth={selected ? 2.5 : 1.5}
                      strokeOpacity={selected ? 1 : 0.65}
                    />
                    <circle cx={16} cy={20} r={4.5} fill={col} />
                    <text
                      x={28}
                      y={24}
                      fill="var(--text-primary)"
                      fontSize="12"
                      fontWeight="700"
                    >
                      {node.label.length > 18
                        ? `${node.label.slice(0, 17)}…`
                        : node.label}
                    </text>
                    <text
                      x={16}
                      y={42}
                      fill="var(--text-muted)"
                      fontSize="10"
                    >
                      {node.sublabel.length > 24
                        ? `${node.sublabel.slice(0, 23)}…`
                        : node.sublabel}
                    </text>
                  </g>
                );
              })}
            </svg>
          </div>

          {/* Node Inspector Bento Tile */}
          <div className="lg:col-span-4 bento-tile p-6 space-y-4">
            {!selectedNode ? (
              <div
                style={{ color: "var(--text-muted)" }}
                className="h-full flex flex-col items-center justify-center text-center py-12 space-y-2"
              >
                <GitFork className="w-8 h-8 opacity-50" />
                <div className="text-sm font-semibold">
                  Click any node to inspect
                </div>
                <div className="text-xs">
                  View live health status, open findings, or launch Live Worker
                  Tail directly from the graph.
                </div>
              </div>
            ) : (
              <>
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-center gap-2.5 min-w-0">
                    {(() => {
                      const Icon = iconFor(selectedNode.kind);
                      return (
                        <div
                          style={{
                            backgroundColor: "var(--accent-soft)",
                            color: "var(--accent)",
                          }}
                          className="w-10 h-10 rounded-2xl flex items-center justify-center shrink-0"
                        >
                          <Icon className="w-5 h-5" />
                        </div>
                      );
                    })()}
                    <div className="min-w-0">
                      <div className="text-base font-bold font-mono truncate">
                        {selectedNode.label}
                      </div>
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-xs"
                      >
                        {selectedNode.sublabel}
                      </div>
                    </div>
                  </div>
                </div>

                {selectedNode.kind === "worker" && (
                  <button
                    onClick={() =>
                      onStartTail(selectedNode.accountId, selectedNode.label)
                    }
                    className="w-full py-2.5 px-4 text-sm font-semibold bento-btn-primary flex items-center justify-center gap-2 cursor-pointer"
                  >
                    <Radio className="w-4 h-4" />
                    Tail Live Logs
                  </button>
                )}

                <div className="space-y-2">
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs font-bold uppercase tracking-wider"
                  >
                    Active Findings ({selectedNode.relatedFindings.length})
                  </div>

                  {selectedNode.relatedFindings.length === 0 ? (
                    <div
                      style={{
                        backgroundColor: "var(--sev-ok-bg)",
                        color: "var(--sev-ok-fg)",
                      }}
                      className="p-3.5 rounded-2xl text-xs font-semibold flex items-center gap-2"
                    >
                      <ShieldCheck className="w-4 h-4" />
                      No open issues on this node
                    </div>
                  ) : (
                    <div className="space-y-2 max-h-72 overflow-y-auto pr-1">
                      {selectedNode.relatedFindings.map((f) => (
                        <button
                          key={f.fingerprint}
                          onClick={() => onOpenFinding(f)}
                          className="w-full text-left bento-subtile bento-interactive p-3 space-y-1 cursor-pointer"
                        >
                          <div className="flex items-center gap-1.5 text-xs font-bold">
                            <ShieldAlert
                              style={{
                                color:
                                  f.severity === "critical"
                                    ? "var(--sev-critical-fg)"
                                    : "var(--sev-high-fg)",
                              }}
                              className="w-3.5 h-3.5 shrink-0"
                            />
                            <span className="font-mono">{f.rule_id}</span>
                          </div>
                          <div className="text-xs font-medium line-clamp-2">
                            {f.title}
                          </div>
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
