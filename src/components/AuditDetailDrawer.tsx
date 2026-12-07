import { Globe, ShieldAlert, Terminal, User, X } from "lucide-react";
import type { AuditEventRecord } from "../types/flareguard";

interface AuditDetailDrawerProps {
  event: AuditEventRecord | null;
  onClose: () => void;
}

export function AuditDetailDrawer({ event, onClose }: AuditDetailDrawerProps) {
  if (!event) return null;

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
              {event.is_sensitive && (
                <span
                  style={{
                    backgroundColor: "var(--sev-high-bg)",
                    color: "var(--sev-high-fg)",
                  }}
                  className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-semibold"
                >
                  <ShieldAlert className="w-3 h-3" />
                  Sensitive Change
                </span>
              )}
              <span
                style={{
                  backgroundColor: "var(--surface-elevated)",
                  color: "var(--text-secondary)",
                }}
                className="font-mono text-xs px-2.5 py-0.5 rounded-full font-semibold"
              >
                {event.action_type}
              </span>
              <span
                style={
                  event.action_result === "failure"
                    ? {
                        backgroundColor: "var(--sev-critical-bg)",
                        color: "var(--sev-critical-fg)",
                      }
                    : {
                        backgroundColor: "var(--sev-ok-bg)",
                        color: "var(--sev-ok-fg)",
                      }
                }
                className="text-xs px-2.5 py-0.5 rounded-full capitalize font-semibold"
              >
                {event.action_result}
              </span>
            </div>
            <h2 className="text-lg font-bold leading-snug">{event.summary}</h2>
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
          <div className="grid grid-cols-2 gap-3">
            <div className="bento-subtile p-3.5 space-y-1">
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-xs flex items-center gap-1.5"
              >
                <User className="w-3.5 h-3.5" /> Actor
              </div>
              <div className="font-mono text-xs font-semibold break-all">
                {event.actor_email}
              </div>
            </div>

            <div className="bento-subtile p-3.5 space-y-1">
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-xs flex items-center gap-1.5"
              >
                <Globe className="w-3.5 h-3.5" /> Source IP &amp; Interface
              </div>
              <div className="font-mono text-xs font-semibold">
                {event.actor_ip ?? "—"} • {event.interface ?? "Unknown"}
              </div>
            </div>

            <div className="bento-subtile p-3.5 space-y-1">
              <div style={{ color: "var(--text-muted)" }} className="text-xs">
                Account &amp; Resource
              </div>
              <div className="text-xs font-semibold truncate">
                {event.account_name} / {event.resource_name ?? event.resource_type}
              </div>
            </div>

            <div className="bento-subtile p-3.5 space-y-1">
              <div style={{ color: "var(--text-muted)" }} className="text-xs">
                Timestamp
              </div>
              <div className="text-xs font-semibold">
                {event.occurred_at
                  ? new Date(event.occurred_at).toLocaleString()
                  : "—"}
              </div>
            </div>
          </div>

          {/* Before / After Diff */}
          <section className="space-y-2.5">
            <h3
              style={{ color: "var(--text-muted)" }}
              className="text-xs font-bold uppercase tracking-wider flex items-center gap-1.5"
            >
              <Terminal className="w-3.5 h-3.5" />
              Before → After Diff
            </h3>

            {!event.old_value && !event.new_value ? (
              <div
                style={{ color: "var(--text-muted)" }}
                className="bento-subtile p-4 text-xs"
              >
                Cloudflare did not attach field-level old/new values for this
                event.
              </div>
            ) : (
              <div className="space-y-3">
                {event.old_value && (
                  <div
                    style={{ backgroundColor: "var(--sev-critical-bg)" }}
                    className="p-4 rounded-2xl space-y-1"
                  >
                    <div
                      style={{ color: "var(--sev-critical-fg)" }}
                      className="text-[11px] font-bold uppercase tracking-wider"
                    >
                      Before (Old Value)
                    </div>
                    <pre className="font-mono text-xs whitespace-pre-wrap break-all overflow-x-auto">
                      {event.old_value}
                    </pre>
                  </div>
                )}

                {event.new_value && (
                  <div
                    style={{ backgroundColor: "var(--sev-ok-bg)" }}
                    className="p-4 rounded-2xl space-y-1"
                  >
                    <div
                      style={{ color: "var(--sev-ok-fg)" }}
                      className="text-[11px] font-bold uppercase tracking-wider"
                    >
                      After (New Value)
                    </div>
                    <pre className="font-mono text-xs whitespace-pre-wrap break-all overflow-x-auto">
                      {event.new_value}
                    </pre>
                  </div>
                )}
              </div>
            )}
          </section>
        </div>
      </div>
    </div>
  );
}
