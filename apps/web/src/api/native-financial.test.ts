import { afterEach, expect, it, vi } from "vitest";
import { nativeCall, usdcRaw, type NativeResponse } from "./native-financial";
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
const org = "11111111-1111-4111-8111-111111111111";
const collection = "22222222-2222-4222-8222-222222222222";
afterEach(() => {
  vi.unstubAllGlobals();
});
const wire = process.env["AZUMS_NATIVE_FINANCIAL_WIRE_FILE"];
if (wire)
  it("decodes actual Rust receipts and rejects nested foreign tenant or source substitution", async () => {
    const documents = JSON.parse(readFileSync(wire, "utf8")) as Record<
      string,
      NativeResponse<"get_v1_organizations_org_native_outcomes_receipts_id">
    >;
    const response =
      documents["get_v1_organizations_org_native_outcomes_receipts_id"]!;
    const id = response.receipt.document.receipt_id;
    const fetch = vi
      .fn()
      .mockResolvedValue(new Response(JSON.stringify(response)));
    vi.stubGlobal("fetch", fetch);
    await nativeCall("get_v1_organizations_org_native_outcomes_receipts_id", {
      org: response.organization_id,
      id,
    });
    const other = structuredClone(response);
    other.receipt.document.organization_id =
      "00000000-0000-4000-8000-000000000000";
    fetch.mockResolvedValue(new Response(JSON.stringify(other)));
    await expect(
      nativeCall("get_v1_organizations_org_native_outcomes_receipts_id", {
        org: response.organization_id,
        id,
      }),
    ).rejects.toMatchObject({ code: "native_contract_mismatch" });
    fetch.mockResolvedValue(new Response(JSON.stringify(response)));
    await expect(
      nativeCall("get_v1_organizations_org_native_outcomes_receipts_id", {
        org: response.organization_id,
        id: "00000000-0000-4000-8000-000000000000",
      }),
    ).rejects.toMatchObject({ code: "native_contract_mismatch" });
  });
if (wire)
  it("decodes actual Rust native usage statements and exports complete hash-matching evidence", async () => {
    const documents = JSON.parse(readFileSync(wire, "utf8")) as Record<
      string,
      unknown
    >;
    const usage = documents["get_v1_organizations_org_native_billing"] as {
      organization_id: string;
    };
    const fetch = vi
      .fn()
      .mockResolvedValue(new Response(JSON.stringify(usage)));
    vi.stubGlobal("fetch", fetch);
    await nativeCall("get_v1_organizations_org_native_billing", {
      org: usage.organization_id,
    });
    const exported = documents[
      "get_v1_organizations_org_native_billing_invoices_id"
    ] as {
      organization_id: string;
      invoice: { id: string; document: unknown; document_sha256: string };
    };
    fetch.mockResolvedValue(new Response(JSON.stringify(exported)));
    const full = await nativeCall(
      "get_v1_organizations_org_native_billing_invoices_id",
      { org: exported.organization_id, id: exported.invoice.id },
    );
    expect(full.invoice.document_complete).toBe(true);
    expect(
      createHash("sha256")
        .update(JSON.stringify(full.invoice.document))
        .digest("hex"),
    ).toBe(full.invoice.document_sha256);
    for (const mutation of [
      (v: Record<string, unknown>) => {
        v["variable_collection_authorized"] = true;
      },
      (v: Record<string, unknown>) => {
        v["organization_id"] = collection;
      },
    ]) {
      const bad = JSON.parse(JSON.stringify(usage)) as Record<string, unknown>;
      mutation(bad);
      fetch.mockResolvedValue(new Response(JSON.stringify(bad)));
      await expect(
        nativeCall("get_v1_organizations_org_native_billing", {
          org: usage.organization_id,
        }),
      ).rejects.toMatchObject({ code: "native_contract_mismatch" });
    }
  });
it("accepts the actual HTTP envelope, including the server-generated request ID", async () => {
  const payload = {
    organization_id: org,
    environment: "staging",
    collections: [],
    limit: 100,
    real_money_enabled: false,
    request_id: "33333333-3333-4333-8333-333333333333",
  };
  vi.stubGlobal(
    "fetch",
    vi.fn().mockResolvedValue(new Response(JSON.stringify(payload))),
  );
  await expect(
    nativeCall("get_v1_organizations_org_native_collections", { org }),
  ).resolves.toEqual(payload);
});
it("keeps six decimal input exact and rejects rounding, exponents and out of bounds", () => {
  expect(usdcRaw("1.000001")).toBe("1000001");
  expect(usdcRaw("0.000001")).toBe("1");
  for (const value of [
    "1.0000001",
    "1e6",
    "-1",
    "0",
    "01",
    "100.000001",
    "NaN",
  ])
    expect(() => usdcRaw(value)).toThrow();
});
it("uses CSRF and an original identity, and never retries a lost economic response", async () => {
  const fetch = vi.fn().mockRejectedValue(Error("lost"));
  vi.stubGlobal("fetch", fetch);
  await expect(
    nativeCall(
      "post_v1_organizations_org_native_orders",
      { org },
      {
        key: "original_request_1",
        body: {
          collection_id: collection,
          merchant_reference: "one",
          title: "One",
          amount_raw: "1000001",
          expires_in_seconds: 900,
        },
      },
    ),
  ).rejects.toMatchObject({ uncertain: true });
  expect(fetch).toHaveBeenCalledTimes(1);
  expect(fetch).toHaveBeenCalledWith(
    `/v1/organizations/${org}/native/orders`,
    expect.objectContaining({
      credentials: "same-origin",
      redirect: "error",
      cache: "no-store",
      headers: expect.objectContaining({
        "X-Azums-CSRF": "1",
        "Idempotency-Key": "original_request_1",
      }),
    }),
  );
});
it("rejects a tenant response mismatch and invalid paths without exposing provider errors", async () => {
  const fetch = vi.fn().mockResolvedValue(
    new Response(
      JSON.stringify({
        organization_id: collection,
        environment: "staging",
        collections: [],
        limit: 100,
        real_money_enabled: false,
      }),
    ),
  );
  vi.stubGlobal("fetch", fetch);
  await expect(
    nativeCall("get_v1_organizations_org_native_collections", { org }),
  ).rejects.toMatchObject({ code: "native_contract_mismatch" });
  await expect(
    nativeCall("get_v1_organizations_org_native_collections", {
      org: "../other",
    }),
  ).rejects.toThrow();
  expect(fetch).toHaveBeenCalledTimes(1);
});
it("public checkout sends no customer credentials and rejects a fake success shape", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(
      new Response(JSON.stringify({ paid: true, receiving_address: "sample" })),
    );
  vi.stubGlobal("fetch", fetch);
  await expect(
    nativeCall("get_v1_native_checkout_token", { token: "a".repeat(64) }),
  ).rejects.toMatchObject({ code: "native_contract_mismatch" });
  expect(fetch).toHaveBeenCalledWith(
    `/v1/native-checkout/${"a".repeat(64)}`,
    expect.objectContaining({ method: "GET", credentials: "omit" }),
  );
});
