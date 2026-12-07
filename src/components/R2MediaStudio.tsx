import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Check,
  Copy,
  Download,
  File,
  FileArchive,
  FileCode2,
  FileText,
  Film,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  Maximize2,
  Music,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { R2ObjectEntry, R2ObjectPreview } from "../types/flareguard";
import { BentoSelect } from "./BentoSelect";

type MediaCategory = "all" | "image" | "video" | "data" | "archive";
type SortMode = "size" | "newest" | "name";
export type R2ViewMode = "grid" | "list";

interface R2MediaStudioProps {
  accountId: string;
  bucketName: string;
  viewMode: R2ViewMode;
  onStatsChange?: (stats: { count: number; totalBytes: number }) => void;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(2)} GB`;
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} MB`;
  if (bytes >= 1_000) return `${(bytes / 1_000).toFixed(1)} KB`;
  return `${bytes} B`;
}

function classifyObject(obj: R2ObjectEntry): Exclude<MediaCategory, "all"> {
  const ct = (obj.content_type || "").toLowerCase();
  const key = obj.key.toLowerCase();
  if (
    ct.startsWith("image/") ||
    /\.(png|jpe?g|webp|gif|svg|avif|ico)$/.test(key)
  ) {
    return "image";
  }
  if (
    ct.startsWith("video/") ||
    ct.startsWith("audio/") ||
    /\.(mp4|mov|webm|mkv|mp3|wav|ogg)$/.test(key)
  ) {
    return "video";
  }
  if (
    ct.startsWith("text/") ||
    ct.includes("json") ||
    ct.includes("xml") ||
    ct.includes("sql") ||
    ct.includes("yaml") ||
    ct.includes("pdf") ||
    /\.(json|csv|txt|md|sql|log|html|css|js|xml|toml|ya?ml|pdf)$/.test(key)
  ) {
    return "data";
  }
  return "archive";
}

function fileExtension(key: string): string {
  const name = key.split("/").pop() || key;
  const parts = name.split(".");
  if (parts.length < 2) return "FILE";
  return parts[parts.length - 1].toUpperCase().slice(0, 6);
}

function splitKey(key: string): { folder: string; filename: string } {
  const idx = key.lastIndexOf("/");
  if (idx === -1) return { folder: "(root)", filename: key };
  return {
    folder: key.slice(0, idx + 1),
    filename: key.slice(idx + 1),
  };
}

function topPrefix(key: string): string {
  const idx = key.indexOf("/");
  if (idx === -1) return "(root)";
  return key.slice(0, idx + 1);
}

function categoryMeta(cat: Exclude<MediaCategory, "all">) {
  switch (cat) {
    case "image":
      return {
        label: "Images",
        color: "#38BDF8",
        bg: "rgba(56,189,248,0.14)",
        Icon: ImageIcon,
      };
    case "video":
      return {
        label: "Video / Audio",
        color: "#A78BFA",
        bg: "rgba(167,139,250,0.14)",
        Icon: Film,
      };
    case "data":
      return {
        label: "Docs & Data",
        color: "#34D399",
        bg: "rgba(52,211,153,0.14)",
        Icon: FileCode2,
      };
    case "archive":
      return {
        label: "Archives & Other",
        color: "#FBBF24",
        bg: "rgba(251,191,36,0.14)",
        Icon: FileArchive,
      };
  }
}

export function R2MediaStudio({
  accountId,
  bucketName,
  viewMode,
  onStatsChange,
}: R2MediaStudioProps) {
  const [objects, setObjects] = useState<R2ObjectEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [selectedFolder, setSelectedFolder] = useState<string>("__all__");
  const [category, setCategory] = useState<MediaCategory>("all");
  const [sortMode, setSortMode] = useState<SortMode>("size");
  const [search, setSearch] = useState("");

  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [previewCache, setPreviewCache] = useState<
    Record<string, R2ObjectPreview>
  >({});
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);

  const [lightboxUrl, setLightboxUrl] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState(false);
  const [downloading, setDownloading] = useState(false);
  const [downloadNote, setDownloadNote] = useState<string | null>(null);

  const loadObjects = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await api.listR2Objects(accountId, bucketName);
      setObjects(list);
      const totalBytes = list.reduce((sum, o) => sum + o.size_bytes, 0);
      onStatsChange?.({ count: list.length, totalBytes });
      if (list.length > 0 && !selectedKey) {
        // Prefer selecting the first image if available so the studio looks alive right away
        const firstImg = list.find((o) => classifyObject(o) === "image");
        setSelectedKey((firstImg ?? list[0]).key);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [accountId, bucketName, onStatsChange, selectedKey]);

  useEffect(() => {
    setObjects([]);
    setSelectedKey(null);
    setPreviewCache({});
    setSelectedFolder("__all__");
    setCategory("all");
    setSearch("");
    void loadObjects();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [accountId, bucketName]);

  // Auto-load preview for the selected object
  useEffect(() => {
    if (!selectedKey) return;
    if (previewCache[selectedKey]) {
      setPreviewError(null);
      return;
    }
    let cancelled = false;
    setPreviewLoading(true);
    setPreviewError(null);
    void api
      .previewR2Object(accountId, bucketName, selectedKey)
      .then((res) => {
        if (!cancelled) {
          setPreviewCache((prev) => ({ ...prev, [selectedKey]: res }));
        }
      })
      .catch((e) => {
        if (!cancelled) setPreviewError(String(e));
      })
      .finally(() => {
        if (!cancelled) setPreviewLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [accountId, bucketName, selectedKey, previewCache]);

  const folders = useMemo(() => {
    const counts = new Map<string, number>();
    for (const o of objects) {
      const p = topPrefix(o.key);
      counts.set(p, (counts.get(p) ?? 0) + 1);
    }
    return Array.from(counts.entries()).sort((a, b) => b[1] - a[1]);
  }, [objects]);

  const breakdown = useMemo(() => {
    const totals: Record<Exclude<MediaCategory, "all">, number> = {
      image: 0,
      video: 0,
      data: 0,
      archive: 0,
    };
    let grand = 0;
    for (const o of objects) {
      const cat = classifyObject(o);
      totals[cat] += o.size_bytes;
      grand += o.size_bytes;
    }
    return { totals, grand };
  }, [objects]);

  const visibleObjects = useMemo(() => {
    const q = search.trim().toLowerCase();
    const filtered = objects.filter((o) => {
      if (selectedFolder !== "__all__" && topPrefix(o.key) !== selectedFolder) {
        return false;
      }
      if (category !== "all" && classifyObject(o) !== category) {
        return false;
      }
      if (q && !o.key.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });

    return [...filtered].sort((a, b) => {
      if (sortMode === "size") return b.size_bytes - a.size_bytes;
      if (sortMode === "newest") {
        return (b.uploaded || "").localeCompare(a.uploaded || "");
      }
      return a.key.localeCompare(b.key);
    });
  }, [objects, selectedFolder, category, search, sortMode]);

  const selectedObject = useMemo(
    () => objects.find((o) => o.key === selectedKey) ?? null,
    [objects, selectedKey]
  );

  const activePreview = selectedKey ? previewCache[selectedKey] ?? null : null;

  const handleCopyKey = async (key: string) => {
    await navigator.clipboard.writeText(key);
    setCopiedKey(true);
    setTimeout(() => setCopiedKey(false), 1600);
  };

  const handleDownload = async (obj: R2ObjectEntry) => {
    const dest = await api.pickSaveR2Path(obj.key);
    if (!dest) return;
    setDownloading(true);
    setDownloadNote(null);
    try {
      await api.downloadR2Object(accountId, bucketName, obj.key, dest);
      setDownloadNote("Saved locally");
      setTimeout(() => setDownloadNote(null), 2500);
    } catch (e) {
      setPreviewError(String(e));
    } finally {
      setDownloading(false);
    }
  };

  return (
    <>
      <div className="flex-1 min-h-0 flex gap-4 px-6 pb-6 overflow-hidden">
        {/* Left Folders & Storage Breakdown Rail */}
        <div className="w-56 shrink-0 flex flex-col gap-3 overflow-hidden">
          <div className="flex-1 min-h-0 bento-subtile p-3 flex flex-col gap-2 overflow-y-auto">
            <div className="flex items-center justify-between px-1.5 pt-0.5">
              <span
                style={{ color: "var(--text-muted)" }}
                className="text-[11px] font-bold uppercase tracking-wider"
              >
                Folders ({folders.length})
              </span>
              <button
                onClick={() => void loadObjects()}
                className="p-1 rounded-lg bento-interactive cursor-pointer"
                title="Refresh bucket"
              >
                <RefreshCw
                  className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`}
                />
              </button>
            </div>

            <div className="space-y-1">
              <button
                onClick={() => setSelectedFolder("__all__")}
                style={
                  selectedFolder === "__all__"
                    ? {
                        backgroundColor: "var(--accent-soft)",
                        color: "var(--accent)",
                      }
                    : { color: "var(--text-secondary)" }
                }
                className={`w-full text-left px-3 py-2 rounded-xl text-xs font-semibold flex items-center justify-between gap-2 cursor-pointer ${
                  selectedFolder === "__all__" ? "" : "bento-interactive"
                }`}
              >
                <span className="flex items-center gap-2 truncate">
                  <FolderOpen className="w-3.5 h-3.5 shrink-0" />
                  <span className="truncate">All Objects</span>
                </span>
                <span className="text-[10px] font-mono opacity-80">
                  {objects.length}
                </span>
              </button>

              {folders.map(([prefix, count]) => {
                const active = selectedFolder === prefix;
                return (
                  <button
                    key={prefix}
                    onClick={() => setSelectedFolder(prefix)}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--accent-soft)",
                            color: "var(--accent)",
                          }
                        : { color: "var(--text-secondary)" }
                    }
                    className={`w-full text-left px-3 py-2 rounded-xl text-xs font-mono font-semibold flex items-center justify-between gap-2 cursor-pointer ${
                      active ? "" : "bento-interactive"
                    }`}
                  >
                    <span className="flex items-center gap-2 truncate">
                      <Folder className="w-3.5 h-3.5 shrink-0" />
                      <span className="truncate">{prefix}</span>
                    </span>
                    <span className="text-[10px] opacity-80">{count}</span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Storage Breakdown */}
          <div className="bento-subtile p-3.5 space-y-2.5 shrink-0">
            <div
              style={{ color: "var(--text-muted)" }}
              className="text-[11px] font-bold uppercase tracking-wider"
            >
              Storage Mix
            </div>
            {(["image", "video", "data", "archive"] as const).map((cat) => {
              const meta = categoryMeta(cat);
              const bytes = breakdown.totals[cat];
              const pct =
                breakdown.grand > 0
                  ? Math.max(bytes > 0 ? 4 : 0, (bytes / breakdown.grand) * 100)
                  : 0;
              return (
                <div key={cat} className="space-y-1">
                  <div className="flex items-center justify-between text-[11px]">
                    <span style={{ color: "var(--text-secondary)" }}>
                      {meta.label}
                    </span>
                    <span className="font-mono font-semibold">
                      {formatBytes(bytes)}
                    </span>
                  </div>
                  <div
                    style={{ backgroundColor: "var(--surface)" }}
                    className="h-1.5 rounded-full overflow-hidden"
                  >
                    <div
                      style={{
                        width: `${pct}%`,
                        backgroundColor: meta.color,
                      }}
                      className="h-full rounded-full transition-all"
                    />
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* Center Gallery / List Stage */}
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

          {/* Toolbar */}
          <div className="flex items-center justify-between gap-2.5 flex-wrap shrink-0">
            <div className="relative flex-1 min-w-44 max-w-xs">
              <Search
                style={{ color: "var(--text-muted)" }}
                className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2"
              />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search keys or filenames…"
                className="w-full bento-input pl-8 pr-3 py-1.5 text-xs"
              />
            </div>

            <div className="flex items-center gap-1.5 flex-wrap">
              {(
                [
                  { id: "all", label: "All" },
                  { id: "image", label: "Images" },
                  { id: "video", label: "Video" },
                  { id: "data", label: "Data" },
                  { id: "archive", label: "Archives" },
                ] as const
              ).map((pill) => {
                const active = category === pill.id;
                return (
                  <button
                    key={pill.id}
                    onClick={() => setCategory(pill.id)}
                    style={
                      active
                        ? {
                            backgroundColor: "var(--accent-soft)",
                            color: "var(--accent)",
                          }
                        : {
                            backgroundColor: "var(--surface-elevated)",
                            color: "var(--text-secondary)",
                          }
                    }
                    className="px-2.5 py-1.5 rounded-xl text-[11px] font-semibold cursor-pointer"
                  >
                    {pill.label}
                  </button>
                );
              })}

              <BentoSelect
                ariaLabel="Sort objects"
                size="sm"
                align="right"
                value={sortMode}
                onChange={(val) => setSortMode(val as SortMode)}
                className="w-32 shrink-0"
                options={[
                  { value: "size", label: "Largest first" },
                  { value: "newest", label: "Newest first" },
                  { value: "name", label: "Name A–Z" },
                ]}
              />
            </div>
          </div>

          {/* Content Area */}
          {loading ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="flex-1 bento-subtile flex items-center justify-center text-sm"
            >
              Loading R2 bucket assets…
            </div>
          ) : visibleObjects.length === 0 ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="flex-1 bento-subtile flex items-center justify-center text-sm"
            >
              No objects match this filter.
            </div>
          ) : viewMode === "grid" ? (
            <div className="flex-1 min-h-0 overflow-y-auto p-0.5 pr-1.5">
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
                {visibleObjects.map((obj) => {
                  const cat = classifyObject(obj);
                  const meta = categoryMeta(cat);
                  const { folder, filename } = splitKey(obj.key);
                  const active = selectedKey === obj.key;
                  const cached = previewCache[obj.key];
                  const Icon =
                    obj.content_type.startsWith("audio/")
                      ? Music
                      : cat === "data" && obj.key.endsWith(".csv")
                      ? FileText
                      : meta.Icon;

                  return (
                    <button
                      key={obj.key}
                      onClick={() => setSelectedKey(obj.key)}
                      style={
                        active
                          ? {
                              boxShadow: "inset 0 0 0 2px var(--accent)",
                            }
                          : undefined
                      }
                      className="bento-subtile bento-interactive p-3 text-left flex flex-col gap-2.5 cursor-pointer"
                    >
                      {/* Thumbnail Stage */}
                      <div
                        style={{ backgroundColor: "var(--surface)" }}
                        className="relative h-28 rounded-xl overflow-hidden flex items-center justify-center"
                      >
                        {cached?.kind === "image" && cached.data_url ? (
                          <img
                            src={cached.data_url}
                            alt={filename}
                            className="w-full h-full object-cover"
                          />
                        ) : (
                          <div
                            style={{ backgroundColor: meta.bg }}
                            className="w-12 h-12 rounded-2xl flex items-center justify-center"
                          >
                            <Icon
                              style={{ color: meta.color }}
                              className="w-6 h-6"
                            />
                          </div>
                        )}

                        <span
                          style={{
                            backgroundColor: "rgba(15, 23, 42, 0.72)",
                            color: "#F8FAFC",
                          }}
                          className="absolute top-2 left-2 px-2 py-0.5 rounded-md text-[10px] font-mono font-bold tracking-wide"
                        >
                          {fileExtension(obj.key)}
                        </span>
                        <span
                          style={{
                            backgroundColor: "rgba(15, 23, 42, 0.72)",
                            color: "#F8FAFC",
                          }}
                          className="absolute bottom-2 right-2 px-2 py-0.5 rounded-md text-[10px] font-mono font-semibold"
                        >
                          {formatBytes(obj.size_bytes)}
                        </span>
                      </div>

                      {/* Caption */}
                      <div className="min-w-0">
                        <div className="text-xs font-bold truncate">
                          {filename}
                        </div>
                        <div
                          style={{ color: "var(--text-muted)" }}
                          className="text-[11px] font-mono truncate mt-0.5"
                        >
                          {folder}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          ) : (
            <div className="flex-1 min-h-0 bento-subtile overflow-auto">
              <table className="w-full text-left text-xs">
                <thead className="sticky top-0 z-10">
                  <tr
                    style={{
                      backgroundColor: "var(--surface)",
                      color: "var(--text-muted)",
                    }}
                  >
                    <th className="px-3.5 py-2.5 font-bold">Object Key</th>
                    <th className="px-3 py-2.5 font-bold">Type</th>
                    <th className="px-3 py-2.5 font-bold">Size</th>
                    <th className="px-3 py-2.5 font-bold">Uploaded</th>
                  </tr>
                </thead>
                <tbody>
                  {visibleObjects.map((obj) => {
                    const cat = classifyObject(obj);
                    const meta = categoryMeta(cat);
                    const active = selectedKey === obj.key;
                    const Icon = meta.Icon;
                    return (
                      <tr
                        key={obj.key}
                        onClick={() => setSelectedKey(obj.key)}
                        style={
                          active
                            ? { backgroundColor: "var(--accent-soft)" }
                            : undefined
                        }
                        className="cursor-pointer transition-colors"
                      >
                        <td className="px-3.5 py-2.5 font-mono font-semibold max-w-xs truncate">
                          <span className="inline-flex items-center gap-2">
                            <Icon
                              style={{ color: meta.color }}
                              className="w-3.5 h-3.5 shrink-0"
                            />
                            <span className="truncate">{obj.key}</span>
                          </span>
                        </td>
                        <td className="px-3 py-2.5">
                          <span
                            style={{
                              backgroundColor: meta.bg,
                              color: meta.color,
                            }}
                            className="px-2 py-0.5 rounded-full text-[10px] font-bold"
                          >
                            {fileExtension(obj.key)}
                          </span>
                        </td>
                        <td className="px-3 py-2.5 font-mono font-semibold whitespace-nowrap">
                          {formatBytes(obj.size_bytes)}
                        </td>
                        <td
                          style={{ color: "var(--text-muted)" }}
                          className="px-3 py-2.5 whitespace-nowrap text-[11px]"
                        >
                          {obj.uploaded
                            ? new Date(obj.uploaded).toLocaleDateString()
                            : "—"}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </div>

        {/* Right Media Inspector */}
        <div className="w-80 shrink-0 bento-subtile p-4 flex flex-col gap-3.5 overflow-y-auto">
          {!selectedObject ? (
            <div
              style={{ color: "var(--text-muted)" }}
              className="flex-1 flex flex-col items-center justify-center text-center text-xs gap-2"
            >
              <File className="w-7 h-7 opacity-40" />
              Select any object to inspect metadata and preview media.
            </div>
          ) : (
            <>
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="text-xs font-bold break-all">
                    {splitKey(selectedObject.key).filename}
                  </div>
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-[11px] font-mono break-all mt-0.5"
                  >
                    {selectedObject.key}
                  </div>
                </div>
              </div>

              {/* Preview Stage */}
              <div
                style={{ backgroundColor: "var(--surface)" }}
                className="rounded-2xl overflow-hidden min-h-44 flex items-center justify-center relative"
              >
                {previewLoading ? (
                  <div
                    style={{ color: "var(--text-muted)" }}
                    className="text-xs flex items-center gap-2 py-12"
                  >
                    <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                    Loading preview…
                  </div>
                ) : previewError ? (
                  <div
                    style={{ color: "var(--sev-critical-fg)" }}
                    className="p-4 text-xs text-center"
                  >
                    {previewError}
                  </div>
                ) : activePreview?.kind === "image" && activePreview.data_url ? (
                  <>
                    <img
                      src={activePreview.data_url}
                      alt={selectedObject.key}
                      className="w-full max-h-56 object-contain"
                    />
                    <button
                      onClick={() => setLightboxUrl(activePreview.data_url)}
                      style={{
                        backgroundColor: "rgba(15, 23, 42, 0.78)",
                        color: "#F8FAFC",
                      }}
                      className="absolute bottom-2.5 right-2.5 px-2.5 py-1 rounded-lg text-[11px] font-semibold flex items-center gap-1 cursor-pointer"
                    >
                      <Maximize2 className="w-3 h-3" />
                      Expand
                    </button>
                  </>
                ) : activePreview?.kind === "text" &&
                  activePreview.text_content !== null ? (
                  <pre className="w-full max-h-56 overflow-auto p-3 text-[11px] font-mono leading-relaxed whitespace-pre-wrap break-all">
                    {activePreview.text_content}
                  </pre>
                ) : (
                  <div className="p-5 text-center space-y-2">
                    <div
                      style={{
                        backgroundColor: categoryMeta(
                          classifyObject(selectedObject)
                        ).bg,
                      }}
                      className="w-12 h-12 rounded-2xl mx-auto flex items-center justify-center"
                    >
                      {(() => {
                        const meta = categoryMeta(
                          classifyObject(selectedObject)
                        );
                        const Icon = meta.Icon;
                        return (
                          <Icon
                            style={{ color: meta.color }}
                            className="w-6 h-6"
                          />
                        );
                      })()}
                    </div>
                    <div
                      style={{ color: "var(--text-muted)" }}
                      className="text-[11px] leading-relaxed"
                    >
                      {activePreview?.note ??
                        "Binary asset — download to open locally."}
                    </div>
                  </div>
                )}
              </div>

              {/* Action Buttons */}
              <div className="flex items-center gap-2">
                <button
                  onClick={() => void handleCopyKey(selectedObject.key)}
                  className="flex-1 px-3 py-2 rounded-xl text-xs font-semibold bento-btn-tonal flex items-center justify-center gap-1.5 cursor-pointer"
                >
                  {copiedKey ? (
                    <Check className="w-3.5 h-3.5 text-emerald-500" />
                  ) : (
                    <Copy className="w-3.5 h-3.5" />
                  )}
                  {copiedKey ? "Copied" : "Copy Key"}
                </button>
                <button
                  onClick={() => void handleDownload(selectedObject)}
                  disabled={downloading}
                  className="flex-1 px-3 py-2 rounded-xl text-xs font-semibold bento-btn-primary disabled:opacity-50 flex items-center justify-center gap-1.5 cursor-pointer"
                >
                  <Download className="w-3.5 h-3.5" />
                  {downloading
                    ? "Saving…"
                    : downloadNote
                    ? downloadNote
                    : "Download"}
                </button>
              </div>

              {/* Metadata Grid */}
              <div
                style={{ backgroundColor: "var(--surface)" }}
                className="rounded-2xl p-3.5 space-y-2.5 text-xs"
              >
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="text-[10px] font-bold uppercase tracking-wider"
                >
                  Object Metadata
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span style={{ color: "var(--text-muted)" }}>Size</span>
                  <span className="font-mono font-semibold">
                    {formatBytes(selectedObject.size_bytes)}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span style={{ color: "var(--text-muted)" }}>
                    Content-Type
                  </span>
                  <span className="font-mono text-[11px] truncate max-w-44">
                    {selectedObject.content_type || "application/octet-stream"}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span style={{ color: "var(--text-muted)" }}>Class</span>
                  <span className="font-mono text-[11px]">
                    {selectedObject.storage_class || "Standard"}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span style={{ color: "var(--text-muted)" }}>ETag</span>
                  <span className="font-mono text-[11px] truncate max-w-40">
                    {selectedObject.etag || "—"}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span style={{ color: "var(--text-muted)" }}>Uploaded</span>
                  <span className="text-[11px]">
                    {selectedObject.uploaded
                      ? new Date(selectedObject.uploaded).toLocaleString()
                      : "—"}
                  </span>
                </div>
              </div>
            </>
          )}
        </div>
      </div>

      {/* Lightbox for expanded image preview */}
      {lightboxUrl && (
        <div
          onClick={() => setLightboxUrl(null)}
          className="fixed inset-0 z-[60] bg-black/80 backdrop-blur-md flex items-center justify-center p-8 cursor-pointer"
        >
          <button
            onClick={() => setLightboxUrl(null)}
            className="absolute top-6 right-6 p-2.5 rounded-2xl bg-white/10 text-white hover:bg-white/20 cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
          <img
            src={lightboxUrl}
            alt="Full preview"
            onClick={(e) => e.stopPropagation()}
            className="max-w-full max-h-full rounded-2xl shadow-2xl object-contain cursor-default"
          />
        </div>
      )}
    </>
  );
}
