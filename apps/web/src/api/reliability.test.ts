import { afterEach, expect, it, vi } from "vitest";
import { nativeCall, usdcRaw } from "./native-financial";

const org = "11111111-1111-4111-8111-111111111111";
const collection = "22222222-2222-4222-8222-222222222222";
afterEach(() => vi.unstubAllGlobals());

it("does not fabricate a loaded dashboard while a response is delayed", async () => {
  let release!: (r: Response) => void;
  const pending = new Promise<Response>((resolve) => {
    release = resolve;
  });
  vi.stubGlobal("fetch", vi.fn().mockReturnValue(pending));
  let completed = false;
  const request = nativeCall("get_v1_organizations_org_native_collections", {
    org,
  }).then((value) => {
    completed = true;
    return value;
  });
  await Promise.resolve();
  expect(completed).toBe(false);
  release(
    new Response(
      JSON.stringify({
        organization_id: org,
        environment: "staging",
        collections: [],
        limit: 100,
        real_money_enabled: false,
      }),
    ),
  );
  expect((await request).collections).toEqual([]);
});

it.each([401, 403, 429, 503])(
  "maps degraded HTTP %i without automatic financial replay or provider disclosure",
  async (status) => {
    const fetch = vi.fn().mockResolvedValue(
      new Response("private provider payload must not become UI copy", {
        status,
      }),
    );
    vi.stubGlobal("fetch", fetch);
    await expect(
      nativeCall(
        "post_v1_organizations_org_native_orders",
        { org },
        {
          key: "rsg01_original_intent",
          body: {
            collection_id: collection,
            merchant_reference: "rsg01",
            title: "RSG-01",
            amount_raw: "1000001",
            expires_in_seconds: 900,
          },
        },
      ),
    ).rejects.toMatchObject({
      status,
      code: "native_request_failed",
      uncertain: status >= 500,
    });
    expect(fetch).toHaveBeenCalledTimes(1);
  },
);

it("matches exact integer raw units for a deterministic thousand-value corpus", () => {
  let seed = 0x52534701;
  for (let i = 0; i < 1000; i++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    const raw = BigInt((seed % 100000000) + 1);
    const text = `${raw / 1000000n}.${(raw % 1000000n).toString().padStart(6, "0")}`;
    expect(usdcRaw(text)).toBe(raw.toString());
    expect(() => usdcRaw(`${text}1`)).toThrow();
  }
  for (const invalid of [
    "9007199254740993",
    "1e309",
    "Infinity",
    "-0.000001",
    "9".repeat(10000),
  ])
    expect(() => usdcRaw(invalid)).toThrow();
});
