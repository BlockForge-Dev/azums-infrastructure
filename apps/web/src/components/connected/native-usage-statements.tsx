import { useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { nativeCall, type NativeResponse } from "@/api/native-financial";
import { formatUsdMinor } from "@/api/amounts";
import { ErrorNotice, useSession } from "./session";
type Usage = NativeResponse<"get_v1_organizations_org_native_billing">;
export function NativeUsageStatements({
  value,
  onRefresh,
}: {
  value: Usage | undefined;
  onRefresh: () => Promise<unknown>;
}) {
  const { org, pending } = useSession();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const running = useRef(false);
  async function save(plan: string) {
    if (!value || value.organization_id !== org.id || running.current) return;
    running.current = true;
    setBusy(true);
    setError(undefined);
    try {
      const quote = value.quotes.find((q) => q.plan_id === plan);
      if (!quote) throw Error("Choose a current plan proposal.");
      const body = {
        plan_id: plan as "launch" | "growth" | "scale",
        period: value.usage.period,
        expected_usage_sha256: value.usage.usage_sha256,
        pricing_version: quote.pricing_version,
      };
      const fingerprint = await pending.fingerprint(
        org.id,
        "native-usage-statement",
        body,
        {},
      );
      const key = pending.original(fingerprint) ?? crypto.randomUUID();
      pending.retain(fingerprint, key);
      await nativeCall(
        "post_v1_organizations_org_native_billing_invoices",
        { org: org.id },
        { body, key },
      );
      await onRefresh();
    } catch (e) {
      setError(e);
      try {
        await onRefresh();
      } catch {
        /* Keep the original operation error. */
      }
    } finally {
      running.current = false;
      setBusy(false);
    }
  }
  async function download(metadata: Usage["invoices"][number]) {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setError(undefined);
    try {
      const response = await nativeCall(
        "get_v1_organizations_org_native_billing_invoices_id",
        { org: org.id, id: metadata.id },
      );
      const invoice = response.invoice;
      const url = URL.createObjectURL(
        new Blob([JSON.stringify(invoice, null, 2)], {
          type: "application/json",
        }),
      );
      const link = document.createElement("a");
      link.href = url;
      link.download = `azums-usage-${invoice.period}-${invoice.id}.json`;
      link.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      setError(e);
    } finally {
      running.current = false;
      setBusy(false);
    }
  }
  if (!value || value.organization_id !== org.id) return null;
  return (
    <section className="panel">
      <div className="panel-heading">
        <div>
          <h2>Proposed usage statements</h2>
          <p>
            Reconcile recorded activity against the proposed plan allowances.
            Creating a statement does not charge your account.
          </p>
        </div>
      </div>
      <ErrorNotice error={error} />
      <div className="table-scroll">
        <table className="data-table">
          <thead>
            <tr>
              <th>Plan</th>
              <th>Additional operations</th>
              <th>Additional active wallets</th>
              <th>Cross-chain surcharge</th>
              <th>Estimated additional charge</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {value.quotes.map((q) => (
              <tr key={q.plan_id}>
                <td>{q.name}</td>
                <td>{q.additional_operations}</td>
                <td>{q.additional_wallets}</td>
                <td>
                  {q.cctp_total_minor === undefined
                    ? "Not reported"
                    : formatUsdMinor(q.cctp_total_minor)}
                </td>
                <td>{formatUsdMinor(q.total_minor)}</td>
                <td>
                  {org.permissions.includes("billing:write") && (
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={busy}
                      onClick={() => void save(q.plan_id)}
                    >
                      Save statement
                    </Button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="billing-panel-note">
        Active wallets are logical wallets with finalized activity recorded this
        UTC month. Checkout deposits and transfers belonging to the same
        checkout are counted under that checkout. These statements cover the
        connected native collections, checkout, payout, batch, treasury and
        completed cross-chain sources. Each completed cross-chain workflow
        counts as one operation plus its disclosed surcharge. Internal approval,
        burn and mint steps do not count as separate payments. Fixed
        subscription charges and pass-through fees are separate. Tariffs remain
        proposed.
      </p>
      {!!value.invoices.length && (
        <div className="table-scroll">
          <table className="data-table">
            <thead>
              <tr>
                <th>Period</th>
                <th>Plan</th>
                <th>Proposed usage charge</th>
                <th>Status</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {value.invoices.map((i) => (
                <tr key={i.id}>
                  <td>{i.period}</td>
                  <td>{i.document.quote.name}</td>
                  <td>{formatUsdMinor(i.document.quote.total_minor)}</td>
                  <td>Proposed</td>
                  <td>
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={busy}
                      onClick={() => void download(i)}
                    >
                      Download statement
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
