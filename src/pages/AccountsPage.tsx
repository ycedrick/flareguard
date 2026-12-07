import { useState } from "react";
import {
  ExternalLink,
  KeyRound,
  Lock,
  Plus,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { AccountRecord, TokenProfile } from "../types/flareguard";

interface AccountsPageProps {
  tokens: TokenProfile[];
  accounts: AccountRecord[];
  demoMode: boolean;
  onRefresh: () => void;
  onToggleDemo: (enabled: boolean) => void;
}

export function AccountsPage({
  tokens,
  accounts,
  demoMode,
  onRefresh,
  onToggleDemo,
}: AccountsPageProps) {
  const [label, setLabel] = useState("");
  const [token, setToken] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleAddToken = async (e: React.FormEvent) => {
    e.preventDefault();
    setSubmitting(true);
    setError(null);
    try {
      await api.addToken(label, token);
      setLabel("");
      setToken("");
      onRefresh();
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const handleRemove = async (id: string) => {
    try {
      await api.removeToken(id);
      onRefresh();
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="max-w-7xl mx-auto space-y-5">
      {/* Header Tile */}
      <div className="bento-tile p-6 flex items-center justify-between gap-4 flex-wrap">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">
            Accounts &amp; API Tokens
          </h1>
          <p
            style={{ color: "var(--text-secondary)" }}
            className="text-sm mt-1"
          >
            Tokens are stored exclusively in your OS Keychain and never leave
            your machine.
          </p>
        </div>

        <button
          onClick={() => onToggleDemo(!demoMode)}
          style={
            demoMode
              ? {
                  backgroundColor: "var(--accent-soft)",
                  color: "var(--accent)",
                }
              : undefined
          }
          className={`px-4 py-2.5 rounded-2xl text-sm font-semibold flex items-center gap-2 cursor-pointer ${
            demoMode ? "" : "bento-btn-tonal"
          }`}
        >
          <Sparkles className="w-4 h-4" />
          {demoMode ? "Disable Demo Mode" : "Enable Demo Mode"}
        </button>
      </div>

      {/* Top 12-Col Bento Grid: Connect Form + Least-Privilege Guide */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        <form
          onSubmit={handleAddToken}
          className="lg:col-span-7 bento-tile p-6 space-y-4 flex flex-col justify-between"
        >
          <div className="space-y-4">
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 text-base font-bold">
                <Lock
                  style={{ color: "var(--sev-ok-fg)" }}
                  className="w-5 h-5"
                />
                Connect Read-Only Token
              </div>
              <button
                type="button"
                onClick={() =>
                  api.openExternalUrl(
                    "https://dash.cloudflare.com/profile/api-tokens"
                  )
                }
                style={{ color: "var(--accent)" }}
                className="text-xs font-semibold flex items-center gap-1 cursor-pointer hover:underline"
              >
                Open Cloudflare Tokens
                <ExternalLink className="w-3.5 h-3.5" />
              </button>
            </div>

            <div className="space-y-3">
              <input
                type="text"
                value={label}
                onChange={(e) => setLabel(e.target.value)}
                placeholder="Label (e.g. Personal Org or Client Prod)"
                required
                className="w-full bento-input px-4 py-3 text-sm"
              />
              <input
                type="password"
                value={token}
                onChange={(e) => setToken(e.target.value)}
                placeholder="Paste Cloudflare Custom API Token…"
                required
                className="w-full bento-input px-4 py-3 text-sm font-mono"
              />
            </div>

            {error && (
              <div
                style={{
                  backgroundColor: "var(--sev-critical-bg)",
                  color: "var(--sev-critical-fg)",
                }}
                className="p-3.5 rounded-2xl text-sm font-medium"
              >
                {error}
              </div>
            )}
          </div>

          <div className="flex justify-end pt-2">
            <button
              type="submit"
              disabled={submitting}
              className="flex items-center gap-2 px-5 py-2.5 text-sm font-semibold bento-btn-primary disabled:opacity-50 cursor-pointer"
            >
              <Plus className="w-4 h-4" />
              {submitting ? "Verifying & Syncing…" : "Verify & Connect Token"}
            </button>
          </div>
        </form>

        <div className="lg:col-span-5 bento-tile p-6 space-y-3.5">
          <div className="flex items-center gap-2 text-base font-bold">
            <ShieldCheck
              style={{ color: "var(--accent)" }}
              className="w-5 h-5"
            />
            Recommended Read-Only Scopes
          </div>
          <p
            style={{ color: "var(--text-secondary)" }}
            className="text-xs leading-relaxed"
          >
            FlareGuard only performs read-only checks. Create a Custom Token
            with these minimal scopes:
          </p>
          <div className="flex flex-wrap gap-2 pt-1">
            {[
              "Account Settings:Read",
              "Workers Scripts:Read",
              "Workers Routes:Read",
              "D1:Read",
              "R2:Read",
              "Account Analytics:Read",
              "Zone:Read",
              "Zone Settings:Read",
              "DNS:Read",
            ].map((scope) => (
              <span
                key={scope}
                className="bento-subtile px-2.5 py-1 text-xs font-mono font-medium"
              >
                {scope}
              </span>
            ))}
          </div>
        </div>
      </div>

      {/* Connected Tokens Tile */}
      <section className="bento-tile p-6 space-y-4">
        <h2 className="text-base font-bold">
          Connected Tokens ({tokens.length})
        </h2>
        {tokens.length === 0 ? (
          <div
            style={{ color: "var(--text-muted)" }}
            className="bento-subtile p-5 text-sm"
          >
            No live API tokens connected yet.
          </div>
        ) : (
          <div className="space-y-2.5">
            {tokens.map((t) => (
              <div
                key={t.id}
                className="bento-subtile px-4 py-3.5 flex items-center justify-between gap-4"
              >
                <div className="flex items-center gap-3 min-w-0">
                  <KeyRound
                    style={{ color: "var(--text-muted)" }}
                    className="w-5 h-5 shrink-0"
                  />
                  <div className="min-w-0">
                    <div className="text-sm font-semibold truncate">
                      {t.label}
                    </div>
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-xs mt-0.5"
                    >
                      Status:{" "}
                      <span
                        style={{ color: "var(--sev-ok-fg)" }}
                        className="font-semibold"
                      >
                        {t.status}
                      </span>
                      {t.expires_at && (
                        <>
                          {" "}
                          • Expires{" "}
                          {new Date(t.expires_at).toLocaleDateString()}
                        </>
                      )}
                    </div>
                  </div>
                </div>
                <button
                  onClick={() => handleRemove(t.id)}
                  style={{ color: "var(--sev-critical-fg)" }}
                  className="p-2 rounded-xl bento-interactive cursor-pointer"
                  title="Remove token"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* Discovered Accounts Grid */}
      <section className="space-y-3">
        <h2 className="text-base font-bold px-1">
          Discovered Cloudflare Accounts ({accounts.length})
        </h2>
        {accounts.length === 0 ? (
          <div
            style={{ color: "var(--text-muted)" }}
            className="bento-tile p-6 text-sm"
          >
            No accounts synced yet.
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
            {accounts.map((acc) => (
              <div key={acc.id} className="bento-tile p-6 space-y-3">
                <div className="flex items-center justify-between gap-3">
                  <div className="text-base font-bold">{acc.name}</div>
                  <span
                    style={
                      acc.open_findings > 0
                        ? {
                            backgroundColor: "var(--sev-high-bg)",
                            color: "var(--sev-high-fg)",
                          }
                        : {
                            backgroundColor: "var(--sev-ok-bg)",
                            color: "var(--sev-ok-fg)",
                          }
                    }
                    className="text-xs font-semibold px-2.5 py-1 rounded-full"
                  >
                    {acc.open_findings} open issue
                    {acc.open_findings === 1 ? "" : "s"}
                  </span>
                </div>
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="font-mono text-xs"
                >
                  {acc.id}
                </div>
                <div className="grid grid-cols-4 gap-2 pt-1">
                  {[
                    { label: "Workers", value: acc.worker_count },
                    { label: "D1", value: acc.d1_count },
                    { label: "R2", value: acc.r2_count },
                    { label: "Zones", value: acc.zone_count },
                  ].map((stat) => (
                    <div
                      key={stat.label}
                      className="bento-subtile p-2.5 text-center"
                    >
                      <div className="text-lg font-bold">{stat.value}</div>
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-[11px] font-medium"
                      >
                        {stat.label}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
