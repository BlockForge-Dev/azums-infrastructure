import { expect, it, vi, afterEach } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { loadPricing, usdCents, pricingSchema } from "./pricing";
const proposal = JSON.parse(
  readFileSync(
    resolve(
      __dirname,
      "../../../../crates/identity/config/pricing-proposed-v1.json",
    ),
    "utf8",
  ),
);
afterEach(() => vi.unstubAllGlobals());
it("renders exact cents above the floating-point safe range and distinct token units remain outside the fiat catalog", () => {
  expect(usdCents("9007199254740993")).toBe("$90,071,992,547,409.93");
  expect(usdCents("1")).toBe("$0.01");
  expect(
    pricingSchema.safeParse({ ...proposal, production_purchases_enabled: true })
      .success,
  ).toBe(false);
  expect(
    pricingSchema.safeParse({ ...proposal, currency: "NGN" }).success,
  ).toBe(false);
});
it("loads only server pricing without cookies and never substitutes prices after an API failure", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(new Response(JSON.stringify(proposal), { status: 200 }));
  vi.stubGlobal("fetch", fetch);
  const result = await loadPricing();
  expect(result.version).toBe(proposal.version);
  expect(fetch).toHaveBeenCalledWith(
    "/v1/pricing",
    expect.objectContaining({
      credentials: "omit",
      redirect: "error",
      cache: "no-store",
    }),
  );
  fetch.mockResolvedValue(new Response("unavailable", { status: 503 }));
  await expect(loadPricing()).rejects.toThrow("temporarily unavailable");
});
