import { useEffect, useMemo, useState } from "react";
import {
  Activity,
  Bell,
  BookOpen,
  Boxes,
  GitFork,
  KeyRound,
  Radio,
  RefreshCw,
  Search,
  Settings,
  ShieldAlert,
  SunMoon,
} from "lucide-react";
import type {
  AppRecord,
  FindingRecord,
  NavTab,
} from "../types/flareguard";

interface CommandItem {
  id: string;
  group: string;
  label: string;
  sublabel?: string;
  icon: typeof Search;
  action: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  apps: AppRecord[];
  findings: FindingRecord[];
  onNavigate: (tab: NavTab) => void;
  onTriggerScan: () => void;
  onCycleTheme: () => void;
  onStartTail: (accountId: string, scriptName: string) => void;
  onOpenFinding: (finding: FindingRecord) => void;
}

export function CommandPalette({
  open,
  onClose,
  apps,
  findings,
  onNavigate,
  onTriggerScan,
  onCycleTheme,
  onStartTail,
  onOpenFinding,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);

  useEffect(() => {
    if (open) {
      setQuery("");
      setCursor(0);
    }
  }, [open]);

  const items = useMemo<CommandItem[]>(() => {
    const list: CommandItem[] = [
      {
        id: "act-scan",
        group: "Actions",
        label: "Scan Cloudflare Accounts Now",
        icon: RefreshCw,
        action: onTriggerScan,
      },
      {
        id: "act-theme",
        group: "Actions",
        label: "Switch Theme (System / Light / Dark)",
        icon: SunMoon,
        action: onCycleTheme,
      },
      {
        id: "nav-inbox",
        group: "Navigate",
        label: "Action Inbox",
        icon: Bell,
        action: () => onNavigate("inbox"),
      },
      {
        id: "nav-apps",
        group: "Navigate",
        label: "Discovered Apps & Wrangler Drift",
        icon: Boxes,
        action: () => onNavigate("apps"),
      },
      {
        id: "nav-ai",
        group: "Navigate",
        label: "AI Gateway & LLM Logs",
        icon: Activity,
        action: () => onNavigate("ai"),
      },
      {
        id: "nav-topology",
        group: "Navigate",
        label: "Interactive Topology Map",
        icon: GitFork,
        action: () => onNavigate("topology"),
      },
      {
        id: "nav-usage",
        group: "Navigate",
        label: "Cost Intelligence & Audit Forensics",
        icon: Activity,
        action: () => onNavigate("usage"),
      },
      {
        id: "nav-accounts",
        group: "Navigate",
        label: "Accounts & API Tokens",
        icon: KeyRound,
        action: () => onNavigate("accounts"),
      },
      {
        id: "nav-rules",
        group: "Navigate",
        label: "Audit Rules & Custom Policy Pack",
        icon: BookOpen,
        action: () => onNavigate("rules"),
      },
      {
        id: "nav-settings",
        group: "Navigate",
        label: "Personalize & Alert Webhooks",
        icon: Settings,
        action: () => onNavigate("settings"),
      },
    ];

    // Live Tail commands for every discovered Worker
    for (const app of apps) {
      for (const worker of app.workers) {
        list.push({
          id: `tail-${app.account_id}-${worker}`,
          group: "Live Worker Tail",
          label: `Tail Live Logs: ${worker}`,
          sublabel: app.account_name,
          icon: Radio,
          action: () => onStartTail(app.account_id, worker),
        });
      }
    }

    // Active Findings
    for (const f of findings.slice(0, 25)) {
      list.push({
        id: `find-${f.fingerprint}`,
        group: "Findings",
        label: `${f.rule_id} — ${f.title}`,
        sublabel: `${f.account_name} • ${f.resource_name}`,
        icon: ShieldAlert,
        action: () => onOpenFinding(f),
      });
    }

    const q = query.trim().toLowerCase();
    if (!q) return list.slice(0, 14);
    return list
      .filter((item) =>
        `${item.group} ${item.label} ${item.sublabel ?? ""}`
          .toLowerCase()
          .includes(q)
      )
      .slice(0, 14);
  }, [
    apps,
    findings,
    query,
    onCycleTheme,
    onNavigate,
    onOpenFinding,
    onStartTail,
    onTriggerScan,
  ]);

  useEffect(() => {
    setCursor(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setCursor((c) => (items.length ? (c + 1) % items.length : 0));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setCursor((c) =>
          items.length ? (c - 1 + items.length) % items.length : 0
        );
      } else if (e.key === "Enter" && items[cursor]) {
        e.preventDefault();
        items[cursor].action();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, items, cursor, onClose]);

  if (!open) return null;

  return (
    <div
      style={{ backgroundColor: "var(--drawer-backdrop)" }}
      className="fixed inset-0 z-50 flex items-start justify-center pt-24 p-4 backdrop-blur-xs"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-xl bento-tile overflow-hidden shadow-2xl">
        <div className="p-4 flex items-center gap-3">
          <Search
            style={{ color: "var(--accent)" }}
            className="w-5 h-5 shrink-0"
          />
          <input
            autoFocus
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Jump to page, tail a Worker, or search findings…"
            className="flex-1 bg-transparent text-base focus:outline-none"
          />
          <kbd
            style={{
              backgroundColor: "var(--surface-elevated)",
              color: "var(--text-muted)",
            }}
            className="px-2 py-0.5 rounded-lg text-[11px] font-mono"
          >
            ESC
          </kbd>
        </div>

        <div className="px-3 pb-3 max-h-96 overflow-y-auto space-y-1">
          {items.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="p-6 text-center text-sm"
            >
              No matching commands or resources.
            </div>
          ) : (
            items.map((item, idx) => {
              const Icon = item.icon;
              const selected = idx === cursor;
              return (
                <button
                  key={item.id}
                  onMouseEnter={() => setCursor(idx)}
                  onClick={() => {
                    item.action();
                    onClose();
                  }}
                  style={
                    selected
                      ? {
                          backgroundColor: "var(--accent-soft)",
                          color: "var(--accent)",
                        }
                      : undefined
                  }
                  className={`w-full text-left px-3.5 py-2.5 rounded-2xl flex items-center justify-between gap-3 cursor-pointer ${
                    selected ? "" : "bento-interactive"
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <Icon className="w-4 h-4 shrink-0" />
                    <div className="min-w-0">
                      <div className="text-sm font-semibold truncate">
                        {item.label}
                      </div>
                      {item.sublabel && (
                        <div
                          style={{
                            color: selected
                              ? "var(--accent)"
                              : "var(--text-muted)",
                          }}
                          className="text-xs truncate opacity-85"
                        >
                          {item.sublabel}
                        </div>
                      )}
                    </div>
                  </div>
                  <span
                    style={{
                      backgroundColor: "var(--surface-elevated)",
                      color: "var(--text-muted)",
                    }}
                    className="text-[10px] font-semibold uppercase px-2 py-0.5 rounded-full shrink-0"
                  >
                    {item.group}
                  </span>
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
