import { useEffect, useState } from "react";
import {
  Clock,
  ExternalLink,
  EyeOff,
  RotateCcw,
  ShieldCheck,
  Wand2,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { FindingRecord, RemediationPreview } from "../types/flareguard";
import { SeverityBadge } from "./SeverityBadge";

interface FindingDetailDrawerProps {
  finding: FindingRecord | null;
  onClose: () => void;
  onUpdated: () => void;
}

const AUTO_FIX_RULES = new Set([
  "CF-SEC-001",
  "CF-SEC-002",
  "CF-SEC-003",
  "CF-SEC-004",
  "CF-SEC-005",
  "CF-SEC-006",
  "CF-SEC-008",
]);

export function FindingDetailDrawer({
  finding,
  onClose,
  onUpdated,
}: FindingDetailDrawerProps) {
  const [ignoreMode, setIgnoreMode] = useState(false);
  const [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [successMsg, setSuccessMsg] = useState<string | null>(null);
  const [preview, setPreview] = useState<RemediationPreview | null>(null);

  useEffect(() => {
    setPreview(null);
    setError(null);
    setSuccessMsg(null);
    setIgnoreMode(false);
    setReason("");
  }, [finding?.fingerprint]);

  if (!finding) return null;

  const supportsAutoFix =
    AUTO_FIX_RULES.has(finding.rule_id) && !finding.triage_status;

  const handleLoadPreview = async () => {
    setBusy(true);
    setError(null);
    try {
      const p = await api.previewRemediation(finding.fingerprint);
      setPreview(p);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleApplyFix = async () => {
    setBusy(true);
    setError(null);
    try {
      const res = await api.applyRemediation(finding.fingerprint);
      setSuccessMsg(res.message);
      setPreview(null);
      onUpdated();
      setTimeout(() => onClose(), 1100);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleSnooze = async (hours: number) => {
    setBusy(true);
    setError(null);
    try {
      await api.snoozeFinding(finding.fingerprint, hours);
      onUpdated();
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleIgnore = async () => {
    if (!reason.trim()) {
      setError("Please add a brief reason for ignoring this finding.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await api.ignoreFinding(finding.fingerprint, reason.trim());
      setReason("");
      setIgnoreMode(false);
      onUpdated();
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleReopen = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.reopenFinding(finding.fingerprint);
      onUpdated();
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      style={{ backgroundColor: "var(--drawer-backdrop)" }}
      className="fixed inset-0 z-50 flex justify-end p-4 backdrop-blur-xs"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-xl bento-tile h-full flex flex-col overflow-hidden">
        {/* Header */}
        <div className="px-6 pt-6 pb-4 flex items-start justify-between gap-4">
          <div className="space-y-2 min-w-0">
            <div className="flex items-center gap-2 flex-wrap">
              <SeverityBadge severity={finding.severity} />
              <span
                style={{ color: "var(--text-muted)" }}
                className="font-mono text-xs font-semibold"
              >
                {finding.rule_id}
              </span>
              <span
                style={{
                  backgroundColor: "var(--surface-elevated)",
                  color: "var(--text-secondary)",
                }}
                className="text-xs px-2.5 py-0.5 rounded-full capitalize font-medium"
              >
                {finding.category}
              </span>
            </div>
            <h2 className="text-lg font-bold leading-snug">{finding.title}</h2>
          </div>

          <button
            onClick={onClose}
            className="p-2 rounded-xl bento-btn-tonal cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto px-6 pb-6 space-y-5 text-sm">
          {/* Metadata Bento Mini-Grid */}
          <div className="grid grid-cols-2 gap-3">
            {[
              { label: "Account", value: finding.account_name, mono: false },
              {
                label: "App Group",
                value: finding.app_name ?? "Account-level",
                mono: false,
              },
              { label: "Resource", value: finding.resource_name, mono: true },
              {
                label: "Resource Type",
                value: finding.resource_type.toUpperCase(),
                mono: false,
              },
            ].map((item) => (
              <div key={item.label} className="bento-subtile p-3.5">
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="text-xs font-medium"
                >
                  {item.label}
                </div>
                <div
                  className={`text-sm font-semibold mt-1 truncate ${
                    item.mono ? "font-mono text-xs" : ""
                  }`}
                >
                  {item.value}
                </div>
              </div>
            ))}
          </div>

          {finding.triage_status && (
            <div
              style={{
                backgroundColor: "var(--sev-medium-bg)",
                color: "var(--sev-medium-fg)",
              }}
              className="p-4 rounded-2xl text-sm space-y-1"
            >
              <div className="font-bold uppercase tracking-wider text-xs">
                Currently {finding.triage_status}
              </div>
              {finding.triage_reason && (
                <div>Reason: {finding.triage_reason}</div>
              )}
              {finding.snoozed_until && (
                <div>
                  Until: {new Date(finding.snoozed_until).toLocaleString()}
                </div>
              )}
            </div>
          )}

          <section className="space-y-1.5">
            <h3
              style={{ color: "var(--text-muted)" }}
              className="text-xs font-bold uppercase tracking-wider"
            >
              What&apos;s Wrong
            </h3>
            <p
              style={{ color: "var(--text-secondary)" }}
              className="leading-relaxed"
            >
              {finding.description}
            </p>
          </section>

          <section className="space-y-1.5">
            <h3
              style={{ color: "var(--text-muted)" }}
              className="text-xs font-bold uppercase tracking-wider"
            >
              Why It Matters
            </h3>
            <p
              style={{ color: "var(--text-secondary)" }}
              className="leading-relaxed"
            >
              {finding.why_it_matters}
            </p>
          </section>

          <section className="space-y-2">
            <h3
              style={{ color: "var(--sev-ok-fg)" }}
              className="text-xs font-bold uppercase tracking-wider flex items-center gap-1.5"
            >
              <ShieldCheck className="w-4 h-4" />
              How To Fix
            </h3>
            <div className="bento-subtile p-4 leading-relaxed font-mono text-xs">
              {finding.remediation}
            </div>
          </section>

          {/* 1-Click Dry-Run Diff Preview Card */}
          {preview && preview.supported && (
            <div
              style={{
                backgroundColor: "var(--accent-soft)",
              }}
              className="p-4 rounded-2xl space-y-3"
            >
              <div className="flex items-center justify-between gap-2">
                <span
                  style={{ color: "var(--accent)" }}
                  className="text-xs font-bold uppercase tracking-wider flex items-center gap-1.5"
                >
                  <Wand2 className="w-3.5 h-3.5" />
                  Dry-Run Diff Preview
                </span>
                <button
                  onClick={() => setPreview(null)}
                  className="text-xs opacity-75 hover:opacity-100 cursor-pointer"
                >
                  Cancel
                </button>
              </div>

              <div className="text-sm font-bold">{preview.title}</div>

              <div
                style={{ backgroundColor: "var(--surface)" }}
                className="p-3 rounded-xl font-mono text-xs space-y-1.5"
              >
                <div style={{ color: "var(--text-muted)" }}>
                  {preview.http_method} {preview.endpoint}
                </div>
                <div style={{ color: "var(--sev-critical-fg)" }}>
                  - {preview.current_state}
                </div>
                <div style={{ color: "var(--sev-ok-fg)" }}>
                  + {preview.proposed_state}
                </div>
              </div>

              <div
                style={{ color: "var(--text-secondary)" }}
                className="text-xs space-y-1"
              >
                <div>
                  <strong>Required Scope:</strong> {preview.required_scope}
                </div>
                <div>{preview.reversible_note}</div>
              </div>

              <button
                onClick={handleApplyFix}
                disabled={busy}
                className="w-full py-2.5 px-4 text-sm font-semibold bento-btn-primary disabled:opacity-50 cursor-pointer"
              >
                {busy ? "Applying Fix…" : "Confirm & Apply Fix"}
              </button>
            </div>
          )}

          {ignoreMode && (
            <div className="bento-subtile p-4 space-y-3">
              <label className="block text-sm font-semibold">
                Why is this safe to ignore?
              </label>
              <input
                type="text"
                value={reason}
                onChange={(e) => setReason(e.target.value)}
                placeholder="e.g. Public R2 bucket for user avatars"
                style={{ backgroundColor: "var(--surface)" }}
                className="w-full bento-input px-3.5 py-2.5 text-sm"
              />
              <div className="flex justify-end gap-2">
                <button
                  onClick={() => setIgnoreMode(false)}
                  className="px-3.5 py-2 rounded-xl text-sm font-medium bento-btn-tonal cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  onClick={handleIgnore}
                  disabled={busy}
                  className="px-4 py-2 rounded-xl text-sm font-semibold bento-btn-primary disabled:opacity-50 cursor-pointer"
                >
                  Save Ignore Rule
                </button>
              </div>
            </div>
          )}

          {successMsg && (
            <div
              style={{
                backgroundColor: "var(--sev-ok-bg)",
                color: "var(--sev-ok-fg)",
              }}
              className="p-3.5 rounded-2xl text-sm font-semibold"
            >
              {successMsg}
            </div>
          )}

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

        {/* Footer Actions */}
        <div
          style={{ backgroundColor: "var(--surface-elevated)" }}
          className="px-6 py-4 space-y-2.5"
        >
          <div className="flex items-center gap-2">
            {supportsAutoFix && !preview && (
              <button
                onClick={handleLoadPreview}
                disabled={busy}
                className="flex-1 flex items-center justify-center gap-2 px-4 py-2.5 text-sm font-semibold bento-btn-primary cursor-pointer"
              >
                <Wand2 className="w-4 h-4" />
                1-Click Fix (Dry Run)
              </button>
            )}

            <button
              onClick={() => api.openExternalUrl(finding.dashboard_url)}
              className={`flex-1 flex items-center justify-center gap-2 px-4 py-2.5 text-sm font-semibold cursor-pointer ${
                supportsAutoFix && !preview
                  ? "bento-btn-tonal"
                  : "bento-btn-primary"
              }`}
              style={
                supportsAutoFix && !preview
                  ? { backgroundColor: "var(--surface)" }
                  : undefined
              }
            >
              <ExternalLink className="w-4 h-4" />
              Cloudflare Dashboard
            </button>
          </div>

          <div className="flex items-center gap-2">
            {finding.triage_status ? (
              <button
                onClick={handleReopen}
                disabled={busy}
                style={{ backgroundColor: "var(--surface)" }}
                className="flex-1 flex items-center justify-center gap-2 px-3 py-2.5 rounded-xl text-sm font-medium bento-interactive cursor-pointer"
              >
                <RotateCcw className="w-4 h-4" />
                Reopen Finding
              </button>
            ) : (
              <>
                <button
                  onClick={() => handleSnooze(24)}
                  disabled={busy}
                  style={{ backgroundColor: "var(--surface)" }}
                  className="flex-1 flex items-center justify-center gap-1.5 px-3 py-2.5 rounded-xl text-sm font-medium bento-interactive cursor-pointer"
                >
                  <Clock className="w-4 h-4" />
                  Snooze 24h
                </button>
                <button
                  onClick={() => handleSnooze(24 * 7)}
                  disabled={busy}
                  style={{ backgroundColor: "var(--surface)" }}
                  className="flex-1 flex items-center justify-center gap-1.5 px-3 py-2.5 rounded-xl text-sm font-medium bento-interactive cursor-pointer"
                >
                  <Clock className="w-4 h-4" />
                  Snooze 7d
                </button>
                <button
                  onClick={() => setIgnoreMode(true)}
                  disabled={busy}
                  style={{ backgroundColor: "var(--surface)" }}
                  className="flex-1 flex items-center justify-center gap-1.5 px-3 py-2.5 rounded-xl text-sm font-medium bento-interactive cursor-pointer"
                >
                  <EyeOff className="w-4 h-4" />
                  Ignore…
                </button>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
