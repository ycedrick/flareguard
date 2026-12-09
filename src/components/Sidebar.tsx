import {
  Activity,
  ArrowUpRight,
  Bell,
  BookOpen,
  Boxes,
  Command,
  GitFork,
  KeyRound,
  Monitor,
  Moon,
  RefreshCw,
  Settings,
  Sparkles,
  Sun,
} from "lucide-react";
import { api } from "../lib/tauri";
import type {
  AccountRecord,
  DashboardSummary,
  NavTab,
  ThemeMode,
  UpdateCheckResult,
} from "../types/flareguard";
import { BentoSelect } from "./BentoSelect";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  accounts: AccountRecord[];
  selectedAccountId: string | null;
  onSelectAccount: (accountId: string | null) => void;
  summary: DashboardSummary | null;
  scanning: boolean;
  onTriggerScan: () => void;
  theme: ThemeMode;
  onCycleTheme: () => void;
  onOpenCommandPalette: () => void;
  aiGatewayCount?: number;
  updateInfo?: UpdateCheckResult | null;
}

export function Sidebar({
  activeTab,
  onSelectTab,
  accounts,
  selectedAccountId,
  onSelectAccount,
  summary,
  scanning,
  onTriggerScan,
  theme,
  onCycleTheme,
  onOpenCommandPalette,
  aiGatewayCount,
  updateInfo,
}: SidebarProps) {
  const urgentCount = (summary?.critical ?? 0) + (summary?.high ?? 0);

  const navItems: {
    id: NavTab;
    label: string;
    icon: typeof Bell;
    badge?: number;
  }[] = [
    { id: "inbox", label: "Action Inbox", icon: Bell, badge: urgentCount },
    { id: "apps", label: "Apps", icon: Boxes, badge: summary?.total_apps },
    { id: "topology", label: "Topology", icon: GitFork },
    { id: "ai", label: "AI Gateway", icon: Sparkles, badge: aiGatewayCount },
    { id: "usage", label: "Cost & Activity", icon: Activity },
    { id: "accounts", label: "Accounts", icon: KeyRound },
    { id: "rules", label: "Rule Catalog", icon: BookOpen },
    { id: "settings", label: "Personalize", icon: Settings },
  ];

  const formatLastScan = (iso: string | null | undefined) => {
    if (!iso) return "Not synced yet";
    const d = new Date(iso);
    return `Synced ${d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
  };

  const ThemeIcon = theme === "light" ? Sun : theme === "dark" ? Moon : Monitor;
  const themeLabel =
    theme === "light" ? "Light" : theme === "dark" ? "Dark" : "System";

  return (
    <aside className="w-72 shrink-0 bento-tile flex flex-col justify-between p-4 select-none">
      <div className="space-y-5">
        {/* Brand Header */}
        <div className="flex items-center justify-between gap-2 px-1 pt-1">
          <div className="flex items-center gap-3 min-w-0">
            <img
              src="/app-icon.svg"
              alt="FlareGuard"
              className="w-10 h-10 rounded-[11px] shrink-0 shadow-sm"
            />
            <div className="min-w-0">
              <div className="text-base font-bold tracking-tight flex items-center gap-2">
                <span>FlareGuard</span>
                {summary?.demo_mode && (
                  <span
                    style={{
                      backgroundColor: "var(--accent-soft)",
                      color: "var(--accent)",
                    }}
                    className="text-[11px] uppercase tracking-wider px-2 py-0.5 rounded-full font-semibold"
                  >
                    Demo
                  </span>
                )}
              </div>
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-xs truncate"
              >
                Cloudflare Control Plane
              </div>
            </div>
          </div>
        </div>

        {/* Account Scope Selector */}
        <div className="space-y-2.5 px-1">
          <button
            onClick={onOpenCommandPalette}
            style={{ color: "var(--text-muted)" }}
            className="w-full bento-subtile bento-interactive px-3.5 py-2 flex items-center justify-between text-xs font-medium cursor-pointer"
          >
            <span className="flex items-center gap-2">
              <Command className="w-3.5 h-3.5" />
              Quick Command…
            </span>
            <kbd
              style={{ backgroundColor: "var(--surface)" }}
              className="px-1.5 py-0.5 rounded font-mono text-[10px]"
            >
              ⌘K
            </kbd>
          </button>

          <div>
            <label
              style={{ color: "var(--text-muted)" }}
              className="block text-xs font-semibold uppercase tracking-wider px-1 mb-1.5"
            >
              Account Scope
            </label>
            <BentoSelect
              ariaLabel="Account Scope"
              value={selectedAccountId ?? ""}
              onChange={(val) => onSelectAccount(val || null)}
              options={[
                {
                  value: "",
                  label: `All Accounts (${accounts.length})`,
                },
                ...accounts.map((acc) => ({
                  value: acc.id,
                  label: `${acc.name} (${acc.open_findings})`,
                })),
              ]}
            />
          </div>
        </div>

        {/* Navigation */}
        <nav className="space-y-1">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onSelectTab(item.id)}
                style={
                  active
                    ? {
                        backgroundColor: "var(--accent-soft)",
                        color: "var(--accent)",
                      }
                    : { color: "var(--text-secondary)" }
                }
                className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-2xl text-sm font-medium transition-colors cursor-pointer ${
                  active ? "font-semibold" : "bento-interactive"
                }`}
              >
                <span className="flex items-center gap-3">
                  <Icon className="w-[18px] h-[18px] shrink-0" />
                  {item.label}
                </span>
                {item.badge !== undefined && item.badge > 0 && (
                  <span
                    style={
                      item.id === "inbox"
                        ? {
                            backgroundColor: "var(--sev-critical-bg)",
                            color: "var(--sev-critical-fg)",
                          }
                        : {
                            backgroundColor: "var(--surface-elevated)",
                            color: "var(--text-secondary)",
                          }
                    }
                    className="text-xs px-2 py-0.5 rounded-full font-semibold"
                  >
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Footer Actions */}
      <div className="space-y-2.5 pt-4">
        {updateInfo?.update_available && (
          <button
            onClick={() => void api.openExternalUrl(updateInfo.release_url)}
            style={{
              backgroundColor: "var(--accent-soft)",
              color: "var(--accent)",
            }}
            className="w-full px-3 py-2 rounded-xl text-xs font-semibold flex items-center justify-between gap-2 cursor-pointer hover:brightness-110 transition-all"
          >
            <span>Update available: v{updateInfo.latest_version}</span>
            <ArrowUpRight className="w-3.5 h-3.5 shrink-0" />
          </button>
        )}

        <div className="flex items-center gap-2">
          <button
            onClick={onTriggerScan}
            disabled={scanning}
            className="flex-1 flex items-center justify-center gap-2 px-4 py-2.5 text-sm font-semibold bento-btn-primary disabled:opacity-50 cursor-pointer"
          >
            <RefreshCw className={`w-4 h-4 ${scanning ? "animate-spin" : ""}`} />
            {scanning ? "Scanning…" : "Scan Now"}
          </button>

          <button
            onClick={onCycleTheme}
            title={`Theme: ${themeLabel} (click to switch)`}
            className="p-2.5 bento-btn-tonal cursor-pointer shrink-0"
          >
            <ThemeIcon className="w-4 h-4" />
          </button>
        </div>

        <div
          style={{ color: "var(--text-muted)" }}
          className="text-xs text-center flex items-center justify-center gap-1.5"
        >
          <span>{formatLastScan(summary?.last_scan_at)}</span>
          <span>•</span>
          <span>{themeLabel}</span>
        </div>
      </div>
    </aside>
  );
}
