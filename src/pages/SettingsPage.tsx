import { useEffect, useState } from "react";
import {
  BellRing,
  Check,
  ExternalLink,
  Monitor,
  Moon,
  Palette,
  Plus,
  RefreshCw,
  Send,
  SlidersHorizontal,
  Sun,
  Trash2,
  Type,
} from "lucide-react";
import { BentoSelect } from "../components/BentoSelect";
import { api } from "../lib/tauri";
import type {
  AccentColor,
  AppSettings,
  CardStyle,
  FontFamily,
  ThemeMode,
  UiScale,
  UpdateCheckResult,
  WebhookKind,
  WebhookProfile,
} from "../types/flareguard";

interface SettingsPageProps {
  settings: AppSettings;
  webhooks: WebhookProfile[];
  updateInfo: UpdateCheckResult | null;
  onUpdateInfo: (info: UpdateCheckResult) => void;
  onChangeSettings: (next: AppSettings) => Promise<void>;
  onClearCache: () => Promise<void>;
  onRefresh: () => void;
}

const ACCENTS: { id: AccentColor; label: string; swatch: string }[] = [
  { id: "orange", label: "Cloudflare Orange", swatch: "#f97316" },
  { id: "indigo", label: "Indigo", swatch: "#6366f1" },
  { id: "emerald", label: "Emerald", swatch: "#10b981" },
  { id: "sky", label: "Sky", swatch: "#0ea5e9" },
  { id: "rose", label: "Rose", swatch: "#f43f5e" },
];

const SCALES: { id: UiScale; label: string; desc: string }[] = [
  { id: "compact", label: "Compact", desc: "Denser layout (14px)" },
  { id: "comfortable", label: "Comfortable", desc: "Default spacious (16px)" },
  { id: "large", label: "Large", desc: "Extra readable (18px)" },
];

const FONTS: { id: FontFamily; label: string; sample: string; family: string }[] = [
  {
    id: "sans",
    label: "System Sans",
    sample: "Clean native UI",
    family: '-apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif',
  },
  {
    id: "rounded",
    label: "Rounded",
    sample: "Soft friendly feel",
    family: 'ui-rounded, "SF Pro Rounded", sans-serif',
  },
  {
    id: "serif",
    label: "Editorial",
    sample: "Classic high contrast",
    family: '"New York", ui-serif, Georgia, serif',
  },
  {
    id: "mono",
    label: "Monospace",
    sample: "Technical terminal",
    family: '"SF Mono", ui-monospace, Menlo, monospace',
  },
];

export function SettingsPage({
  settings,
  webhooks,
  updateInfo,
  onUpdateInfo,
  onChangeSettings,
  onClearCache,
  onRefresh,
}: SettingsPageProps) {
  const [cacheCleared, setCacheCleared] = useState(false);
  const [hookName, setHookName] = useState("");
  const [hookKind, setHookKind] = useState<WebhookKind>("discord");
  const [hookUrl, setHookUrl] = useState("");
  const [hookSev, setHookSev] = useState<"critical" | "high">("high");
  const [hookMsg, setHookMsg] = useState<string | null>(null);
  const [autostart, setAutostart] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateError, setUpdateError] = useState<string | null>(null);

  useEffect(() => {
    void api.getAutostartEnabled().then(setAutostart);
  }, []);

  const handleToggleAutostart = async () => {
    try {
      const next = await api.setAutostartEnabled(!autostart);
      setAutostart(next);
    } catch {
      // Ignore in non-packaged environments if unavailable
    }
  };

  const patch = async (partial: Partial<AppSettings>) => {
    await onChangeSettings({ ...settings, ...partial });
  };

  const handleAddWebhook = async (e: React.FormEvent) => {
    e.preventDefault();
    setHookMsg(null);
    try {
      await api.addWebhook(hookName, hookKind, hookUrl, hookSev);
      setHookName("");
      setHookUrl("");
      setHookMsg("Webhook saved securely in OS Keychain!");
      onRefresh();
    } catch (err) {
      setHookMsg(String(err));
    }
  };

  const handleTestWebhook = async (id: string) => {
    setHookMsg(null);
    try {
      const msg = await api.testWebhook(id);
      setHookMsg(msg);
    } catch (err) {
      setHookMsg(String(err));
    }
  };

  const handleClear = async () => {
    await onClearCache();
    setCacheCleared(true);
    setTimeout(() => setCacheCleared(false), 2000);
  };

  return (
    <div className="max-w-7xl mx-auto space-y-5">
      {/* Header Tile */}
      <div className="bento-tile p-6">
        <h1 className="text-2xl font-bold tracking-tight">
          Personalize &amp; Settings
        </h1>
        <p
          style={{ color: "var(--text-secondary)" }}
          className="text-sm mt-1"
        >
          Changes apply immediately and are saved locally in SQLite.
        </p>
      </div>

      {/* Personalization Bento Grid */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        {/* Theme & Accent Tile */}
        <div className="lg:col-span-6 bento-tile p-6 space-y-6">
          <div className="flex items-center gap-2.5 text-base font-bold">
            <Palette
              style={{ color: "var(--accent)" }}
              className="w-5 h-5"
            />
            Theme &amp; Accent Color
          </div>

          {/* Theme Mode */}
          <div className="space-y-2.5">
            <div
              style={{ color: "var(--text-secondary)" }}
              className="text-xs font-semibold uppercase tracking-wider"
            >
              Appearance Mode
            </div>
            <div className="grid grid-cols-3 gap-3">
              {(
                [
                  { id: "light" as ThemeMode, label: "Light", icon: Sun },
                  { id: "dark" as ThemeMode, label: "Dark", icon: Moon },
                  { id: "system" as ThemeMode, label: "System", icon: Monitor },
                ] as const
              ).map((t) => {
                const Icon = t.icon;
                const active = settings.theme === t.id;
                return (
                  <button
                    key={t.id}
                    onClick={() => patch({ theme: t.id })}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--accent-soft)",
                            color: "var(--accent)",
                            boxShadow: "inset 0 0 0 2px var(--accent)",
                          }
                        : undefined
                    }
                    className={`p-4 rounded-2xl flex flex-col items-center gap-2 text-sm font-semibold cursor-pointer ${
                      active ? "" : "bento-subtile bento-interactive"
                    }`}
                  >
                    <Icon className="w-5 h-5" />
                    {t.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Accent Swatches */}
          <div className="space-y-2.5">
            <div
              style={{ color: "var(--text-secondary)" }}
              className="text-xs font-semibold uppercase tracking-wider"
            >
              Accent Color
            </div>
            <div className="flex items-center gap-3 flex-wrap">
              {ACCENTS.map((a) => {
                const active = settings.accent_color === a.id;
                return (
                  <button
                    key={a.id}
                    onClick={() => patch({ accent_color: a.id })}
                    title={a.label}
                    style={{
                      backgroundColor: a.swatch,
                      boxShadow: active
                        ? `0 0 0 3px var(--surface), 0 0 0 5px ${a.swatch}`
                        : undefined,
                    }}
                    className="w-10 h-10 rounded-full flex items-center justify-center text-white cursor-pointer transition-transform hover:scale-105"
                  >
                    {active && <Check className="w-4 h-4 stroke-[3]" />}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Surface Style */}
          <div className="space-y-2.5">
            <div
              style={{ color: "var(--text-secondary)" }}
              className="text-xs font-semibold uppercase tracking-wider"
            >
              Bento Surface Style
            </div>
            <div className="grid grid-cols-2 gap-3">
              {(
                [
                  {
                    id: "soft" as CardStyle,
                    label: "Soft Bento",
                    desc: "Borderless tonal tiles (default)",
                  },
                  {
                    id: "crisp" as CardStyle,
                    label: "Crisp Bento",
                    desc: "Adds a subtle hairline edge",
                  },
                ] as const
              ).map((s) => {
                const active = settings.card_style === s.id;
                return (
                  <button
                    key={s.id}
                    onClick={() => patch({ card_style: s.id })}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--accent-soft)",
                            color: "var(--accent)",
                            boxShadow: "inset 0 0 0 2px var(--accent)",
                          }
                        : undefined
                    }
                    className={`p-4 rounded-2xl text-left cursor-pointer ${
                      active ? "" : "bento-subtile bento-interactive"
                    }`}
                  >
                    <div className="text-sm font-bold">{s.label}</div>
                    <div
                      style={{
                        color: active ? "var(--accent)" : "var(--text-muted)",
                      }}
                      className="text-xs mt-0.5 opacity-90"
                    >
                      {s.desc}
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        </div>

        {/* Typography & Scale Tile */}
        <div className="lg:col-span-6 bento-tile p-6 space-y-6">
          <div className="flex items-center gap-2.5 text-base font-bold">
            <Type style={{ color: "var(--accent)" }} className="w-5 h-5" />
            UI Size &amp; Typography
          </div>

          {/* UI Scale */}
          <div className="space-y-2.5">
            <div
              style={{ color: "var(--text-secondary)" }}
              className="text-xs font-semibold uppercase tracking-wider"
            >
              Interface Size
            </div>
            <div className="grid grid-cols-3 gap-3">
              {SCALES.map((s) => {
                const active = settings.ui_scale === s.id;
                return (
                  <button
                    key={s.id}
                    onClick={() => patch({ ui_scale: s.id })}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--accent-soft)",
                            color: "var(--accent)",
                            boxShadow: "inset 0 0 0 2px var(--accent)",
                          }
                        : undefined
                    }
                    className={`p-3.5 rounded-2xl text-left cursor-pointer ${
                      active ? "" : "bento-subtile bento-interactive"
                    }`}
                  >
                    <div className="text-sm font-bold">{s.label}</div>
                    <div
                      style={{
                        color: active ? "var(--accent)" : "var(--text-muted)",
                      }}
                      className="text-xs mt-0.5 opacity-90"
                    >
                      {s.desc}
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Font Family */}
          <div className="space-y-2.5">
            <div
              style={{ color: "var(--text-secondary)" }}
              className="text-xs font-semibold uppercase tracking-wider"
            >
              Font Family
            </div>
            <div className="grid grid-cols-2 gap-3">
              {FONTS.map((f) => {
                const active = settings.font_family === f.id;
                return (
                  <button
                    key={f.id}
                    onClick={() => patch({ font_family: f.id })}
                    style={{
                      fontFamily: f.family,
                      ...(active
                        ? {
                            backgroundColor: "var(--accent-soft)",
                            color: "var(--accent)",
                            boxShadow: "inset 0 0 0 2px var(--accent)",
                          }
                        : {}),
                    }}
                    className={`p-4 rounded-2xl text-left cursor-pointer ${
                      active ? "" : "bento-subtile bento-interactive"
                    }`}
                  >
                    <div className="text-sm font-bold">{f.label}</div>
                    <div
                      style={{
                        color: active ? "var(--accent)" : "var(--text-muted)",
                      }}
                      className="text-xs mt-0.5 opacity-90"
                    >
                      {f.sample}
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </div>

      {/* Monitoring & Data Bento Tile */}
      <div className="bento-tile p-6 space-y-5">
        <div className="flex items-center gap-2.5 text-base font-bold">
          <SlidersHorizontal
            style={{ color: "var(--accent)" }}
            className="w-5 h-5"
          />
          Monitoring, Notifications &amp; Local Cache
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="bento-subtile p-4 flex items-center justify-between gap-4">
            <div>
              <div className="text-sm font-semibold">
                Background Poll Interval
              </div>
              <div style={{ color: "var(--text-muted)" }} className="text-xs">
                Automatic Cloudflare rescan schedule
              </div>
            </div>
            <BentoSelect
              ariaLabel="Background Poll Interval"
              align="right"
              className="w-40 shrink-0"
              value={String(settings.poll_interval_minutes)}
              onChange={(val) => patch({ poll_interval_minutes: Number(val) })}
              options={[
                { value: "5", label: "Every 5 min" },
                { value: "15", label: "Every 15 min" },
                { value: "30", label: "Every 30 min" },
                { value: "60", label: "Every 60 min" },
              ]}
            />
          </div>

          <div className="bento-subtile p-4 flex items-center justify-between gap-4">
            <div>
              <div className="text-sm font-semibold">
                Desktop Notifications
              </div>
              <div style={{ color: "var(--text-muted)" }} className="text-xs">
                Minimum severity to alert via OS notifications
              </div>
            </div>
            <BentoSelect
              ariaLabel="Desktop Notifications"
              align="right"
              className="w-44 shrink-0"
              value={settings.notify_min_severity}
              onChange={(val) =>
                patch({
                  notify_min_severity:
                    val as AppSettings["notify_min_severity"],
                })
              }
              options={[
                { value: "high", label: "Critical & High" },
                { value: "critical", label: "Critical only" },
                { value: "off", label: "Off" },
              ]}
            />
          </div>
          <div className="bento-subtile p-4 flex items-center justify-between gap-4">
            <div>
              <div className="text-sm font-semibold">Launch at Login</div>
              <div style={{ color: "var(--text-muted)" }} className="text-xs">
                Start FlareGuard automatically in your menu bar on boot
              </div>
            </div>
            <button
              onClick={handleToggleAutostart}
              style={
                autostart
                  ? {
                      backgroundColor: "var(--sev-ok-bg)",
                      color: "var(--sev-ok-fg)",
                    }
                  : {
                      backgroundColor: "var(--surface)",
                      color: "var(--text-secondary)",
                    }
              }
              className="px-4 py-2 rounded-xl text-xs font-bold cursor-pointer"
            >
              {autostart ? "Enabled" : "Disabled"}
            </button>
          </div>

          <div className="bento-subtile p-4 flex items-center justify-between gap-4">
            <div className="min-w-0">
              <div className="text-sm font-semibold">App Updates</div>
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-xs truncate"
              >
                {updateError
                  ? updateError
                  : updateInfo?.update_available
                  ? `v${updateInfo.latest_version} available (current: v${updateInfo.current_version})`
                  : updateInfo
                  ? `Up to date (v${updateInfo.current_version})`
                  : "Check GitHub Releases for newer versions"}
              </div>
            </div>
            <div className="flex items-center gap-2 shrink-0">
              {updateInfo?.update_available && (
                <button
                  onClick={() =>
                    void api.openExternalUrl(updateInfo.release_url)
                  }
                  className="px-3 py-2 rounded-xl text-xs font-semibold bento-btn-primary flex items-center gap-1.5 cursor-pointer"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Download
                </button>
              )}
              <button
                onClick={async () => {
                  setCheckingUpdate(true);
                  setUpdateError(null);
                  try {
                    const info = await api.checkForUpdate();
                    onUpdateInfo(info);
                  } catch (e) {
                    setUpdateError(String(e));
                  } finally {
                    setCheckingUpdate(false);
                  }
                }}
                disabled={checkingUpdate}
                className="px-3 py-2 rounded-xl text-xs font-semibold bento-btn-tonal flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
              >
                <RefreshCw
                  className={`w-3.5 h-3.5 ${
                    checkingUpdate ? "animate-spin" : ""
                  }`}
                />
                {checkingUpdate ? "Checking…" : "Check"}
              </button>
            </div>
          </div>
        </div>

        <div className="flex items-center justify-between pt-1 flex-wrap gap-3">
          <button
            onClick={handleClear}
            style={{
              backgroundColor: "var(--sev-critical-bg)",
              color: "var(--sev-critical-fg)",
            }}
            className="flex items-center gap-2 px-4 py-2.5 rounded-2xl text-sm font-semibold cursor-pointer hover:opacity-90"
          >
            <Trash2 className="w-4 h-4" />
            {cacheCleared
              ? "Local Cache Cleared!"
              : "Clear Local Inventory Cache"}
          </button>

          <button
            onClick={() => api.triggerScan()}
            className="px-4 py-2.5 rounded-2xl text-sm font-semibold bento-btn-tonal cursor-pointer"
          >
            Run Manual Rescan
          </button>
        </div>
      </div>

      {/* Alert Webhooks Bento Tile */}
      <div className="bento-tile p-6 space-y-5">
        <div>
          <div className="flex items-center gap-2.5 text-base font-bold">
            <BellRing style={{ color: "var(--accent)" }} className="w-5 h-5" />
            Alert Webhooks ({webhooks.length})
          </div>
          <p
            style={{ color: "var(--text-muted)" }}
            className="text-xs mt-1"
          >
            Forward new Critical/High Cloudflare alerts straight from your Mac to
            Discord, Slack, Telegram, Microsoft Teams, ntfy, or any webhook URL
            (stored securely in OS Keychain).
          </p>
        </div>

        <form
          onSubmit={handleAddWebhook}
          className="grid grid-cols-1 md:grid-cols-12 gap-3"
        >
          <input
            type="text"
            value={hookName}
            onChange={(e) => setHookName(e.target.value)}
            placeholder="Label (e.g. Ops Discord)"
            required
            className="md:col-span-3 bento-input px-3.5 py-2.5 text-sm"
          />
          <BentoSelect
            ariaLabel="Webhook Provider"
            className="md:col-span-2"
            value={hookKind}
            onChange={(val) => setHookKind(val as WebhookKind)}
            options={[
              { value: "discord", label: "Discord" },
              { value: "slack", label: "Slack" },
              { value: "telegram", label: "Telegram" },
              { value: "teams", label: "MS Teams" },
              { value: "ntfy", label: "ntfy" },
              { value: "generic", label: "Generic JSON" },
            ]}
          />
          <input
            type="password"
            value={hookUrl}
            onChange={(e) => setHookUrl(e.target.value)}
            placeholder="https://discord.com/api/webhooks/…"
            required
            className="md:col-span-4 bento-input px-3.5 py-2.5 text-sm font-mono"
          />
          <BentoSelect
            ariaLabel="Minimum Severity"
            align="right"
            size="sm"
            className="md:col-span-1"
            value={hookSev}
            onChange={(val) => setHookSev(val as "critical" | "high")}
            options={[
              { value: "high", label: "High+" },
              { value: "critical", label: "Crit" },
            ]}
          />
          <button
            type="submit"
            className="md:col-span-2 bento-btn-primary px-4 py-2.5 text-sm font-semibold flex items-center justify-center gap-1.5 cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            Add
          </button>
        </form>

        {hookMsg && (
          <div className="bento-subtile px-4 py-3 text-xs font-semibold">
            {hookMsg}
          </div>
        )}

        {webhooks.length > 0 && (
          <div className="space-y-2.5">
            {webhooks.map((w) => (
              <div
                key={w.id}
                className="bento-subtile px-4 py-3.5 flex items-center justify-between gap-3 flex-wrap"
              >
                <div className="flex items-center gap-2.5">
                  <span className="text-sm font-bold">{w.name}</span>
                  <span
                    style={{
                      backgroundColor: "var(--surface)",
                      color: "var(--text-secondary)",
                    }}
                    className="text-[11px] uppercase font-semibold px-2 py-0.5 rounded-full"
                  >
                    {w.kind}
                  </span>
                  <span
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs"
                  >
                    {w.min_severity}+ alerts
                  </span>
                </div>

                <div className="flex items-center gap-2">
                  <button
                    onClick={() => handleTestWebhook(w.id)}
                    style={{ backgroundColor: "var(--surface)" }}
                    className="px-3 py-1.5 rounded-xl text-xs font-semibold bento-interactive flex items-center gap-1.5 cursor-pointer"
                  >
                    <Send className="w-3 h-3" />
                    Test
                  </button>
                  <button
                    onClick={async () => {
                      await api.toggleWebhook(w.id, !w.enabled);
                      onRefresh();
                    }}
                    style={
                      w.enabled
                        ? {
                            backgroundColor: "var(--sev-ok-bg)",
                            color: "var(--sev-ok-fg)",
                          }
                        : {
                            backgroundColor: "var(--surface)",
                            color: "var(--text-muted)",
                          }
                    }
                    className="px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer"
                  >
                    {w.enabled ? "Enabled" : "Paused"}
                  </button>
                  <button
                    onClick={async () => {
                      await api.removeWebhook(w.id);
                      onRefresh();
                    }}
                    style={{ color: "var(--sev-critical-fg)" }}
                    className="p-1.5 rounded-xl bento-interactive cursor-pointer"
                    title="Delete webhook"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
