import { useCallback, useEffect, useMemo, useState } from "react";
import {
  ChevronLeft,
  ChevronRight,
  Columns3,
  Copy,
  Database,
  HardDrive,
  KeyRound,
  LayoutGrid,
  List,
  Lock,
  Play,
  RefreshCw,
  Search,
  Table2,
  Terminal,
  X,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { D1QueryResult } from "../types/flareguard";
import { KvStudio } from "./KvStudio";
import { R2MediaStudio, type R2ViewMode } from "./R2MediaStudio";

export type DataExplorerTarget =
  | { kind: "d1"; accountId: string; name: string }
  | { kind: "r2"; accountId: string; name: string }
  | { kind: "kv"; accountId: string; name: string }
  | null;

interface DataExplorerDrawerProps {
  target: DataExplorerTarget;
  onClose: () => void;
}

interface SchemaEntry {
  type: string;
  name: string;
  tbl_name: string;
  sql: string;
}

const SCHEMA_SQL =
  "SELECT type, name, tbl_name, sql FROM sqlite_master WHERE type IN ('table', 'index') ORDER BY tbl_name, type;";
const PAGE_SIZE = 50;

function formatBytes(bytes: number): string {
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(2)} GB`;
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} MB`;
  if (bytes >= 1_000) return `${(bytes / 1_000).toFixed(1)} KB`;
  return `${bytes} B`;
}

function escapeIdent(ident: string): string {
  return `"${ident.replace(/"/g, '""')}"`;
}

function formatCell(cell: unknown): string {
  if (cell === null || cell === undefined) return "NULL";
  if (typeof cell === "string") return cell;
  return JSON.stringify(cell);
}

export function DataExplorerDrawer({
  target,
  onClose,
}: DataExplorerDrawerProps) {
  const [studioTab, setStudioTab] = useState<"data" | "schema" | "sql">("data");
  const [schemaEntries, setSchemaEntries] = useState<SchemaEntry[]>([]);
  const [selectedTable, setSelectedTable] = useState<string | null>(null);
  const [page, setPage] = useState(0);
  const [totalRows, setTotalRows] = useState<number | null>(null);
  const [tableData, setTableData] = useState<D1QueryResult | null>(null);
  const [tableColumns, setTableColumns] = useState<D1QueryResult | null>(null);
  const [rowSearch, setRowSearch] = useState("");
  const [inspectedRow, setInspectedRow] = useState<Record<string, unknown> | null>(
    null
  );

  // Custom SQL tab state
  const [sql, setSql] = useState(SCHEMA_SQL);
  const [sqlResult, setSqlResult] = useState<D1QueryResult | null>(null);

  // R2 Media Studio & KV Studio header state
  const [r2ViewMode, setR2ViewMode] = useState<R2ViewMode>("grid");
  const [r2Stats, setR2Stats] = useState<{ count: number; totalBytes: number }>({
    count: 0,
    totalBytes: 0,
  });
  const [kvKeyCount, setKvKeyCount] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copiedMsg, setCopiedMsg] = useState<string | null>(null);

  const tables = useMemo(
    () =>
      schemaEntries.filter(
        (e) =>
          e.type === "table" &&
          !e.name.startsWith("sqlite_") &&
          !e.name.startsWith("_cf_")
      ),
    [schemaEntries]
  );

  const indexesForSelected = useMemo(
    () =>
      schemaEntries.filter(
        (e) => e.type === "index" && e.tbl_name === selectedTable
      ),
    [schemaEntries, selectedTable]
  );

  const selectedTableDdl = useMemo(
    () => tables.find((t) => t.name === selectedTable)?.sql ?? "",
    [tables, selectedTable]
  );

  const loadTablePage = useCallback(
    async (accountId: string, dbName: string, tbl: string, pageNum: number) => {
      setLoading(true);
      setError(null);
      setInspectedRow(null);
      try {
        const safeTbl = escapeIdent(tbl);
        const offset = pageNum * PAGE_SIZE;
        const [dataRes, countRes, pragmaRes] = await Promise.all([
          api.queryD1Readonly(
            accountId,
            dbName,
            `SELECT * FROM ${safeTbl} LIMIT ${PAGE_SIZE} OFFSET ${offset};`
          ),
          api.queryD1Readonly(
            accountId,
            dbName,
            `SELECT COUNT(*) AS total FROM ${safeTbl};`
          ),
          api.queryD1Readonly(
            accountId,
            dbName,
            `PRAGMA table_info(${safeTbl});`
          ),
        ]);
        setTableData(dataRes);
        const cnt = Number(countRes.rows[0]?.[0] ?? dataRes.rows.length);
        setTotalRows(Number.isFinite(cnt) ? cnt : dataRes.rows.length);
        setTableColumns(pragmaRes);
      } catch (e) {
        setError(String(e));
      } finally {
        setLoading(false);
      }
    },
    []
  );

  const loadSchema = useCallback(async () => {
    if (!target || target.kind !== "d1") return;
    setLoading(true);
    setError(null);
    try {
      const res = await api.queryD1Readonly(
        target.accountId,
        target.name,
        SCHEMA_SQL
      );
      const colIdx = (col: string) => res.columns.indexOf(col);
      const tIdx = colIdx("type");
      const nIdx = colIdx("name");
      const tblIdx = colIdx("tbl_name");
      const sIdx = colIdx("sql");

      const entries: SchemaEntry[] = res.rows.map((r) => ({
        type: String(r[tIdx] ?? ""),
        name: String(r[nIdx] ?? ""),
        tbl_name: String(r[tblIdx] ?? ""),
        sql: String(r[sIdx] ?? ""),
      }));
      setSchemaEntries(entries);

      const firstTable = entries.find(
        (e) =>
          e.type === "table" &&
          !e.name.startsWith("sqlite_") &&
          !e.name.startsWith("_cf_")
      );
      if (firstTable) {
        setSelectedTable(firstTable.name);
        setPage(0);
        await loadTablePage(target.accountId, target.name, firstTable.name, 0);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [target, loadTablePage]);

  useEffect(() => {
    if (!target) return;
    setError(null);
    setStudioTab("data");
    setSchemaEntries([]);
    setSelectedTable(null);
    setTableData(null);
    setTableColumns(null);
    setTotalRows(null);
    setInspectedRow(null);
    setRowSearch("");
    setSqlResult(null);
    setR2Stats({ count: 0, totalBytes: 0 });

    if (target.kind === "d1") {
      setSql(SCHEMA_SQL);
      void loadSchema();
    }
  }, [target, loadSchema]);

  const runCustomSql = async (queryText: string) => {
    if (!target || target.kind !== "d1") return;
    setLoading(true);
    setError(null);
    try {
      const res = await api.queryD1Readonly(
        target.accountId,
        target.name,
        queryText
      );
      setSqlResult(res);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  };

  const filteredRows = useMemo(() => {
    if (!tableData) return [];
    const q = rowSearch.trim().toLowerCase();
    if (!q) return tableData.rows;
    return tableData.rows.filter((row) =>
      row.some((cell) => formatCell(cell).toLowerCase().includes(q))
    );
  }, [tableData, rowSearch]);

  const handleCopyJson = async () => {
    if (!tableData) return;
    const objects = filteredRows.map((row) => {
      const obj: Record<string, unknown> = {};
      tableData.columns.forEach((col, i) => {
        obj[col] = row[i];
      });
      return obj;
    });
    await navigator.clipboard.writeText(JSON.stringify(objects, null, 2));
    setCopiedMsg("Copied JSON");
    setTimeout(() => setCopiedMsg(null), 1600);
  };

  const handleCopyCsv = async () => {
    if (!tableData) return;
    const esc = (v: unknown) => {
      const s = formatCell(v);
      return s.includes(",") || s.includes('"') || s.includes("\n")
        ? `"${s.replace(/"/g, '""')}"`
        : s;
    };
    const lines = [
      tableData.columns.map(esc).join(","),
      ...filteredRows.map((row) => row.map(esc).join(",")),
    ];
    await navigator.clipboard.writeText(lines.join("\n"));
    setCopiedMsg("Copied CSV");
    setTimeout(() => setCopiedMsg(null), 1600);
  };

  if (!target) return null;

  const totalPages =
    totalRows !== null ? Math.max(1, Math.ceil(totalRows / PAGE_SIZE)) : 1;

  return (
    <div
      style={{ backgroundColor: "var(--drawer-backdrop)" }}
      className="fixed inset-0 z-50 flex justify-end p-4 backdrop-blur-xs"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-6xl bento-tile h-full flex flex-col overflow-hidden">
        {/* Top Studio Header */}
        <div className="px-6 pt-5 pb-4 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3 min-w-0">
            <div
              style={{
                backgroundColor:
                  target.kind === "d1"
                    ? "rgba(56,189,248,0.14)"
                    : target.kind === "r2"
                    ? "rgba(251,191,36,0.14)"
                    : "var(--accent-soft)",
                color:
                  target.kind === "d1"
                    ? "#38BDF8"
                    : target.kind === "r2"
                    ? "#F59E0B"
                    : "var(--accent)",
              }}
              className="w-10 h-10 rounded-2xl flex items-center justify-center shrink-0"
            >
              {target.kind === "d1" ? (
                <Database className="w-5 h-5" />
              ) : target.kind === "r2" ? (
                <HardDrive className="w-5 h-5" />
              ) : (
                <KeyRound className="w-5 h-5" />
              )}
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2 flex-wrap">
                <h2 className="text-base font-bold font-mono truncate">
                  {target.name}
                </h2>
                <span
                  style={{
                    backgroundColor: "var(--sev-ok-bg)",
                    color: "var(--sev-ok-fg)",
                  }}
                  className="inline-flex items-center gap-1 text-[11px] font-bold uppercase px-2 py-0.5 rounded-full"
                >
                  <Lock className="w-2.5 h-2.5" />
                  {target.kind === "d1"
                    ? "Read-Only DB Studio"
                    : target.kind === "r2"
                    ? "Read-Only Media Studio"
                    : "Read-Only KV Studio"}
                </span>
              </div>
              <div
                style={{ color: "var(--text-muted)" }}
                className="text-xs mt-0.5"
              >
                {target.kind === "d1"
                  ? `${tables.length} table(s) discovered • Safe read-only browser & SQL runner`
                  : target.kind === "r2"
                  ? `${r2Stats.count} object(s) • ${formatBytes(
                      r2Stats.totalBytes
                    )} total storage • Live image & text previews`
                  : `${kvKeyCount} key(s) loaded • Prefix search, TTL badges & JSON value inspector`}
              </div>
            </div>
          </div>

          <div className="flex items-center gap-2">
            {target.kind === "d1" ? (
              <div
                style={{ backgroundColor: "var(--surface-elevated)" }}
                className="p-1 rounded-2xl flex items-center gap-1"
              >
                {(
                  [
                    { id: "data", label: "Data", icon: Table2 },
                    { id: "schema", label: "Schema", icon: Columns3 },
                    { id: "sql", label: "SQL / Explain", icon: Terminal },
                  ] as const
                ).map((t) => {
                  const Icon = t.icon;
                  const active = studioTab === t.id;
                  return (
                    <button
                      key={t.id}
                      onClick={() => setStudioTab(t.id)}
                      style={
                        active
                          ? {
                              backgroundColor: "var(--surface)",
                              color: "var(--text-primary)",
                            }
                          : { color: "var(--text-secondary)" }
                      }
                      className="px-3 py-1.5 rounded-xl text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                    >
                      <Icon className="w-3.5 h-3.5" />
                      {t.label}
                    </button>
                  );
                })}
              </div>
            ) : target.kind === "r2" ? (
              <div
                style={{ backgroundColor: "var(--surface-elevated)" }}
                className="p-1 rounded-2xl flex items-center gap-1"
              >
                {(
                  [
                    { id: "grid", label: "Gallery", icon: LayoutGrid },
                    { id: "list", label: "List", icon: List },
                  ] as const
                ).map((v) => {
                  const Icon = v.icon;
                  const active = r2ViewMode === v.id;
                  return (
                    <button
                      key={v.id}
                      onClick={() => setR2ViewMode(v.id)}
                      style={
                        active
                          ? {
                              backgroundColor: "var(--surface)",
                              color: "var(--text-primary)",
                            }
                          : { color: "var(--text-secondary)" }
                      }
                      className="px-3 py-1.5 rounded-xl text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                    >
                      <Icon className="w-3.5 h-3.5" />
                      {v.label}
                    </button>
                  );
                })}
              </div>
            ) : null}

            <button
              onClick={onClose}
              className="p-2 rounded-xl bento-btn-tonal cursor-pointer shrink-0"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Studio Body */}
        {target.kind === "d1" ? (
          <div className="flex-1 min-h-0 flex gap-4 px-6 pb-6 overflow-hidden">
            {/* Left Tables Rail */}
            <div className="w-56 shrink-0 bento-subtile p-3 flex flex-col gap-2 overflow-y-auto">
              <div className="flex items-center justify-between px-1.5 pt-0.5">
                <span
                  style={{ color: "var(--text-muted)" }}
                  className="text-[11px] font-bold uppercase tracking-wider"
                >
                  Tables ({tables.length})
                </span>
                <button
                  onClick={() => void loadSchema()}
                  className="p-1 rounded-lg bento-interactive cursor-pointer"
                  title="Refresh schema"
                >
                  <RefreshCw
                    className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`}
                  />
                </button>
              </div>

              {tables.length === 0 ? (
                <div
                  style={{ color: "var(--text-muted)" }}
                  className="text-xs px-2 py-4"
                >
                  {loading ? "Loading tables…" : "No user tables found."}
                </div>
              ) : (
                <div className="space-y-1">
                  {tables.map((t) => {
                    const active = selectedTable === t.name;
                    return (
                      <button
                        key={t.name}
                        onClick={() => {
                          setSelectedTable(t.name);
                          setPage(0);
                          if (studioTab === "sql") setStudioTab("data");
                          void loadTablePage(
                            target.accountId,
                            target.name,
                            t.name,
                            0
                          );
                        }}
                        style={
                          active
                            ? {
                                backgroundColor: "var(--accent-soft)",
                                color: "var(--accent)",
                              }
                            : { color: "var(--text-secondary)" }
                        }
                        className={`w-full text-left px-3 py-2 rounded-xl text-xs font-mono font-semibold flex items-center gap-2 cursor-pointer truncate ${
                          active ? "" : "bento-interactive"
                        }`}
                      >
                        <Table2 className="w-3.5 h-3.5 shrink-0" />
                        <span className="truncate">{t.name}</span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Right Main Studio Pane */}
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

              {/* DATA TAB */}
              {studioTab === "data" && (
                <>
                  <div className="flex items-center justify-between gap-2.5 flex-wrap shrink-0">
                    <div className="relative flex-1 min-w-44 max-w-xs">
                      <Search
                        style={{ color: "var(--text-muted)" }}
                        className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2"
                      />
                      <input
                        type="text"
                        value={rowSearch}
                        onChange={(e) => setRowSearch(e.target.value)}
                        placeholder="Filter loaded rows…"
                        className="w-full bento-input pl-8 pr-3 py-1.5 text-xs"
                      />
                    </div>

                    <div className="flex items-center gap-2 text-xs">
                      {totalRows !== null && (
                        <span
                          style={{ color: "var(--text-muted)" }}
                          className="font-mono"
                        >
                          {totalRows.toLocaleString()} total row(s)
                        </span>
                      )}
                      <button
                        onClick={handleCopyCsv}
                        className="px-2.5 py-1.5 rounded-xl font-semibold bento-btn-tonal flex items-center gap-1 cursor-pointer"
                      >
                        <Copy className="w-3 h-3" />
                        {copiedMsg === "Copied CSV" ? "Copied!" : "CSV"}
                      </button>
                      <button
                        onClick={handleCopyJson}
                        className="px-2.5 py-1.5 rounded-xl font-semibold bento-btn-tonal flex items-center gap-1 cursor-pointer"
                      >
                        <Copy className="w-3 h-3" />
                        {copiedMsg === "Copied JSON" ? "Copied!" : "JSON"}
                      </button>

                      {/* Pagination */}
                      <div className="flex items-center gap-1">
                        <button
                          disabled={page === 0 || !selectedTable || loading}
                          onClick={() => {
                            if (!selectedTable) return;
                            const next = Math.max(0, page - 1);
                            setPage(next);
                            void loadTablePage(
                              target.accountId,
                              target.name,
                              selectedTable,
                              next
                            );
                          }}
                          className="p-1.5 rounded-xl bento-btn-tonal disabled:opacity-40 cursor-pointer"
                        >
                          <ChevronLeft className="w-3.5 h-3.5" />
                        </button>
                        <span className="font-mono px-1.5">
                          {page + 1}/{totalPages}
                        </span>
                        <button
                          disabled={
                            page + 1 >= totalPages || !selectedTable || loading
                          }
                          onClick={() => {
                            if (!selectedTable) return;
                            const next = page + 1;
                            setPage(next);
                            void loadTablePage(
                              target.accountId,
                              target.name,
                              selectedTable,
                              next
                            );
                          }}
                          className="p-1.5 rounded-xl bento-btn-tonal disabled:opacity-40 cursor-pointer"
                        >
                          <ChevronRight className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  </div>

                  {/* Data Table */}
                  <div className="flex-1 min-h-0 bento-subtile overflow-auto">
                    {!tableData || filteredRows.length === 0 ? (
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="p-10 text-center text-sm"
                      >
                        {loading
                          ? "Loading rows…"
                          : "No rows on this page."}
                      </div>
                    ) : (
                      <table className="w-full text-left text-xs font-mono border-collapse">
                        <thead className="sticky top-0 z-10">
                          <tr
                            style={{
                              backgroundColor: "var(--surface)",
                              color: "var(--text-muted)",
                            }}
                          >
                            {tableData.columns.map((c) => (
                              <th
                                key={c}
                                className="px-3.5 py-2.5 font-bold whitespace-nowrap"
                              >
                                {c}
                              </th>
                            ))}
                          </tr>
                        </thead>
                        <tbody>
                          {filteredRows.map((row, idx) => (
                            <tr
                              key={idx}
                              onClick={() => {
                                const obj: Record<string, unknown> = {};
                                tableData.columns.forEach((col, ci) => {
                                  obj[col] = row[ci];
                                });
                                setInspectedRow(obj);
                              }}
                              className="bento-interactive cursor-pointer"
                            >
                              {row.map((cell, ci) => (
                                <td
                                  key={ci}
                                  className="px-3.5 py-2 max-w-xs truncate"
                                  title={formatCell(cell)}
                                >
                                  {cell === null ? (
                                    <span
                                      style={{ color: "var(--text-muted)" }}
                                      className="italic"
                                    >
                                      NULL
                                    </span>
                                  ) : (
                                    formatCell(cell)
                                  )}
                                </td>
                              ))}
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    )}
                  </div>

                  {/* Clicked Row Inspector */}
                  {inspectedRow && (
                    <div className="bento-subtile p-3.5 max-h-44 overflow-auto shrink-0 space-y-1.5">
                      <div className="flex items-center justify-between text-xs">
                        <span
                          style={{ color: "var(--accent)" }}
                          className="font-bold uppercase tracking-wider"
                        >
                          Row Inspector (JSON)
                        </span>
                        <button
                          onClick={() => setInspectedRow(null)}
                          style={{ color: "var(--text-muted)" }}
                          className="cursor-pointer hover:underline"
                        >
                          Close
                        </button>
                      </div>
                      <pre className="font-mono text-xs whitespace-pre-wrap break-all">
                        {JSON.stringify(inspectedRow, null, 2)}
                      </pre>
                    </div>
                  )}
                </>
              )}

              {/* SCHEMA & INDEXES TAB */}
              {studioTab === "schema" && (
                <div className="flex-1 overflow-y-auto space-y-4 pr-1">
                  <div className="bento-subtile p-4 space-y-2.5">
                    <div className="text-xs font-bold uppercase tracking-wider">
                      Columns — {selectedTable ?? "Select a table"}
                    </div>
                    {tableColumns && tableColumns.rows.length > 0 ? (
                      <table className="w-full text-left text-xs font-mono">
                        <thead style={{ color: "var(--text-muted)" }}>
                          <tr>
                            <th className="py-1.5 pr-3">Column</th>
                            <th className="py-1.5 pr-3">Type</th>
                            <th className="py-1.5 pr-3">Nullable</th>
                            <th className="py-1.5 pr-3">Default</th>
                            <th className="py-1.5">Key</th>
                          </tr>
                        </thead>
                        <tbody>
                          {tableColumns.rows.map((r, i) => (
                            <tr key={i}>
                              <td className="py-1.5 pr-3 font-bold">
                                {String(r[1] ?? "")}
                              </td>
                              <td
                                style={{ color: "var(--accent)" }}
                                className="py-1.5 pr-3"
                              >
                                {String(r[2] ?? "ANY")}
                              </td>
                              <td className="py-1.5 pr-3">
                                {Number(r[3]) === 1 ? "NOT NULL" : "nullable"}
                              </td>
                              <td
                                style={{ color: "var(--text-muted)" }}
                                className="py-1.5 pr-3"
                              >
                                {formatCell(r[4])}
                              </td>
                              <td className="py-1.5">
                                {Number(r[5]) >= 1 && (
                                  <span
                                    style={{
                                      backgroundColor: "var(--accent-soft)",
                                      color: "var(--accent)",
                                    }}
                                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-bold"
                                  >
                                    <KeyRound className="w-2.5 h-2.5" />
                                    PK
                                  </span>
                                )}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    ) : (
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-xs"
                      >
                        No column metadata available.
                      </div>
                    )}
                  </div>

                  <div className="bento-subtile p-4 space-y-2">
                    <div className="text-xs font-bold uppercase tracking-wider">
                      Indexes ({indexesForSelected.length})
                    </div>
                    {indexesForSelected.length === 0 ? (
                      <div
                        style={{ color: "var(--sev-high-fg)" }}
                        className="text-xs font-semibold"
                      >
                        No custom secondary indexes found on this table.
                      </div>
                    ) : (
                      indexesForSelected.map((idx) => (
                        <div key={idx.name} className="font-mono text-xs">
                          <strong>{idx.name}</strong>:{" "}
                          <span style={{ color: "var(--text-secondary)" }}>
                            {idx.sql || "(auto-index)"}
                          </span>
                        </div>
                      ))
                    )}
                  </div>

                  {selectedTableDdl && (
                    <div className="bento-subtile p-4 space-y-2">
                      <div className="text-xs font-bold uppercase tracking-wider">
                        CREATE TABLE DDL
                      </div>
                      <pre className="font-mono text-xs whitespace-pre-wrap break-all">
                        {selectedTableDdl}
                      </pre>
                    </div>
                  )}
                </div>
              )}

              {/* SQL / EXPLAIN TAB */}
              {studioTab === "sql" && (
                <div className="flex-1 min-h-0 flex flex-col gap-3">
                  <div className="flex items-center gap-2 flex-wrap">
                    {selectedTable && (
                      <button
                        onClick={() => {
                          const q = `EXPLAIN QUERY PLAN SELECT * FROM ${escapeIdent(selectedTable)} LIMIT 25;`;
                          setSql(q);
                          void runCustomSql(q);
                        }}
                        className="px-3 py-1.5 rounded-xl text-xs font-semibold bento-btn-tonal cursor-pointer"
                      >
                        EXPLAIN {selectedTable}
                      </button>
                    )}
                    <button
                      onClick={() => {
                        setSql(SCHEMA_SQL);
                        void runCustomSql(SCHEMA_SQL);
                      }}
                      className="px-3 py-1.5 rounded-xl text-xs font-semibold bento-btn-tonal cursor-pointer"
                    >
                      All Tables &amp; Indexes
                    </button>
                  </div>

                  <textarea
                    rows={3}
                    value={sql}
                    onChange={(e) => setSql(e.target.value)}
                    className="w-full bento-input p-3.5 font-mono text-xs resize-y shrink-0"
                    placeholder="Enter read-only SELECT, EXPLAIN QUERY PLAN, or PRAGMA query…"
                  />

                  <div className="flex items-center justify-between gap-2 shrink-0">
                    <span
                      style={{ color: "var(--text-muted)" }}
                      className="text-xs"
                    >
                      Mutating SQL (INSERT / UPDATE / DELETE / DROP) is strictly
                      blocked locally.
                    </span>
                    <button
                      onClick={() => void runCustomSql(sql)}
                      disabled={loading}
                      className="px-4 py-2 text-xs font-semibold bento-btn-primary disabled:opacity-50 flex items-center gap-1.5 cursor-pointer"
                    >
                      <Play className="w-3.5 h-3.5" />
                      {loading ? "Running…" : "Run Read-Only Query"}
                    </button>
                  </div>

                  {sqlResult && (
                    <div className="flex-1 min-h-0 flex flex-col gap-2">
                      <div
                        style={{ color: "var(--text-muted)" }}
                        className="text-xs font-mono"
                      >
                        {sqlResult.rows.length} row(s) • {sqlResult.rows_read}{" "}
                        rows read • {sqlResult.duration_ms.toFixed(1)} ms
                      </div>
                      <div className="flex-1 min-h-0 bento-subtile overflow-auto">
                        <table className="w-full text-left text-xs font-mono">
                          <thead className="sticky top-0">
                            <tr
                              style={{
                                backgroundColor: "var(--surface)",
                                color: "var(--text-muted)",
                              }}
                            >
                              {sqlResult.columns.map((c) => (
                                <th key={c} className="px-3 py-2 font-bold">
                                  {c}
                                </th>
                              ))}
                            </tr>
                          </thead>
                          <tbody>
                            {sqlResult.rows.map((row, idx) => (
                              <tr key={idx}>
                                {row.map((cell, ci) => (
                                  <td
                                    key={ci}
                                    className="px-3 py-2 max-w-md break-words"
                                  >
                                    {formatCell(cell)}
                                  </td>
                                ))}
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        ) : target.kind === "r2" ? (
          <R2MediaStudio
            accountId={target.accountId}
            bucketName={target.name}
            viewMode={r2ViewMode}
            onStatsChange={setR2Stats}
          />
        ) : (
          <KvStudio
            accountId={target.accountId}
            namespaceName={target.name}
            onStatsChange={setKvKeyCount}
          />
        )}
      </div>
    </div>
  );
}
