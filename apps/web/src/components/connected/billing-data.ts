import { z } from "zod";
import { receiptsSchema } from "@/api/commercial";
import { subscriptionStatusSchema } from "@/api/subscriptions";

export function pendingRenewals(
  dispatches: z.infer<typeof subscriptionStatusSchema>["dispatches"],
) {
  return dispatches.filter(
    (d) => d.state === "dispatching" || d.state === "unknown",
  );
}

export type BillingRecord = {
  id: string;
  kind: "Invoice" | "Payment";
  reference: string;
  amount: string;
  currency: string;
  status: "Paid" | "Open" | "Failed" | "Reversed";
  recorded: string;
  period: string | null;
  checkoutId: string | null;
};
export function billingRecords(
  invoices: z.infer<typeof subscriptionStatusSchema>["invoices"],
  receipts: z.infer<typeof receiptsSchema>["receipts"],
): BillingRecord[] {
  const paired = new Set(
    invoices.flatMap((i) => (i.receipt_id ? [i.receipt_id] : [])),
  );
  const rows: BillingRecord[] = invoices.map((i) => ({
    id: i.id,
    kind: "Invoice",
    reference: i.provider_invoice_code,
    amount: i.amount_minor,
    currency: i.currency,
    status:
      i.outcome === "paid"
        ? "Paid"
        : i.outcome === "failed"
          ? "Failed"
          : i.outcome === "reversed"
            ? "Reversed"
            : "Open",
    recorded: i.observed_at,
    period: `${i.period_start} / ${i.period_end}`,
    checkoutId: null,
  }));
  for (const r of receipts)
    if (!paired.has(r.id))
      rows.push({
        id: r.id,
        kind: "Payment",
        reference: r.provider_reference,
        amount: r.amount_minor,
        currency: r.currency,
        status: r.reversed ? "Reversed" : "Paid",
        recorded: r.verified_at,
        period: null,
        checkoutId: r.checkout_id,
      });
  return rows.sort((a, b) => b.recorded.localeCompare(a.recorded));
}
export function catalogPlanId(id: string) {
  return id.replace(/_(monthly|annually)$/, "");
}
export function csvCell(value: string) {
  const safe = /^[=+\-@\t\r]/.test(value) ? `'${value}` : value;
  return `"${safe.replaceAll('"', '""')}"`;
}
export function billingCsv(rows: BillingRecord[]) {
  return [
    [
      "Type",
      "Reference",
      "Amount minor",
      "Currency",
      "Status",
      "Recorded",
      "Period",
    ],
    ...rows.map((r) => [
      r.kind,
      r.reference,
      r.amount,
      r.currency,
      r.status,
      r.recorded,
      r.period ?? "",
    ]),
  ]
    .map((row) => row.map(csvCell).join(","))
    .join("\r\n");
}
export function downloadBilling(rows: BillingRecord[]) {
  const url = URL.createObjectURL(
    new Blob([billingCsv(rows)], { type: "text/csv;charset=utf-8" }),
  );
  const a = document.createElement("a");
  a.href = url;
  a.download = "azums-billing.csv";
  document.body.append(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);
}
