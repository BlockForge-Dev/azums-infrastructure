import { useMemo, useState, type ReactNode } from "react";
import {
  ArrowDown,
  ArrowUp,
  Bookmark,
  ChevronLeft,
  ChevronRight,
  Download,
  Inbox,
  Search,
  X,
} from "lucide-react";
import { useRecords } from "./data";
import { useCC } from "./state";
import { applyTableQuery, toCsv, type TableQuery } from "./table-view";
// ---- Small primitives ----
type Tone = "ok" | "warn" | "bad" | "info" | "muted";
const TONE: Record<Tone, string> = {
  ok: "border-success/35 bg-success-soft text-success",
  warn: "border-warning/35 bg-warning-soft text-warning",
  bad: "border-destructive/35 bg-destructive/10 text-destructive",
  info: "border-info/35 bg-info/10 text-info",
  muted: "border-border bg-secondary text-muted-foreground",
};
export function Pill({
  tone = "muted",
  children,
  dot,
}: {
  tone?: Tone;
  children: ReactNode;
  dot?: boolean;
}) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 whitespace-nowrap rounded-full border px-2 py-0.5 text-[11px] font-medium transition-colors ${TONE[tone]}`}
    >
      {dot && (
        <span
          className={`h-1.5 w-1.5 rounded-full bg-current ${tone === "bad" || tone === "warn" ? "cc-pulse" : ""}`}
        />
      )}
      {children}
    </span>
  );
}
const TONE_WORDS: [RegExp, Tone][] = [
  [
    /^(critical|sev1|failed|suspended|past due|confirmed match|rejected|disconnected|closed — action|unknown|test failed|escalated)/i,
    "bad",
  ],
  [
    /^(high|sev2|pending|partial|under review|restricted|potential|in review|documents|investigating|identified|degraded|verification|unresolved|awaiting|open|reinstatement|test pending|invoice pending|refunded|credited|medium|waiting)/i,
    "warn",
  ],
  [
    /^(active|confirmed|clear|approved|verified|paid|resolved|connected|current|test success|low|monitoring|closed)/i,
    "ok",
  ],
  [/^(configured|trial|sev3|sev4|info)/i, "info"],
];
export const toneFor = (v: string): Tone =>
  TONE_WORDS.find(([re]) => re.test(v))?.[1] ?? "muted";
export const Status = ({ v }: { v: string }) => (
  <Pill tone={toneFor(v)} dot>
    {v}
  </Pill>
);

export function Panel({
  title,
  action,
  children,
  className = "",
}: {
  title?: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={`cc-card cc-fade min-w-0 p-4 ${className}`}>
      {(title || action) && (
        <div className="mb-3 grid grid-cols-[minmax(0,1fr)_auto] items-center gap-2">
          <h3 className="truncate text-sm font-semibold">{title}</h3>
          {action}
        </div>
      )}
      {children}
    </section>
  );
}
export function Metric({
  label,
  value,
  sub,
  tone,
  series,
}: {
  label: string;
  value: ReactNode;
  sub?: ReactNode;
  tone?: Tone | undefined;
  series?: number[];
}) {
  return (
    <div className="cc-card cc-fade min-w-0 p-4">
      <p className="truncate text-[11px] font-medium uppercase tracking-wider text-muted-foreground">
        {label}
      </p>
      <p
        className={`mt-1.5 text-2xl font-semibold tabular-nums ${tone === "bad" ? "text-destructive" : tone === "warn" ? "text-warning" : ""}`}
      >
        {value}
      </p>
      {sub && (
        <p className="mt-0.5 truncate text-xs text-muted-foreground">{sub}</p>
      )}
      {series && <Sparkline data={series} className="mt-2 h-8 w-full" />}
    </div>
  );
}
export function Sparkline({
  data,
  className = "",
  area = true,
}: {
  data: number[];
  className?: string;
  area?: boolean;
}) {
  if (data.length < 2)
    return <svg viewBox="0 0 100 38" className={className} aria-hidden />;
  const max = Math.max(...data),
    min = Math.min(...data),
    span = max - min || 1;
  const pts = data.map(
    (v, i) =>
      `${(i / (data.length - 1)) * 100},${36 - ((v - min) / span) * 32}`,
  );
  return (
    <svg
      viewBox="0 0 100 38"
      preserveAspectRatio="none"
      className={className}
      aria-hidden
    >
      {area && (
        <polygon
          points={`0,38 ${pts.join(" ")} 100,38`}
          fill="var(--chart-fill)"
        />
      )}
      <polyline
        points={pts.join(" ")}
        fill="none"
        stroke="var(--chart-line)"
        strokeWidth="1.6"
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  );
}
export function EmptyState({ text }: { text: string }) {
  return (
    <div className="grid place-items-center gap-2 py-10 text-sm text-muted-foreground">
      <Inbox size={18} />
      {text}
    </div>
  );
}
export const usd = (n: number, max = 0) =>
  n.toLocaleString("en-US", {
    style: "currency",
    currency: "USD",
    maximumFractionDigits: max,
  });

export function download(name: string, csv: string) {
  const url = URL.createObjectURL(new Blob([csv], { type: "text/csv" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  URL.revokeObjectURL(url);
}

// ---- Data table ----
export interface Column<T> {
  key: string;
  label: string;
  exportLabel?: string;
  get: (r: T) => string | number;
  compare?: (left: T, right: T) => number;
  render?: (r: T) => ReactNode;
  className?: string;
}
export interface FilterDef<T> {
  key: string;
  label: string;
  exportLabel?: string;
  get: (r: T) => string;
}
interface SavedView {
  name: string;
  q: string;
  filters: Record<string, string>;
  sortKey: string | null;
  sortDir: "asc" | "desc";
}

export function DataTable<T extends { id: string }>({
  id,
  rows,
  columns,
  filters = [],
  onOpen,
  exportName,
}: {
  id: string;
  rows: T[];
  columns: Column<T>[];
  filters?: FilterDef<T>[];
  onOpen?: (r: T) => void;
  exportName?: string;
}) {
  const data = useRecords();
  const { section } = useCC();
  const available =
    section !== "overview" &&
    section !== "providers" &&
    data.raw[section]?.data_state === "available";
  const [query, setQuery] = useState<TableQuery>({
    q: "",
    filters: {},
    sortKey: null,
    sortDir: "asc",
    page: 1,
    pageSize: 8,
  });
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [views, setViews] = useState<SavedView[]>([]);

  const persist = (v: SavedView[]) => {
    setViews(v);
  };
  const getters = useMemo(
    () => Object.fromEntries(filters.map((f) => [f.key, f.get])),
    [filters],
  );
  const result = applyTableQuery(rows, columns, query, getters);
  const options = (f: FilterDef<T>) => [...new Set(rows.map(f.get))].sort();
  const set = (patch: Partial<TableQuery>) =>
    setQuery((q) => ({ ...q, page: 1, ...patch }));
  const allOnPage =
    result.rows.length > 0 && result.rows.every((r) => selected.has(r.id));
  const ctl =
    "h-8 rounded-md border border-border bg-background px-2 text-xs outline-hidden focus:border-primary";

  function exportCsv() {
    const src = selected.size
      ? result.all.filter((r) => selected.has(r.id))
      : result.all;
    download(
      `${exportName ?? id}.csv`,
      toCsv(
        columns.map((c) => c.exportLabel ?? c.label),
        src.map((r) => columns.map((c) => c.get(r))),
      ),
    );
  }
  return (
    <div className="cc-card cc-fade min-w-0 overflow-hidden">
      <div className="flex flex-wrap items-center gap-2 border-b border-border p-3">
        <label className="relative min-w-[180px] flex-1">
          <Search
            size={13}
            className="pointer-events-none absolute left-2 top-1/2 -translate-y-1/2 text-muted-foreground"
          />
          <input
            aria-label="Search table"
            value={query.q}
            onChange={(e) => set({ q: e.target.value })}
            placeholder="Search…"
            className={`${ctl} w-full pl-7`}
          />
        </label>
        {filters.map((f) => (
          <select
            key={f.key}
            aria-label={f.label}
            className={ctl}
            value={query.filters[f.key] ?? ""}
            onChange={(e) =>
              set({ filters: { ...query.filters, [f.key]: e.target.value } })
            }
          >
            <option value="">{f.label}: all</option>
            {options(f).map((o) => (
              <option key={o} value={o}>
                {o}
              </option>
            ))}
          </select>
        ))}
        <select
          aria-label="Saved views"
          className={ctl}
          value=""
          onChange={(e) => {
            const v = views.find((x) => x.name === e.target.value);
            if (e.target.value === "__save") {
              const name = window.prompt("Name this view");
              if (name)
                persist([
                  ...views.filter((x) => x.name !== name),
                  {
                    name,
                    q: query.q,
                    filters: query.filters,
                    sortKey: query.sortKey,
                    sortDir: query.sortDir,
                  },
                ]);
            } else if (e.target.value === "__clear") persist([]);
            else if (v)
              set({
                q: v.q,
                filters: v.filters,
                sortKey: v.sortKey,
                sortDir: v.sortDir,
              });
          }}
        >
          <option value="">
            Views{views.length ? ` (${views.length})` : ""}
          </option>
          {views.map((v) => (
            <option key={v.name} value={v.name}>
              {v.name}
            </option>
          ))}
          <option value="__save">+ Save current view</option>
          {views.length > 0 && (
            <option value="__clear">Clear saved views</option>
          )}
        </select>
        <button
          onClick={exportCsv}
          className={`${ctl} inline-flex items-center gap-1.5 hover:bg-secondary`}
        >
          <Download size={12} />
          Export{selected.size ? ` ${selected.size}` : ""}
        </button>
        {(query.q || Object.values(query.filters).some(Boolean)) && (
          <button
            onClick={() => set({ q: "", filters: {} })}
            className={`${ctl} inline-flex items-center gap-1`}
          >
            <X size={12} />
            Reset
          </button>
        )}
      </div>
      <div className="overflow-x-auto">
        <table className="w-full min-w-[640px] text-left text-sm">
          <thead className="bg-secondary/60 text-[11px] uppercase tracking-wider text-muted-foreground">
            <tr>
              <th className="w-8 px-3 py-2">
                <input
                  type="checkbox"
                  aria-label="Select page"
                  checked={allOnPage}
                  onChange={() =>
                    setSelected((s) => {
                      const n = new Set(s);
                      result.rows.forEach((r) =>
                        allOnPage ? n.delete(r.id) : n.add(r.id),
                      );
                      return n;
                    })
                  }
                />
              </th>
              {columns.map((c) => (
                <th
                  key={c.key}
                  className={`px-3 py-2 font-medium ${c.className ?? ""}`}
                >
                  <button
                    className="inline-flex items-center gap-1 hover:text-foreground"
                    onClick={() =>
                      setQuery((q) => ({
                        ...q,
                        sortKey: c.key,
                        sortDir:
                          q.sortKey === c.key && q.sortDir === "asc"
                            ? "desc"
                            : "asc",
                      }))
                    }
                  >
                    {c.label}
                    {query.sortKey === c.key &&
                      (query.sortDir === "asc" ? (
                        <ArrowUp size={11} />
                      ) : (
                        <ArrowDown size={11} />
                      ))}
                  </button>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {result.rows.map((r) => (
              <tr
                key={r.id}
                onClick={() => onOpen?.(r)}
                className={`border-t border-border transition-colors hover:bg-secondary/50 ${onOpen ? "cursor-pointer" : ""} ${selected.has(r.id) ? "bg-primary/5" : ""}`}
              >
                <td
                  className="px-3 py-2.5"
                  onClick={(e) => e.stopPropagation()}
                >
                  <input
                    type="checkbox"
                    aria-label={`Select ${r.id}`}
                    checked={selected.has(r.id)}
                    onChange={() =>
                      setSelected((s) => {
                        const n = new Set(s);
                        if (n.has(r.id)) n.delete(r.id);
                        else n.add(r.id);
                        return n;
                      })
                    }
                  />
                </td>
                {columns.map((c) => (
                  <td
                    key={c.key}
                    className={`px-3 py-2.5 align-middle ${c.className ?? ""}`}
                  >
                    {c.render ? c.render(r) : c.get(r)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
        {result.total === 0 && (
          <EmptyState
            text={
              data.loading
                ? "Loading records..."
                : data.error
                  ? "Records could not be loaded."
                  : available
                    ? "No records match these filters."
                    : "No records available yet."
            }
          />
        )}
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border px-3 py-2 text-xs text-muted-foreground">
        <span>
          {available ? `${result.total} records` : "Records unavailable"}
          {selected.size
            ? ` · ${selected.size} selected (read-only bulk: export)`
            : ""}
          {views.length ? (
            <>
              {" "}
              · <Bookmark size={10} className="inline" /> {views.length} saved
            </>
          ) : null}
        </span>
        <span className="inline-flex items-center gap-1">
          <button
            aria-label="Previous page"
            disabled={result.page <= 1}
            onClick={() => setQuery((q) => ({ ...q, page: result.page - 1 }))}
            className="rounded p-1 hover:bg-secondary disabled:opacity-40"
          >
            <ChevronLeft size={14} />
          </button>
          Page {result.page} of {result.pages}
          <button
            aria-label="Next page"
            disabled={result.page >= result.pages}
            onClick={() => setQuery((q) => ({ ...q, page: result.page + 1 }))}
            className="rounded p-1 hover:bg-secondary disabled:opacity-40"
          >
            <ChevronRight size={14} />
          </button>
        </span>
      </div>
    </div>
  );
}
