import { useEffect, useMemo, useRef, useState } from "react";
import {
  Copy,
  Pause,
  Play,
  Radio,
  Search,
  Terminal,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { TailLogEvent } from "../types/flareguard";

interface LiveTailDrawerProps {
  target: { accountId: string; scriptName: string } | null;
  onClose: () => void;
}

export function LiveTailDrawer({ target, onClose }: LiveTailDrawerProps) {
  const [events, setEvents] = useState<TailLogEvent[]>([]);
  const [paused, setPaused] = useState(false);
  const [errorsOnly, setErrorsOnly] = useState(false);
  const [search, setSearch] = useState("");
  const [statusMsg, setStatusMsg] = useState("Connecting…");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const pausedRef = useRef(paused);
  pausedRef.current = paused;

  useEffect(() => {
    if (!target) return;

    setEvents([]);
    setErrorMsg(null);
    setStatusMsg(`Starting live tail for ${target.scriptName}…`);

    let unlistenEv: (() => void) | undefined;
    let unlistenStatus: (() => void) | undefined;

    void (async () => {
      unlistenEv = await api.onTailEvent((ev) => {
        if (!pausedRef.current) {
          setEvents((prev) => [ev, ...prev].slice(0, 200));
        }
      });
      unlistenStatus = await api.onTailStatus((st) => {
        setStatusMsg(st.message);
      });
      try {
        await api.startWorkerTail(target.accountId, target.scriptName);
      } catch (e) {
        setErrorMsg(String(e));
      }
    })();

    return () => {
      unlistenEv?.();
      unlistenStatus?.();
      void api.stopWorkerTail();
    };
  }, [target]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return events.filter((ev) => {
      const isErr =
        ev.outcome !== "ok" ||
        (ev.status !== null && ev.status >= 400) ||
        ev.exceptions.length > 0 ||
        ev.logs.some((l) => l.level === "error");
      if (errorsOnly && !isErr) return false;
      if (q) {
        const hay =
          `${ev.method} ${ev.url} ${ev.outcome} ${ev.logs.map((l) => l.message).join(" ")} ${ev.exceptions.join(" ")}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }, [events, errorsOnly, search]);

  if (!target) return null;

  const handleCopyJson = async () => {
    await navigator.clipboard.writeText(JSON.stringify(filtered, null, 2));
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div
      style={{ backgroundColor: "var(--drawer-backdrop)" }}
      className="fixed inset-0 z-50 flex justify-end p-4 backdrop-blur-xs"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-3xl bento-tile h-full flex flex-col overflow-hidden">
        {/* Header */}
        <div className="px-6 pt-5 pb-4 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3 min-w-0">
            <div
              style={{
                backgroundColor: paused
                  ? "var(--surface-elevated)"
                  : "var(--sev-ok-bg)",
                color: paused ? "var(--text-muted)" : "var(--sev-ok-fg)",
              }}
              className="w-10 h-10 rounded-2xl flex items-center justify-center shrink-0"
            >
              <Radio className={`w-5 h-5 ${paused ? "" : "animate-pulse"}`} />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <h2 className="text-base font-bold font-mono truncate">
                  {target.scriptName}
                </h2>
                <span
                  style={{
                    backgroundColor: "var(--accent-soft)",
                    color: "var(--accent)",
                  }}
                  className="text-[11px] font-bold uppercase px-2 py-0.5 rounded-full"
                >
                  Live Tail
                </span>
              </div>
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-xs truncate mt-0.5"
              >
                {statusMsg}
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

        {/* Toolbar */}
        <div className="px-6 pb-3 flex items-center justify-between gap-2.5 flex-wrap">
          <div className="relative flex-1 min-w-48">
            <Search
              style={{ color: "var(--text-muted)" }}
              className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2"
            />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter URL, console log, or exception…"
              className="w-full bento-input pl-8 pr-3 py-2 text-xs"
            />
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={() => setErrorsOnly(!errorsOnly)}
              style={
                errorsOnly
                  ? {
                      backgroundColor: "var(--sev-critical-bg)",
                      color: "var(--sev-critical-fg)",
                    }
                  : undefined
              }
              className={`px-3 py-2 rounded-xl text-xs font-semibold cursor-pointer ${
                errorsOnly ? "" : "bento-btn-tonal"
              }`}
            >
              Errors Only
            </button>

            <button
              onClick={() => setPaused(!paused)}
              className="px-3 py-2 rounded-xl text-xs font-semibold bento-btn-tonal flex items-center gap-1.5 cursor-pointer"
            >
              {paused ? (
                <>
                  <Play className="w-3.5 h-3.5" /> Resume
                </>
              ) : (
                <>
                  <Pause className="w-3.5 h-3.5" /> Pause
                </>
              )}
            </button>

            <button
              onClick={handleCopyJson}
              className="px-3 py-2 rounded-xl text-xs font-semibold bento-btn-tonal flex items-center gap-1.5 cursor-pointer"
            >
              <Copy className="w-3.5 h-3.5" />
              {copied ? "Copied!" : "Copy"}
            </button>

            <button
              onClick={() => setEvents([])}
              className="p-2 rounded-xl bento-btn-tonal cursor-pointer"
              title="Clear logs"
            >
              <Trash2 className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        {/* Log Stream */}
        <div className="flex-1 overflow-y-auto px-6 pb-6 space-y-2 font-mono text-xs">
          {errorMsg && (
            <div
              style={{
                backgroundColor: "var(--sev-critical-bg)",
                color: "var(--sev-critical-fg)",
              }}
              className="p-4 rounded-2xl font-sans text-sm font-medium"
            >
              {errorMsg}
            </div>
          )}

          {filtered.length === 0 && !errorMsg ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="bento-subtile p-10 text-center space-y-2 font-sans"
            >
              <Terminal className="w-8 h-8 mx-auto opacity-60" />
              <div className="text-sm font-semibold">
                Waiting for incoming Worker requests…
              </div>
              <div className="text-xs">
                Events stream live as traffic hits{" "}
                <span className="font-mono">{target.scriptName}</span>.
              </div>
            </div>
          ) : (
            filtered.map((ev) => {
              const isErr =
                ev.outcome !== "ok" ||
                (ev.status !== null && ev.status >= 400) ||
                ev.exceptions.length > 0;
              return (
                <div
                  key={ev.id}
                  style={
                    isErr
                      ? { backgroundColor: "var(--sev-critical-bg)" }
                      : undefined
                  }
                  className={`p-3.5 rounded-2xl space-y-1.5 ${
                    isErr ? "" : "bento-subtile"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2 flex-wrap">
                    <div className="flex items-center gap-2 min-w-0">
                      <span
                        style={
                          isErr
                            ? { color: "var(--sev-critical-fg)" }
                            : { color: "var(--sev-ok-fg)" }
                        }
                        className="font-bold"
                      >
                        {ev.status ?? ev.outcome.toUpperCase()}
                      </span>
                      <span className="font-bold">{ev.method}</span>
                      <span className="truncate">{ev.url}</span>
                    </div>
                    <span
                      style={{ color: "var(--text-muted)" }}
                      className="text-[11px] shrink-0"
                    >
                      {new Date(ev.timestamp).toLocaleTimeString()}
                    </span>
                  </div>

                  {ev.logs.map((line, i) => (
                    <div
                      key={i}
                      style={{
                        color:
                          line.level === "error"
                            ? "var(--sev-critical-fg)"
                            : line.level === "warn"
                              ? "var(--sev-medium-fg)"
                              : "var(--text-secondary)",
                      }}
                      className="pl-3"
                    >
                      [{line.level}] {line.message}
                    </div>
                  ))}

                  {ev.exceptions.map((ex, i) => (
                    <div
                      key={i}
                      style={{ color: "var(--sev-critical-fg)" }}
                      className="pl-3 font-bold"
                    >
                      ✖ {ex}
                    </div>
                  ))}
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
