import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ArrowRight, RefreshCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { formatUnits } from "@/api/amounts";
import {
  loadWorkflows,
  loadReliability,
  type WorkflowOperation,
} from "@/api/workflows";
import { ErrorNotice, useSession } from "./session";
import { EmptyState, PanelHeading } from "./design-primitives";

const labels: Record<WorkflowOperation["phase"], string> = {
  recorded: "Recorded",
  awaiting_authorization: "Awaiting approval",
  in_progress: "In progress",
  awaiting_payment: "Awaiting payment",
  awaiting_verification: "Checking payment",
  verified: "Verified",
  failed: "Failed",
  cancelled: "Cancelled",
  expired: "Expired",
  reversed: "Reversed",
  needs_review: "Needs review",
};
const names: Record<WorkflowOperation["kind"], string> = {
  wallet_enrollment: "Wallet setup",
  subscription_payment: "Plan payment",
  subscription_setup: "Renewal setup",
  subscription_invoice: "Subscription invoice",
  native_collection: "Receiving account",
  native_deposit: "Deposit observed",
  native_checkout: "Checkout created",
  native_transfer: "USDC transfer",
  native_sweep: "Treasury sweep",
  native_cross_chain: "Cross-chain transfer",
};
export function WorkflowActivity() {
  const { session, org } = useSession();
  return (
    <Activity
      key={[
        session.user.id,
        org.environment,
        org.id,
        [...org.permissions].sort().join(","),
      ].join(":")}
    />
  );
}
function Activity() {
  const { session, org } = useSession();
  const [cursors, setCursors] = useState<(string | undefined)[]>([undefined]);
  const cursor = cursors[cursors.length - 1];
  const key = [
    session.user.id,
    org.environment,
    org.id,
    [...org.permissions].sort().join(","),
    "workflows",
  ];
  const page = useQuery({
    queryKey: [...key, cursor ?? "first"],
    queryFn: ({ signal }) => loadWorkflows(org, cursor, signal),
    retry: false,
    refetchInterval: cursor ? false : 30_000,
  });
  const reliability = useQuery({
    queryKey: [...key, "reliability"],
    queryFn: ({ signal }) => loadReliability(org, signal),
    retry: false,
    refetchInterval: 30_000,
  });
  return (
    <section className="panel" aria-label="Workspace activity">
      <PanelHeading
        title="Workspace activity"
        description="Your wallet, payment and billing activity, with its current status."
        action={
          <Button
            variant="ghost"
            size="sm"
            disabled={page.isFetching}
            onClick={() => {
              void page.refetch();
              void reliability.refetch();
            }}
            aria-label="Refresh workspace activity"
          >
            <RefreshCw size={14} />
            Refresh
          </Button>
        }
      />
      <ErrorNotice error={page.error} />
      {page.isPending ? (
        <p role="status" className="p-5 text-sm text-muted-foreground">
          Loading your activity…
        </p>
      ) : page.isError ? null : !page.data.operations.length ? (
        <EmptyState
          title="Your activity starts here"
          description="Your authorized wallet, payment and subscription records will appear here as you use Azums."
        />
      ) : (
        <div className="table-scroll">
          <table className="data-table">
            <thead>
              <tr>
                <th>Operation</th>
                <th>Amount</th>
                <th>Status</th>
                <th>Request date</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {page.data.operations.map((operation) => (
                <tr key={`${operation.kind}:${operation.id}`}>
                  <td>
                    <strong>{names[operation.kind]}</strong>
                    <small className="block font-mono text-xs text-muted-foreground">
                      {operation.id.slice(0, 8)}
                    </small>
                  </td>
                  <td>
                    {operation.amount
                      ? `${formatUnits(operation.amount.raw, operation.amount.decimals)} ${operation.amount.unit}`
                      : "—"}
                  </td>
                  <td>
                    <span
                      className={
                        operation.attention_required
                          ? "text-amber-600 dark:text-amber-400"
                          : "text-muted-foreground"
                      }
                    >
                      {labels[operation.phase]}
                    </span>
                  </td>
                  <td>
                    <time dateTime={operation.recorded_at}>
                      {new Date(operation.recorded_at).toLocaleString()}
                    </time>
                    {operation.time_basis === "subscription_registered_at" && (
                      <small className="block text-muted-foreground">
                        Original subscription request
                      </small>
                    )}
                  </td>
                  <td>
                    <Button variant="ghost" size="sm" asChild>
                      <a
                        href={operation.source_href}
                        aria-label={`Open ${names[operation.kind].toLowerCase()}`}
                      >
                        <ArrowRight size={14} />
                      </a>
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <div className="table-footer">
        <span>
          {reliability.data && !reliability.isError
            ? `${reliability.data.counts.unresolved_operations} visible requests need review`
            : "Activity follows your workspace permissions"}
        </span>
        <div className="flex gap-2">
          <Button
            variant="ghost"
            size="sm"
            disabled={cursors.length === 1 || page.isFetching}
            onClick={() => setCursors((v) => v.slice(0, -1))}
          >
            Previous
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={!page.data?.next_cursor || page.isFetching}
            onClick={() => {
              const next = page.data?.next_cursor;
              if (next) setCursors((v) => [...v, next]);
            }}
          >
            Next
          </Button>
        </div>
      </div>
    </section>
  );
}
