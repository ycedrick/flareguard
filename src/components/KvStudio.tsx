import { useCallback, useEffect, useState } from "react";
import {
  Check,
  Clock,
  Copy,
  KeyRound,
  RefreshCw,
  Search,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { KvKeyEntry, KvValueResult } from "../types/flareguard";

interface KvStudioProps {
  accountId: string;
  namespaceName: string;
  onStatsChange?: (count: number) => void;
}

function formatTtl(expiration: number | null): string {
  if (!expiration) return "No expiry";
  const diff = expiration - Math.floor(Date.now() / 1000);
  if (diff <= 0) return "Expired";
  if (diff < 60) return `${diff}s left`;
  if (diff < 3600) return `${Math.floor(diff / 60)}m left`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h left`;
  return `${Math.floor(diff / 86400)}d left`;
}

export function KvStudio({
  accountId,
  namespaceName,
  onStatsChange,
}: KvStudioProps) {
  const [prefix, setPrefix] = useState("");
  const [keys, setKeys] = useState<KvKeyEntry[]>([]);
  const [loadingKeys, setLoadingKeys] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [selectedKey, setSelectedKey] = useState<KvKeyEntry | null>(null);
  const [valResult, setValResult] = useState<KvValueResult | null>(null);
  const [loadingVal, setLoadingVal] = useState(false);
  const [copiedField, setCopiedField] = useState<"key" | "val" | null>(null);

  const loadKeys = useCallback(
    async (pfx: string) => {
      setLoadingKeys(true);
      setError(null);
      try {
        const res = await api.listKvKeys(
          accountId,
          namespaceName,
          pfx.trim() || null
        );
        setKeys(res);
        onStatsChange?.(res.length);
        if (res.length > 0) {
          setSelectedKey((prev) =>
            prev && res.some((k) => k.name === prev.name) ? prev : res[0]
          );
        } else {
          setSelectedKey(null);
          setValResult(null);
        }
      } catch (e) {
        setError(String(e));
      } finally {
        setLoadingKeys(false);
      }
    },
    [accountId, namespaceName, onStatsChange]
  );

  useEffect(() => {
    setPrefix("");
    setSelectedKey(null);
    setValResult(null);
    void loadKeys("");
  }, [accountId, namespaceName, loadKeys]);

  useEffect(() => {
    if (!selectedKey) return;
    let cancelled = false;
    setLoadingVal(true);
    setError(null);
    void api
      .getKvValue(accountId, namespaceName, selectedKey.name)
      .then((res) => {
        if (!cancelled) setValResult(res);
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      })
      .finally(() => {
        if (!cancelled) setLoadingVal(false);
      });
    return () => {
      cancelled = true;
    };
  }, [accountId, namespaceName, selectedKey]);

  const handleCopy = async (field: "key" | "val", text: string) => {
    await navigator.clipboard.writeText(text);
    setCopiedField(field);
    setTimeout(() => setCopiedField(null), 1600);
  };

  return (
    <div className="flex-1 min-h-0 flex gap-4 px-6 pb-6 overflow-hidden">
      {/* Left Keys Rail */}
      <div className="w-80 shrink-0 bento-subtile p-3.5 flex flex-col gap-3 overflow-hidden">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void loadKeys(prefix);
          }}
          className="flex items-center gap-1.5"
        >
          <div className="relative flex-1">
            <Search
              style={{ color: "var(--text-muted)" }}
              className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2"
            />
            <input
              type="text"
              value={prefix}
              onChange={(e) => setPrefix(e.target.value)}
              placeholder="Filter by key prefix…"
              style={{ backgroundColor: "var(--surface)" }}
              className="w-full bento-input pl-8 pr-3 py-1.5 text-xs font-mono"
            />
          </div>
          <button
            type="submit"
            className="p-2 rounded-xl bento-btn-tonal cursor-pointer shrink-0"
            title="Refresh keys"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${loadingKeys ? "animate-spin" : ""}`}
            />
          </button>
        </form>

        <div className="flex-1 min-h-0 overflow-y-auto space-y-1 pr-0.5">
          {loadingKeys && keys.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="text-xs text-center py-8"
            >
              Loading KV keys…
            </div>
          ) : keys.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="text-xs text-center py-8"
            >
              No keys found in namespace.
            </div>
          ) : (
            keys.map((k) => {
              const active = selectedKey?.name === k.name;
              return (
                <button
                  key={k.name}
                  onClick={() => setSelectedKey(k)}
                  style={
                    active
                      ? {
                          backgroundColor: "var(--accent-soft)",
                          color: "var(--accent)",
                        }
                      : { color: "var(--text-primary)" }
                  }
                  className={`w-full text-left px-3 py-2.5 rounded-xl cursor-pointer transition-colors ${
                    active ? "" : "bento-interactive"
                  }`}
                >
                  <div className="flex items-center gap-2">
                    <KeyRound className="w-3.5 h-3.5 shrink-0 opacity-75" />
                    <span className="font-mono text-xs font-semibold truncate">
                      {k.name}
                    </span>
                  </div>
                  <div
                    style={{
                      color: active ? "var(--accent)" : "var(--text-muted)",
                    }}
                    className="flex items-center gap-1.5 text-[10px] mt-1 pl-5 opacity-80"
                  >
                    <Clock className="w-2.5 h-2.5" />
                    <span>{formatTtl(k.expiration)}</span>
                  </div>
                </button>
              );
            })
          )}
        </div>
      </div>

      {/* Right Value Inspector */}
      <div className="flex-1 min-w-0 flex flex-col gap-3 overflow-hidden">
        {error && (
          <div
            style={{
              backgroundColor: "var(--sev-critical-bg)",
              color: "var(--sev-critical-fg)",
            }}
            className="p-3.5 rounded-2xl text-xs font-semibold shrink-0"
          >
            {error}
          </div>
        )}

        {!selectedKey ? (
          <div
            style={{ color: "var(--text-muted)" }}
            className="flex-1 bento-subtile flex items-center justify-center text-sm"
          >
            Select a KV key on the left to inspect its value and metadata.
          </div>
        ) : (
          <div className="flex-1 min-h-0 bento-subtile p-5 flex flex-col gap-4 overflow-hidden">
            {/* Key Header */}
            <div className="flex items-start justify-between gap-3 flex-wrap shrink-0">
              <div className="min-w-0">
                <div className="font-mono text-sm font-bold break-all">
                  {selectedKey.name}
                </div>
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="text-xs mt-1 flex items-center gap-3 flex-wrap"
                >
                  <span>TTL: {formatTtl(selectedKey.expiration)}</span>
                  {valResult && (
                    <>
                      <span>•</span>
                      <span className="font-mono">
                        {valResult.size_bytes.toLocaleString()} bytes
                      </span>
                      <span>•</span>
                      <span>{valResult.is_json ? "JSON" : "Plain Text"}</span>
                    </>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-2 shrink-0">
                <button
                  onClick={() => void handleCopy("key", selectedKey.name)}
                  className="px-3 py-1.5 rounded-xl text-xs font-semibold bento-btn-tonal flex items-center gap-1.5 cursor-pointer"
                >
                  {copiedField === "key" ? (
                    <Check className="w-3.5 h-3.5 text-emerald-500" />
                  ) : (
                    <Copy className="w-3.5 h-3.5" />
                  )}
                  Copy Key
                </button>
                {valResult && (
                  <button
                    onClick={() => void handleCopy("val", valResult.value)}
                    className="px-3 py-1.5 rounded-xl text-xs font-semibold bento-btn-primary flex items-center gap-1.5 cursor-pointer"
                  >
                    {copiedField === "val" ? (
                      <Check className="w-3.5 h-3.5" />
                    ) : (
                      <Copy className="w-3.5 h-3.5" />
                    )}
                    Copy Value
                  </button>
                )}
              </div>
            </div>

            {/* Value Box */}
            <div className="flex-1 min-h-0 flex flex-col gap-2 overflow-hidden">
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-[11px] font-bold uppercase tracking-wider shrink-0"
              >
                Value
              </div>
              <div
                style={{ backgroundColor: "var(--surface)" }}
                className="flex-1 min-h-0 rounded-2xl p-4 overflow-auto"
              >
                {loadingVal ? (
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs flex items-center gap-2"
                  >
                    <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                    Loading value…
                  </div>
                ) : (
                  <pre className="text-xs font-mono leading-relaxed whitespace-pre-wrap break-words">
                    {valResult?.value ?? ""}
                  </pre>
                )}
              </div>
            </div>

            {/* Optional Metadata */}
            {selectedKey.metadata !== null &&
              selectedKey.metadata !== undefined && (
                <div className="shrink-0 space-y-1.5">
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-[11px] font-bold uppercase tracking-wider"
                  >
                    Key Metadata
                  </div>
                  <pre
                    style={{ backgroundColor: "var(--surface)" }}
                    className="rounded-2xl p-3 text-xs font-mono overflow-x-auto max-h-28"
                  >
                    {JSON.stringify(selectedKey.metadata, null, 2)}
                  </pre>
                </div>
              )}
          </div>
        )}
      </div>
    </div>
  );
}
