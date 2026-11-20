import { afterEach, expect, it, vi } from "vitest";
import { nativeCall, usdcRaw } from "./native-financial";
const org = "11111111-1111-4111-8111-111111111111";
const collection = "22222222-2222-4222-8222-222222222222";
afterEach(() => {
  vi.unstubAllGlobals();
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
