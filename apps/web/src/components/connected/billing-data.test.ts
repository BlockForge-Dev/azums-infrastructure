import { describe, expect, it } from "vitest";
import {
  billingRecords,
  billingCsv,
  catalogPlanId,
  pendingRenewals,
} from "./billing-data";
const receipt = {
  id: "receipt",
  checkout_id: "checkout",
  provider_transaction_id: "transaction",
  provider_reference: "original",
  amount_minor: "9007199254740993",
  currency: "NGN",
  fees_minor: null,
  verified_at: "2026-11-19T09:00:00Z",
  reversed: false,
};
const invoice = {
  id: "invoice",
  subscription_id: "subscription",
  provider_invoice_code: "INV_original",
  period_start: "2026-11-01T00:00:00Z",
  period_end: "2026-12-01T00:00:00Z",
  amount_minor: "9007199254740993",
  currency: "NGN" as const,
  outcome: "paid" as const,
  receipt_id: "receipt",
  observed_at: "2026-11-19T09:00:00Z",
};
describe("genuine billing document presentation", () => {
  it("does not present cancelled or rejected renewal setup as pending", () => {
    const states = [
      "dispatching",
      "unknown",
      "connected",
      "rejected",
      "cancelled_before_dispatch",
      "cancelled_unaccepted",
    ] as const;
    const rows = states.map((state) => ({
      checkout_id: "checkout",
      dispatch_at: "2026-11-19T09:00:00Z",
      state,
    }));
    expect(pendingRenewals(rows).map((d) => d.state)).toEqual([
      "dispatching",
      "unknown",
    ]);
  });
  it("keeps a standalone purchase a payment receipt, without inventing an invoice", () => {
    const rows = billingRecords([], [receipt]);
    expect(rows).toHaveLength(1);
    expect(rows[0]?.kind).toBe("Payment");
    expect(rows[0]?.amount).toBe("9007199254740993");
  });
  it("does not count an invoice and its linked receipt as two billed items", () => {
    const rows = billingRecords([invoice], [receipt]);
    expect(rows).toHaveLength(1);
    expect(rows[0]?.kind).toBe("Invoice");
    expect(rows[0]?.status).toBe("Paid");
  });
  it("preserves provider outcomes and never turns a failed invoice into overdue by inference", () => {
    expect(
      billingRecords(
        [{ ...invoice, outcome: "failed", receipt_id: null }],
        [],
      )[0]?.status,
    ).toBe("Failed");
    expect(
      billingRecords([], [{ ...receipt, reversed: true }])[0]?.status,
    ).toBe("Reversed");
  });
  it("exports original integer amounts and neutralizes spreadsheet formulas", () => {
    const csv = billingCsv(
      billingRecords(
        [],
        [
          {
            ...receipt,
            provider_reference: '=HYPERLINK("https://example.test")',
          },
        ],
      ),
    );
    expect(csv).toContain('"9007199254740993"');
    expect(csv).toContain("\"'=HYPERLINK");
    expect(csv).toContain('"NGN"');
  });
  it("binds catalog identity by an exact billing interval suffix", () => {
    expect(catalogPlanId("launch_monthly")).toBe("launch");
    expect(catalogPlanId("scale_annually")).toBe("scale");
    expect(catalogPlanId("enterprise_custom")).toBe("enterprise_custom");
  });
});
