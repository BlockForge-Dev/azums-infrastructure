import { afterEach, describe, expect, it, vi } from "vitest";
import { customerIntegrations, integrationsSchema } from "./integrations";
import { staffRequest } from "./staff";
const org = "e2a2d278-2723-424f-bad5-082c80fe3344";
const value = {
  environment: "staging",
  generated_at_epoch: 1234,
  real_money_enabled: false,
  providers: [
    {
      id: "turnkey",
      configured: true,
      mode: "test",
      connection: "not_checked",
      checked_at_epoch: null,
      detail: "Customer approval required",
      networks: ["base_sepolia"],
      production_approved: false,
    },
  ],
  modules: [
    {
      id: "wallets",
      title: "Wallets",
      status: "limited",
      detail: "Customer passkey required",
      href: "/app/wallets",
    },
  ],
};
afterEach(() => vi.unstubAllGlobals());
describe("shared connection boundary", () => {
  it("keeps mainnet intelligence distinct from testnet financial readiness", () => {
    const data = integrationsSchema.parse({
      ...value,
      providers: [
        {
          ...value.providers[0],
          id: "anchain",
          mode: "read_only_intelligence",
          networks: ["solana_mainnet", "ethereum_mainnet"],
        },
      ],
    });
    expect(data.providers[0]?.connection).toBe("not_checked");
    expect(data.providers[0]?.production_approved).toBe(false);
    expect(data.modules[0]?.status).toBe("limited");
  });
  it("keeps configured separate from connected and production approval", () => {
    const data = integrationsSchema.parse(value);
    expect(data.providers[0]?.connection).toBe("not_checked");
    expect(data.providers[0]?.checked_at_epoch).toBe(null);
    expect(data.real_money_enabled).toBe(false);
    expect(
      integrationsSchema.safeParse({ ...value, real_money_enabled: true })
        .success,
    ).toBe(false);
    expect(
      integrationsSchema.safeParse({
        ...value,
        providers: [{ ...value.providers[0], production_approved: true }],
      }).success,
    ).toBe(false);
  });
  it("rejects injected links and unknown availability", () => {
    expect(
      integrationsSchema.safeParse({
        ...value,
        modules: [{ ...value.modules[0], href: "https://evil.example" }],
      }).success,
    ).toBe(false);
    expect(
      integrationsSchema.safeParse({
        ...value,
        modules: [{ ...value.modules[0], status: "approved" }],
      }).success,
    ).toBe(false);
  });
  it("uses the tenant route without carrying credentials between sites", async () => {
    const fetch = vi
      .fn()
      .mockResolvedValue(new Response(JSON.stringify(value)));
    vi.stubGlobal("fetch", fetch);
    await customerIntegrations(org);
    expect(fetch).toHaveBeenCalledWith(
      `/v1/organizations/${org}/integrations`,
      expect.objectContaining({
        credentials: "same-origin",
        cache: "no-store",
        redirect: "error",
      }),
    );
    await expect(customerIntegrations("../../internal")).rejects.toThrow();
    expect(fetch).toHaveBeenCalledTimes(1);
  });
  it("fails closed on session loss instead of retaining a success response", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue(new Response("{}", { status: 401 })),
    );
    await expect(customerIntegrations(org)).rejects.toThrow("authorization");
    await expect(
      staffRequest("integrations", integrationsSchema),
    ).rejects.toMatchObject({ status: 401 });
  });
  it("validates the staff response using the same contract", async () => {
    const fetch = vi
      .fn()
      .mockResolvedValue(new Response(JSON.stringify(value)));
    vi.stubGlobal("fetch", fetch);
    await staffRequest("integrations", integrationsSchema);
    expect(fetch).toHaveBeenCalledWith(
      "/v1/internal/integrations",
      expect.objectContaining({
        credentials: "same-origin",
        cache: "no-store",
        redirect: "error",
      }),
    );
  });
});
