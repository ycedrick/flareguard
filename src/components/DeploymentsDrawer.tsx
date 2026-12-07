import { useEffect, useState } from "react";
import { CheckCircle2, History, RotateCcw, X } from "lucide-react";
import { api } from "../lib/tauri";
import type { WorkerDeploymentRecord } from "../types/flareguard";

interface DeploymentsDrawerProps {
  target: { accountId: string; scriptName: string } | null;
  onClose: () => void;
  onRolledBack: () => void;
}

export function DeploymentsDrawer({
  target,
  onClose,
  onRolledBack,
}: DeploymentsDrawerProps) {
  const [deployments, setDeployments] = useState<WorkerDeploymentRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [confirmVersion, setConfirmVersion] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!target) return;
    setLoading(true);
    setError(null);
    setStatusMsg(null);
    setConfirmVersion(null);
    void api
      .listWorkerDeployments(target.accountId, target.scriptName)
      .then(setDeployments)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, [target]);

  if (!target) return null;

  const handleConfirmRollback = async () => {
    if (!confirmVersion) return;
    setBusy(true);
    setError(null);
    try {
      const msg = await api.rollbackWorkerDeployment(
        target.accountId,
        target.scriptName,
        confirmVersion
      );
      setStatusMsg(msg);
      setConfirmVersion(null);
      onRolledBack();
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
        <div className="px-6 pt-5 pb-4 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3 min-w-0">
            <div
              style={{
                backgroundColor: "var(--accent-soft)",
                color: "var(--accent)",
              }}
              className="w-10 h-10 rounded-2xl flex items-center justify-center shrink-0"
            >
              <History className="w-5 h-5" />
            </div>
            <div className="min-w-0">
              <h2 className="text-base font-bold font-mono truncate">
                {target.scriptName}
              </h2>
              <div style={{ color: "var(--text-muted)" }} className="text-xs">
                Deployment Timeline &amp; 1-Click Rollback
              </div>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-2 rounded-xl bento-btn-tonal cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-6 pb-6 space-y-3">
          {statusMsg && (
            <div
              style={{
                backgroundColor: "var(--sev-ok-bg)",
                color: "var(--sev-ok-fg)",
              }}
              className="p-3.5 rounded-2xl text-xs font-semibold flex items-center gap-2"
            >
              <CheckCircle2 className="w-4 h-4 shrink-0" />
              {statusMsg}
            </div>
          )}

          {error && (
            <div
              style={{
                backgroundColor: "var(--sev-critical-bg)",
                color: "var(--sev-critical-fg)",
              }}
              className="p-3.5 rounded-2xl text-xs font-semibold"
            >
              {error}
            </div>
          )}

          {confirmVersion && (
            <div
              style={{ backgroundColor: "var(--accent-soft)" }}
              className="p-4 rounded-2xl space-y-3"
            >
              <div
                style={{ color: "var(--accent)" }}
                className="text-xs font-bold uppercase tracking-wider"
              >
                Dry-Run Rollback Confirmation
              </div>
              <div className="text-sm font-semibold">
                Route 100% traffic of{" "}
                <span className="font-mono">{target.scriptName}</span> back to
                version <span className="font-mono">{confirmVersion}</span>?
              </div>
              <div
                style={{ color: "var(--text-secondary)" }}
                className="text-xs"
              >
                Requires optional scope: <strong>Workers Scripts: Edit</strong>.
                Action will be recorded in Remediation History.
              </div>
              <div className="flex items-center gap-2">
                <button
                  onClick={() => setConfirmVersion(null)}
                  className="flex-1 py-2 rounded-xl text-xs font-semibold bento-btn-tonal cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  onClick={handleConfirmRollback}
                  disabled={busy}
                  className="flex-1 py-2 rounded-xl text-xs font-semibold bento-btn-primary disabled:opacity-50 cursor-pointer"
                >
                  {busy ? "Rolling back…" : "Confirm Rollback"}
                </button>
              </div>
            </div>
          )}

          {loading ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="bento-subtile p-8 text-center text-sm"
            >
              Loading deployment history…
            </div>
          ) : deployments.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="bento-subtile p-8 text-center text-sm"
            >
              No deployments found for this Worker.
            </div>
          ) : (
            deployments.map((dep) => (
              <div
                key={dep.id}
                className="bento-subtile p-4 flex items-center justify-between gap-3"
              >
                <div className="min-w-0 space-y-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="font-mono text-xs font-bold">
                      {dep.version_id}
                    </span>
                    {dep.is_active && (
                      <span
                        style={{
                          backgroundColor: "var(--sev-ok-bg)",
                          color: "var(--sev-ok-fg)",
                        }}
                        className="text-[10px] uppercase font-bold px-2 py-0.5 rounded-full"
                      >
                        Live ({dep.percentage}%)
                      </span>
                    )}
                    <span
                      style={{
                        backgroundColor: "var(--surface)",
                        color: "var(--text-muted)",
                      }}
                      className="text-[10px] font-mono px-2 py-0.5 rounded-full"
                    >
                      {dep.source}
                    </span>
                  </div>
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs"
                  >
                    {dep.author_email} •{" "}
                    {dep.created_on
                      ? new Date(dep.created_on).toLocaleString()
                      : "—"}
                  </div>
                </div>

                {!dep.is_active && (
                  <button
                    onClick={() => setConfirmVersion(dep.version_id)}
                    style={{ backgroundColor: "var(--surface)" }}
                    className="px-3 py-1.5 rounded-xl text-xs font-semibold bento-interactive flex items-center gap-1.5 cursor-pointer shrink-0"
                  >
                    <RotateCcw className="w-3.5 h-3.5" />
                    Rollback
                  </button>
                )}
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
