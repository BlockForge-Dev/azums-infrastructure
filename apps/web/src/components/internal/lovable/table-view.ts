// Pure helpers for Command Center tables: search, filter, sort, paginate.
export interface TableQuery {
  q: string;
  filters: Record<string, string>;
  sortKey: string | null;
  sortDir: "asc" | "desc";
  page: number;
  pageSize: number;
}
export interface Accessor<T> {
  key: string;
  get: (row: T) => string | number;
  compare?: (left: T, right: T) => number;
}

export function applyTableQuery<T>(
  rows: T[],
  cols: Accessor<T>[],
  query: TableQuery,
  filterGetters: Record<string, (row: T) => string>,
) {
  const q = query.q.trim().toLowerCase();
  let out = rows.filter((r) => {
    if (q && !cols.some((c) => String(c.get(r)).toLowerCase().includes(q)))
      return false;
    for (const [k, v] of Object.entries(query.filters)) {
      const g = filterGetters[k];
      if (v && g && g(r) !== v) return false;
    }
    return true;
  });
  const col = cols.find((c) => c.key === query.sortKey);
  if (col) {
    const dir = query.sortDir === "asc" ? 1 : -1;
    out = [...out].sort((a, b) => {
      if (col.compare) return col.compare(a, b) * dir;
      const x = col.get(a),
        y = col.get(b);
      return (
        (typeof x === "number" && typeof y === "number"
          ? x - y
          : String(x).localeCompare(String(y))) * dir
      );
    });
  }
  const pages = Math.max(1, Math.ceil(out.length / query.pageSize));
  const page = Math.min(Math.max(1, query.page), pages);
  return {
    total: out.length,
    pages,
    page,
    all: out,
    rows: out.slice((page - 1) * query.pageSize, page * query.pageSize),
  };
}

export function toCsv(headers: string[], rows: (string | number)[][]): string {
  const esc = (v: string | number) => {
    const raw = String(v);
    const s = /^[=+\-@\t\r]/.test(raw) ? `'${raw}` : raw;
    return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
  };
  return [headers, ...rows].map((r) => r.map(esc).join(",")).join("\n");
}
