import { useQuery } from "@tanstack/react-query";
import { PlugZap, ArrowUpRight } from "lucide-react";
import { customerIntegrations, type Integrations } from "@/api/integrations";
import { useSession } from "./session";
import { displayError } from "@/api/display-error";

const labels = {
  available: "Available",
  limited: "Partly connected",
  unavailable: "Not connected",
};
export function ConnectionsView({ data }: { data: Integrations }) {
  return (
    <div className="space-y-5" data-testid="connections-view">
      <div className="grid gap-3 md:grid-cols-3">
        {data.providers.map((p) => (
          <article key={p.id} className="rounded-xl border border-border p-4">
            <h3 className="text-sm font-semibold capitalize">{p.id}</h3>
            <p className="mt-2 text-xs font-medium text-primary">
              {!p.configured
                ? "Not configured"
                : p.connection === "connected"
                  ? "Connection verified"
                  : p.connection === "unavailable"
                    ? "Connection check failed"
                    : "Configured; connection not checked here"}
            </p>
            <p className="mt-2 text-xs leading-relaxed text-muted-foreground">
              {p.detail}
            </p>
            {p.checked_at_epoch !== null && (
              <p className="mt-2 text-[11px] text-muted-foreground">
                Checked {new Date(p.checked_at_epoch * 1000).toLocaleString()}
              </p>
            )}
          </article>
        ))}
      </div>
      <div className="divide-y divide-border">
        {data.modules.map((module) => (
          <article key={module.id} className="py-3 first:pt-0">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <a
                href={module.href}
                className="inline-flex items-center gap-1 text-sm font-medium hover:text-primary"
              >
                {module.title}
                <ArrowUpRight size={13} />
              </a>
              <span className="rounded-full border border-border px-2 py-1 text-[11px] text-muted-foreground">
                {labels[module.status]}
              </span>
            </div>
            <p className="mt-2 text-xs leading-relaxed text-muted-foreground">
              {module.detail}
            </p>
          </article>
        ))}
      </div>
      <p className="text-xs leading-relaxed text-muted-foreground">
        Real-money execution is disabled. Availability does not grant access;
        your workspace permissions and backend checks still apply.
      </p>
    </div>
  );
}
export function WorkspaceConnections() {
  const { session, org } = useSession();
  const query = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "integrations"],
    queryFn: ({ signal }) => customerIntegrations(org.id, signal),
    retry: false,
    staleTime: 30000,
  });
  return (
    <details className="rounded-xl border border-border bg-card p-5">
      <summary className="cursor-pointer text-sm font-semibold">
        <PlugZap size={16} className="mr-2 inline" />
        Workspace connections
      </summary>
      <div className="mt-5">
        {query.isPending && (
          <p role="status" className="text-sm text-muted-foreground">
            Checking workspace connections...
          </p>
        )}
        {query.error && (
          <p role="alert" className="text-sm text-destructive">
            {displayError(query.error)}
          </p>
        )}
        {query.data && !query.isError && <ConnectionsView data={query.data} />}
        <button
          disabled={query.isFetching}
          onClick={() => void query.refetch()}
          className="mt-4 rounded-lg border border-border px-3 py-2 text-xs"
        >
          {query.isFetching ? "Checking..." : "Refresh connections"}
        </button>
      </div>
    </details>
  );
}
