import { afterEach, describe, expect, it, vi } from "vitest";
import { formatUnits } from "./amounts";
import { readFileSync } from "node:fs";
import {
  loadServices,
  loadWorkflows,
  workflowOperation,
  reliabilitySnapshot,
} from "./workflows";
const org = {
  id: "11111111-1111-4111-8111-111111111111",
  environment: "staging",
};
const operation = {
  id: org.id,
  kind: "subscription_payment",
  service: "billing",
  phase: "verified",
  source_status: "paid",
  recorded_at: "2026-11-20T00:00:00Z",
  time_basis: "original_record",
  amount: {
    raw: "9007199254740993",
    unit: "NGN",
    decimals: 2,
    kind: "provider_minor",
  },
  receipt_id: org.id,
  parent_payment_id: null,
  attention_required: false,
  source_href: "/app/billing",
  stablecoin_settlement_asserted: false,
  customer_ledger_credit_asserted: false,
  read_only: true,
};
const page = {
  organization_id: org.id,
  environment: "staging",
  operations: [operation],
  next_cursor: null,
  visibility: "current_actor_and_scopes",
  source_time_boundary_epoch: 1,
  states_are_current_not_a_historical_snapshot: true,
  financial_mutations_performed: false,
  read_only: true,
};
afterEach(() => vi.unstubAllGlobals());
const nativeWire = process.env["AZUMS_NATIVE_WORKFLOW_WIRE_FILE"];
const crossChainWire = process.env["AZUMS_NATIVE_CCTP_WIRE_FILE"];
if (crossChainWire)
  it("keeps the Rust cross-chain parent on its own product and preserves the six-decimal principal", () => {
    const { workflow } = JSON.parse(readFileSync(crossChainWire, "utf8"));
    const decoded = workflowOperation.parse(workflow);
    expect(decoded.kind).toBe("native_cross_chain");
    expect(decoded.source_href).toBe("/app/cross-chain");
    expect(decoded.amount?.raw).toBe("1000000");
    expect(decoded.amount?.decimals).toBe(6);
    expect(
      workflowOperation.safeParse({
        ...workflow,
        service: "payouts",
        source_href: "/app/payouts",
      }).success,
    ).toBe(false);
  });
if (nativeWire)
  it("decodes original Rust-native financial activity responses", () => {
    const values = JSON.parse(readFileSync(nativeWire, "utf8")) as unknown[];
    expect(values).toHaveLength(2);
    for (const value of values)
      expect(workflowOperation.parse(value).amount?.decimals).toBe(6);
  });
it("keeps native six-decimal amounts distinct from fiat minor units and refuses overflow", () => {
  const native = {
    ...operation,
    kind: "native_deposit",
    service: "collections",
    phase: "recorded",
    source_status: "finalized_observation",
    source_href: "/app/collections",
    receipt_id: null,
    amount: {
      raw: "9007199254740993",
      unit: "USDC",
      decimals: 6,
      kind: "token_raw",
    },
  };
  expect(formatUnits(workflowOperation.parse(native).amount!.raw, 6)).toBe(
    "9007199254.740993",
  );
  for (const amount of [
    { ...native.amount, decimals: 2 },
    { ...native.amount, kind: "provider_minor" },
    { ...native.amount, raw: (2n ** 256n).toString() },
    { ...native.amount, raw: "1e6" },
  ])
    expect(workflowOperation.safeParse({ ...native, amount }).success).toBe(
      false,
    );
  expect(
    workflowOperation.safeParse({ ...native, service: "billing" }).success,
  ).toBe(false);
});
describe("genuine workflow read contract", () => {
  it("preserves exact provider minor units above the JavaScript integer limit", () => {
    const amount = workflowOperation.parse(operation).amount!;
    expect(formatUnits(amount.raw, amount.decimals)).toBe("90071992547409.93");
    for (const raw of ["1e6", "-1", "01", "1.2", "18446744073709551616"]) {
      expect(
        workflowOperation.safeParse({
          ...operation,
          amount: { ...operation.amount, raw },
        }).success,
      ).toBe(false);
    }
    expect(
      workflowOperation.safeParse({
        ...operation,
        amount: { ...operation.amount, raw: 100 },
      }).success,
    ).toBe(false);
    expect(
      workflowOperation.safeParse({
        ...operation,
        customer_ledger_credit_asserted: true,
      }).success,
    ).toBe(false);
  });
  it("rejects cross-tenant and cross-environment responses", async () => {
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            ...page,
            organization_id: "22222222-2222-4222-8222-222222222222",
          }),
        ),
      )
      .mockResolvedValueOnce(
        new Response(JSON.stringify({ ...page, environment: "production" })),
      );
    vi.stubGlobal("fetch", fetch);
    await expect(loadWorkflows(org)).rejects.toThrow("could not be verified");
    await expect(loadWorkflows(org)).rejects.toThrow("could not be verified");
  });
  it("fetches only scoped read routes and refuses malformed cursor input before fetch", async () => {
    const fetch = vi.fn().mockResolvedValue(new Response(JSON.stringify(page)));
    vi.stubGlobal("fetch", fetch);
    await loadWorkflows(org, "valid_cursor");
    expect(fetch).toHaveBeenCalledWith(
      `/v1/organizations/${org.id}/workflows/page/valid_cursor`,
      expect.objectContaining({
        credentials: "same-origin",
        redirect: "error",
        cache: "no-store",
      }),
    );
    expect(() => loadWorkflows(org, "../../foreign")).toThrow();
    expect(fetch).toHaveBeenCalledTimes(1);
  });
  it("never propagates private provider error bodies to the caller", async () => {
    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValue(
          new Response("private provider diagnostic", { status: 503 }),
        ),
    );
    await expect(loadServices(org)).rejects.not.toThrow(
      "private provider diagnostic",
    );
  });
  it("leaves unmeasured metrics null and rejects a fabricated SLA", () => {
    const sample = {
      organization_id: org.id,
      environment: "staging",
      observed_at_epoch: 1,
      visibility: "current_actor_and_scopes",
      counts: {
        visible_operations: 1,
        unresolved_operations: 1,
        verified_subscription_payments: 0,
      },
      wallet_records_visible: true,
      billing_records_visible: false,
      metrics: [
        {
          id: "api_availability",
          value: null,
          unit: "percent",
          status: "not_measured",
        },
      ],
      production_sla_proven: false,
      read_only: true,
    };
    expect(reliabilitySnapshot.parse(sample).metrics[0]?.value).toBeNull();
    expect(
      reliabilitySnapshot.safeParse({ ...sample, production_sla_proven: true })
        .success,
    ).toBe(false);
    expect(
      reliabilitySnapshot.safeParse({
        ...sample,
        metrics: [{ ...sample.metrics[0], value: 99.99 }],
      }).success,
    ).toBe(false);
  });
});
