import { useState } from "react";
import { Download, Save, Sliders, Upload } from "lucide-react";
import { BentoSelect } from "../components/BentoSelect";
import { SeverityBadge } from "../components/SeverityBadge";
import { api } from "../lib/tauri";
import type {
  PolicyConfig,
  RuleDefinition,
  Severity,
} from "../types/flareguard";

interface RulesPageProps {
  rules: RuleDefinition[];
  policy: PolicyConfig;
  onUpdatePolicy: (next: PolicyConfig) => Promise<void>;
  onRefresh: () => void;
}

export function RulesPage({
  rules,
  policy,
  onUpdatePolicy,
  onRefresh,
}: RulesPageProps) {
  const [cat, setCat] = useState<"all" | "security" | "runtime" | "drift">(
    "all"
  );
  const [draft, setDraft] = useState<PolicyConfig>(policy);
  const [saving, setSaving] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const filtered = rules.filter((r) => cat === "all" || r.category === cat);

  const handleSaveThresholds = async () => {
    setSaving(true);
    setStatusMsg(null);
    try {
      await onUpdatePolicy(draft);
      setStatusMsg("Policy saved and rescanned!");
    } catch (e) {
      setStatusMsg(`Failed to save: ${String(e)}`);
    } finally {
      setSaving(false);
    }
  };

  const handleToggleRule = async (ruleId: string) => {
    const disabled = draft.disabled_rules.includes(ruleId)
      ? draft.disabled_rules.filter((id) => id !== ruleId)
      : [...draft.disabled_rules, ruleId];
    const next = { ...draft, disabled_rules: disabled };
    setDraft(next);
    await onUpdatePolicy(next);
  };

  const handleSeverityOverride = async (
    ruleId: string,
    defaultSev: Severity,
    chosen: string
  ) => {
    const overrides = { ...draft.severity_overrides };
    if (chosen === defaultSev) {
      delete overrides[ruleId];
    } else {
      overrides[ruleId] = chosen as Severity;
    }
    const next = { ...draft, severity_overrides: overrides };
    setDraft(next);
    await onUpdatePolicy(next);
  };

  const handleExportPolicy = async () => {
    setStatusMsg(null);
    const dest = await api.pickPolicySavePath();
    if (!dest) return;
    await api.exportPolicyPack(dest);
    setStatusMsg(`Exported Policy Pack to ${dest}`);
  };

  const handleImportPolicy = async () => {
    setStatusMsg(null);
    const src = await api.pickPolicyOpenPath();
    if (!src) return;
    try {
      const imported = await api.importPolicyPack(src);
      setDraft(imported);
      onRefresh();
      setStatusMsg(`Imported Policy Pack "${imported.name}"`);
    } catch (e) {
      setStatusMsg(String(e));
    }
  };

  return (
    <div className="max-w-7xl mx-auto space-y-5">
      {/* Header Tile */}
      <div className="bento-tile p-6 flex items-center justify-between gap-4 flex-wrap">
        <div>
          <h1 className="text-2xl font-bold tracking-tight">
            Audit Rules &amp; Custom Policy Pack ({rules.length})
          </h1>
          <p
            style={{ color: "var(--text-secondary)" }}
            className="text-sm mt-1"
          >
            Customize alert thresholds, enable/disable individual rules,
            override severities, or share Policy Packs as JSON.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={handleImportPolicy}
            className="flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bento-btn-tonal cursor-pointer"
          >
            <Upload className="w-3.5 h-3.5" />
            Import JSON
          </button>
          <button
            onClick={handleExportPolicy}
            className="flex items-center gap-1.5 px-3.5 py-2 text-xs font-semibold bento-btn-tonal cursor-pointer"
          >
            <Download className="w-3.5 h-3.5" />
            Export JSON
          </button>
        </div>
      </div>

      {/* Policy Thresholds Bento Tile */}
      <div className="bento-tile p-6 space-y-4">
        <div className="flex items-center justify-between gap-4 flex-wrap">
          <div className="flex items-center gap-2 text-base font-bold">
            <Sliders style={{ color: "var(--accent)" }} className="w-5 h-5" />
            Policy Thresholds — {draft.name}
          </div>

          <button
            onClick={handleSaveThresholds}
            disabled={saving}
            className="flex items-center gap-1.5 px-4 py-2 text-xs font-semibold bento-btn-primary disabled:opacity-50 cursor-pointer"
          >
            <Save className="w-3.5 h-3.5" />
            {saving ? "Applying…" : "Apply Thresholds"}
          </button>
        </div>

        <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
          {[
            {
              label: "Worker Error %",
              value: draft.thresholds.worker_error_rate_pct,
              step: "0.5",
              onChange: (v: number) =>
                setDraft({
                  ...draft,
                  thresholds: { ...draft.thresholds, worker_error_rate_pct: v },
                }),
            },
            {
              label: "D1 Storage Warn %",
              value: draft.thresholds.d1_size_warn_pct,
              step: "5",
              onChange: (v: number) =>
                setDraft({
                  ...draft,
                  thresholds: { ...draft.thresholds, d1_size_warn_pct: v },
                }),
            },
            {
              label: "Queue Backlog",
              value: draft.thresholds.queue_backlog_threshold,
              step: "100",
              onChange: (v: number) =>
                setDraft({
                  ...draft,
                  thresholds: {
                    ...draft.thresholds,
                    queue_backlog_threshold: Math.max(1, Math.round(v)),
                  },
                }),
            },
            {
              label: "Token Expiry (days)",
              value: draft.thresholds.token_expiry_warn_days,
              step: "1",
              onChange: (v: number) =>
                setDraft({
                  ...draft,
                  thresholds: {
                    ...draft.thresholds,
                    token_expiry_warn_days: Math.max(1, Math.round(v)),
                  },
                }),
            },
            {
              label: "Monthly Budget ($)",
              value: draft.thresholds.monthly_budget_usd,
              step: "5",
              onChange: (v: number) =>
                setDraft({
                  ...draft,
                  thresholds: { ...draft.thresholds, monthly_budget_usd: v },
                }),
            },
          ].map((field) => (
            <label key={field.label} className="bento-subtile p-3 space-y-1.5">
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-[11px] font-semibold"
              >
                {field.label}
              </div>
              <input
                type="number"
                step={field.step}
                value={field.value}
                onChange={(e) => field.onChange(Number(e.target.value))}
                style={{ backgroundColor: "var(--surface)" }}
                className="w-full bento-input px-2.5 py-1.5 text-sm font-mono font-bold"
              />
            </label>
          ))}
        </div>

        {statusMsg && (
          <div
            style={{
              backgroundColor: "var(--sev-ok-bg)",
              color: "var(--sev-ok-fg)",
            }}
            className="px-4 py-2.5 rounded-2xl text-xs font-semibold"
          >
            {statusMsg}
          </div>
        )}
      </div>

      {/* Category Filter Pills */}
      <div className="flex items-center justify-between">
        <div
          style={{ backgroundColor: "var(--surface)" }}
          className="p-1 rounded-2xl inline-flex items-center gap-1"
        >
          {(
            [
              { id: "all", label: "All Rules" },
              { id: "security", label: "Security" },
              { id: "runtime", label: "Runtime" },
              { id: "drift", label: "Drift" },
            ] as const
          ).map((item) => {
            const active = cat === item.id;
            return (
              <button
                key={item.id}
                onClick={() => setCat(item.id)}
                style={
                  active
                    ? {
                        backgroundColor: "var(--accent-soft)",
                        color: "var(--accent)",
                      }
                    : { color: "var(--text-secondary)" }
                }
                className="px-3.5 py-1.5 rounded-xl text-xs font-semibold cursor-pointer transition-colors"
              >
                {item.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Rule Cards */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {filtered.map((r) => {
          const disabled = draft.disabled_rules.includes(r.id);
          const effectiveSev = draft.severity_overrides[r.id] ?? r.severity;
          return (
            <div
              key={r.id}
              className={`bento-tile p-5 space-y-3 transition-opacity ${
                disabled ? "opacity-50" : ""
              }`}
            >
              <div className="flex items-center justify-between gap-2 flex-wrap">
                <div className="flex items-center gap-2 flex-wrap">
                  <span className="font-mono text-xs font-bold">{r.id}</span>
                  <SeverityBadge severity={effectiveSev} />
                  <span
                    style={{
                      backgroundColor: "var(--surface-elevated)",
                      color: "var(--text-secondary)",
                    }}
                    className="text-xs px-2.5 py-0.5 rounded-full capitalize font-medium"
                  >
                    {r.category}
                  </span>
                </div>

                <div className="flex items-center gap-2">
                  <BentoSelect
                    ariaLabel="Override severity"
                    size="sm"
                    align="right"
                    className="w-28"
                    value={effectiveSev}
                    onChange={(val) =>
                      handleSeverityOverride(r.id, r.severity, val)
                    }
                    options={[
                      { value: "critical", label: "Critical" },
                      { value: "high", label: "High" },
                      { value: "medium", label: "Medium" },
                      { value: "warning", label: "Warning" },
                    ]}
                  />

                  <button
                    onClick={() => handleToggleRule(r.id)}
                    style={
                      disabled
                        ? {
                            backgroundColor: "var(--surface-elevated)",
                            color: "var(--text-muted)",
                          }
                        : {
                            backgroundColor: "var(--sev-ok-bg)",
                            color: "var(--sev-ok-fg)",
                          }
                    }
                    className="px-2.5 py-1 rounded-xl text-xs font-semibold cursor-pointer"
                  >
                    {disabled ? "Off" : "On"}
                  </button>
                </div>
              </div>

              <div className="text-base font-bold leading-snug">{r.title}</div>
              <p
                style={{ color: "var(--text-secondary)" }}
                className="text-sm leading-relaxed"
              >
                {r.description}
              </p>
            </div>
          );
        })}
      </div>
    </div>
  );
}
