import { useQuery } from "@tanstack/react-query";
import {
  RefreshCw,
  CheckCircle,
  CircleDashed,
  ArrowDownLeft,
} from "lucide-react";
import { nativeCall } from "@/api/native-financial";
import { formatUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import { PageHeader, MetricCard, EmptyState } from "./design-primitives";
import { ErrorNotice, useSession } from "./session";
import { ServiceGuide } from "./service-guide";
import { NativeOutcomeAction, NativeSignedReceipts } from "./native-outcomes";

const labels: Record<string, string> = {
  "deposit.finalized_testnet": "Deposit finalized",
  "deposit.conflict": "Deposit needs review",
  "transfer.finalized_testnet": "Transfer finalized",
  "transfer.failed_finalized_testnet": "Transfer failed on the network",
  "transfer.awaiting_customer_signature": "Transfer prepared for approval",
  "batch.registered": "Batch registered",
};
export function NativeRecords({ recovery = false }: { recovery?: boolean }) {
  const { session, org } = useSession();
  const records = useQuery({
    queryKey: [
      session.user.id,
      org.environment,
      org.id,
      [...org.permissions].sort().join(","),
      "native-records",
    ],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_records",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 15000,
  });
  const value = records.isError ? undefined : records.data;
  return (
    <>
      <PageHeader
        eyebrow="Operations"
        title={recovery ? "Recovery" : "Verified Outcomes"}
        description={
          recovery
            ? "Investigate the original transfer without creating a replacement payment."
            : "Review network settlement evidence separately from business fulfillment."
        }
        actions={
          <Button variant="outline" onClick={() => void records.refetch()}>
            <RefreshCw size={16} />
            Refresh
          </Button>
        }
      />
      <ErrorNotice error={records.error} />
      <div className="metrics-grid">
        <MetricCard
          label="Finalized deposits"
          value={value ? String(value.counts.finalized_deposits) : "—"}
          footnote="Network observations"
          icon={<ArrowDownLeft size={18} />}
        />
        <MetricCard
          label="Finalized transfers"
          value={
            value
              ? String(
                  value.counts.finalized_transfers +
                    value.counts.completed_cross_chain_operations,
                )
              : "—"
          }
          footnote={
            value?.counts.completed_cross_chain_operations
              ? `${value.counts.completed_cross_chain_operations} completed cross-chain workflows included`
              : "Original transaction verified"
          }
          icon={<CheckCircle size={18} />}
        />
        <MetricCard
          label="Needs reconciliation"
          value={value ? String(value.counts.unresolved_transfers) : "—"}
          footnote="Original reservations retained"
          icon={<CircleDashed size={18} />}
        />
      </div>
      <section className="panel">
        {records.isPending ? (
          <p role="status">Loading records...</p>
        ) : records.isError ? null : recovery ? (
          !value?.recovery.length ? (
            <EmptyState
              title="No unresolved transfers recorded"
              description="This view lists original transfers that are signing, submitting or awaiting a confirmed outcome."
            />
          ) : (
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Recorded</th>
                    <th>Amount</th>
                    <th>State</th>
                    <th>Original transaction</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {value.recovery.map((r) => (
                    <tr key={r.id}>
                      <td>{new Date(r.recorded_at).toLocaleString()}</td>
                      <td>
                        {formatUnits(r.amount_raw, 6)} {r.asset}
                      </td>
                      <td>{r.state.replaceAll("_", " ")}</td>
                      <td className="max-w-64 break-all font-mono text-xs">
                        {r.transaction_id ??
                          "Awaiting original signature evidence"}
                      </td>
                      <td>
                        <a
                          href={
                            r.kind === "cross_chain"
                              ? "/app/cross-chain"
                              : "/app/payouts"
                          }
                        >
                          Review original request
                        </a>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )
        ) : !value?.events.length ? (
          <EmptyState
            title="No native settlement records yet"
            description="Verified deposit observations and original payment events appear here as genuine workflows run."
          />
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Recorded</th>
                  <th>Event</th>
                  <th>Service</th>
                  <th>Evidence integrity</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {value.events.map((e) => (
                  <tr key={e.id}>
                    <td>{new Date(e.recorded_at).toLocaleString()}</td>
                    <td>
                      {labels[e.event_type] ??
                        (e.event_type.startsWith("checkout.")
                          ? `Checkout ${e.event_type
                              .slice(9)
                              .replace(/_testnet$/, "")
                              .replaceAll("_", " ")}`
                          : "Payment event")}
                    </td>
                    <td>{e.source_kind}</td>
                    <td>
                      <span
                        className="font-mono text-xs"
                        title={e.evidence_sha256}
                      >
                        {e.evidence_sha256.slice(0, 12)}…
                      </span>
                    </td>
                    <td>
                      {[
                        "checkout",
                        "transfer",
                        "deposit",
                        "cross_chain",
                      ].includes(e.source_kind) && (
                        <NativeOutcomeAction
                          kind={
                            e.source_kind as
                              | "checkout"
                              | "transfer"
                              | "deposit"
                              | "cross_chain"
                          }
                          id={e.source_id}
                        />
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
      <p className="detail-note">
        {recovery
          ? "Uncertain transfers retain their original identity and reservations. Checking a transaction never submits it again."
          : "These are testnet network observations. Signed snapshots preserve the evidence; business assertions remain separate from independently verified ledger credit or fulfillment."}
      </p>
      {!recovery && (
        <NativeSignedReceipts
          key={`${session.user.id}:${org.id}:${org.environment}:${org.permissions.join(",")}`}
        />
      )}
      <ServiceGuide service={recovery ? "recovery" : "outcomes"} />
    </>
  );
}
