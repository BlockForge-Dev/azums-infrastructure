import { useEffect, useState } from "react";
import { Download, Inbox, Search, RefreshCw, ShieldCheck } from "lucide-react";
import { z } from "zod";
import {
  StaffError,
  staffRequest,
  staffSection,
  type StaffSectionId,
} from "@/api/staff";
import { money } from "@/api/commercial";
import { Button } from "@/components/ui/button";
import { csvCell } from "../connected/billing-data";
type Data = z.infer<typeof staffSection>;
export function StaffSectionRecords({
  id,
  environment,
  canRead,
  onExpired,
}: {
  id: StaffSectionId;
  environment: string;
  canRead: boolean;
  onExpired: () => void;
}) {
  const [data, setData] = useState<Data | null>(null),
    [error, setError] = useState("");
  const [loading, setLoading] = useState(true),
    [version, setVersion] = useState(0),
    [query, setQuery] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    let active = true;
    setData(null);
    setError("");
    setLoading(true);
    if (!canRead) {
      setLoading(false);
      setError(
        "Detailed records require an explicit platform-read staff grant.",
      );
      return () => controller.abort();
    }
    void staffRequest(
      `sections/${id}`,
      staffSection,
      undefined,
      controller.signal,
    )
      .then((value) => {
        if (value.section !== id || value.environment !== environment)
          throw Error(
            "The record response belongs to a different section or environment.",
          );
        if (active) setData(value);
      })
      .catch((e) => {
        if (active) {
          setData(null);
          if (e instanceof StaffError && e.status === 401) onExpired();
          else
            setError(
              e instanceof Error ? e.message : "Unable to load these records.",
            );
        }
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
      controller.abort();
    };
  }, [id, environment, canRead, version, onExpired]);
  const rows =
    data?.rows.filter((row) =>
      Object.values(row).join(" ").toLowerCase().includes(query.toLowerCase()),
    ) ?? [];
  function exportRows() {
    if (!data) return;
    const csv = [
      data.columns.map(
        (c) => `${c.label}${c.kind === "money" ? " (minor units)" : ""}`,
      ),
      ...rows.map((row) => data.columns.map((c) => row[c.key] ?? "")),
    ]
      .map((r) => r.map(csvCell).join(","))
      .join("\r\n");
    const url = URL.createObjectURL(
        new Blob([csv], { type: "text/csv;charset=utf-8" }),
      ),
      a = document.createElement("a");
    a.href = url;
    a.download = `azums-admin-${id}.csv`;
    document.body.append(a);
    a.click();
    a.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 0);
  }
  if (loading)
    return (
      <section className="cc-card p-6">
        <p role="status">Loading verified records…</p>
      </section>
    );
  if (error)
    return (
      <section className="cc-card space-y-3 p-6">
        <p role="alert">{error}</p>
        <Button variant="outline" onClick={() => setVersion((n) => n + 1)}>
          <RefreshCw size={14} />
          Retry records
        </Button>
      </section>
    );
  if (!data) return null;
  return (
    <>
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">{data.title}</h1>
          <p className="mt-1 text-sm text-muted-foreground">
            {data.description}
          </p>
        </div>
        <span className="rounded-full border border-border px-3 py-1 text-xs">
          {data.environment}
        </span>
      </div>
      <div className="grid gap-3 sm:grid-cols-3">
        <Metric
          label="Records"
          value={
            data.total_count === null
              ? "Not connected"
              : data.total_count.toLocaleString("en-US")
          }
        />
        <Metric
          label="Record source"
          value={
            data.data_state === "available"
              ? "Azums backend"
              : "Awaiting integration"
          }
        />
        <Metric label="Staff access" value="Verified · Read only" />
      </div>
      <section className="cc-card overflow-hidden">
        <div className="flex flex-wrap items-center gap-3 border-b border-border p-3">
          <label className="flex min-w-0 flex-1 items-center gap-2 rounded-lg border border-border bg-background px-3 py-2 text-sm">
            <Search size={14} />
            <input
              className="min-w-0 flex-1 bg-transparent outline-none"
              aria-label={`Search ${data.title}`}
              placeholder="Search loaded records…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>
          <Button size="sm" variant="outline" onClick={exportRows}>
            <Download size={14} />
            Export
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => setVersion((n) => n + 1)}
            aria-label="Refresh section records"
          >
            <RefreshCw size={14} />
          </Button>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full min-w-[640px] text-left text-sm">
            <thead className="bg-secondary/60 text-xs text-muted-foreground">
              <tr>
                {data.columns.map((c) => (
                  <th className="px-4 py-3 font-medium" key={c.key}>
                    {c.label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr
                  key={row["id"]}
                  className="border-t border-border hover:bg-secondary/40"
                >
                  {data.columns.map((c) => (
                    <td
                      key={c.key}
                      className="max-w-sm break-words px-4 py-3 align-top"
                    >
                      {c.kind === "money"
                        ? money(row[c.key]!, row["currency"]!)
                        : row[c.key] || "—"}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {!rows.length && (
          <div className="grid place-items-center gap-2 px-5 py-10 text-center text-sm text-muted-foreground">
            <Inbox size={22} />
            <p>
              {query
                ? "No records match this search."
                : data.data_state === "not_connected"
                  ? "This page is ready for genuine records when the workflow is connected."
                  : "No records have been created in this environment."}
            </p>
            {query && (
              <Button size="sm" variant="outline" onClick={() => setQuery("")}>
                Clear search
              </Button>
            )}
          </div>
        )}
        <div className="border-t border-border px-4 py-3 text-xs text-muted-foreground">
          Showing {rows.length}
          {data.total_count !== null ? ` of ${data.total_count}` : ""} · Latest{" "}
          {data.limit} records maximum
        </div>
      </section>
      <section className="cc-card flex items-start gap-3 p-4 text-sm text-muted-foreground">
        <ShieldCheck className="shrink-0 text-primary" size={18} />
        <p>{data.note}</p>
      </section>
    </>
  );
}
function Metric({ label, value }: { label: string; value: string }) {
  return (
    <article className="cc-card min-w-0 p-4">
      <p className="text-xs uppercase tracking-wide text-muted-foreground">
        {label}
      </p>
      <p className="mt-2 break-words text-xl font-semibold">{value}</p>
    </article>
  );
}
