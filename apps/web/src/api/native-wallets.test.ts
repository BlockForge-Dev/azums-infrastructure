import { afterEach, describe, expect, it, vi } from "vitest";
import {
  fromBase64Url,
  nativeWalletApi,
  walletList,
  walletCapabilities,
  walletCsv,
  walletObservationStatus,
  walletUsdcBalance,
} from "./native-wallets";
import { currencyQuote } from "./payment-currencies";
afterEach(() => vi.unstubAllGlobals());
describe("genuine wallet and quote wire boundaries", () => {
  it("preserves exact raw balances above JavaScript's integer limit", () => {
    const value = walletList.parse({
      environment: "staging",
      limit: 200,
      wallets: [
        {
          id: "fe99d3cb-730e-47d8-8888-059b8c1a3a28",
          enrollment_id: "fe99d3cb-730e-47d8-8888-059b8c1a3a29",
          customer_reference: "local_contract_test",
          network: "base_sepolia",
          address: "0x123",
          state: "connected",
          credential_id: "public",
          observation: {
            provider: "alchemy",
            network: "base_sepolia",
            address: "0x123",
            assets: [
              {
                symbol: "USDC",
                raw: "9007199254740993",
                decimals: 6,
                decimal: "9007199254.740993",
                token_identifier: "0x456",
                spendable_raw: null,
              },
            ],
            finality: "single_provider_reported_finalized",
            atomic_snapshot: true,
            ledger_credit_created: false,
            testnet: true,
          },
          observed_at: null,
          testnet: true,
          ledger_credit_created: false,
        },
      ],
    });
    expect(value.wallets[0]?.observation?.assets[0]?.raw).toBe(
      "9007199254740993",
    );
    const wallet = value.wallets[0]!;
    const now = Date.parse("2026-11-20T00:00:00Z");
    expect(walletObservationStatus(wallet, now)).toBe("Historical observation");
    wallet.observed_at = new Date(now).toISOString();
    expect(walletObservationStatus(wallet, now)).toBe("Recently observed");
    expect(walletObservationStatus(wallet, now + 180001)).toBe(
      "Historical observation",
    );
    expect(walletObservationStatus(wallet, now - 60000)).toBe(
      "Historical observation",
    );
    wallet.state = "quarantined";
    expect(walletObservationStatus(wallet, now)).toBe("Needs review");
    expect(walletUsdcBalance(wallet)).toBe("9007199254.740993");
    wallet.observation = null;
    wallet.state = "connected";
    expect(walletObservationStatus(wallet, now)).toBe("Not observed");
    expect(walletUsdcBalance(wallet)).toBe("Not observed");
    expect(walletList.safeParse({ wallets: [], balance: 0 }).success).toBe(
      false,
    );
  });
  it("uses same-origin sessions, CSRF and the original request identity", async () => {
    const fetch = vi
      .fn()
      .mockResolvedValue(
        new Response(
          JSON.stringify({ environment: "staging", limit: 200, wallets: [] }),
        ),
      );
    vi.stubGlobal("fetch", fetch);
    await nativeWalletApi(
      "fe99d3cb-730e-47d8-8888-059b8c1a3a28",
      "wallets/fe99d3cb-730e-47d8-8888-059b8c1a3a29/reconcile",
      walletList,
      {},
      "original-key",
    );
    expect(fetch).toHaveBeenCalledWith(
      expect.stringContaining(
        "/v1/organizations/fe99d3cb-730e-47d8-8888-059b8c1a3a28/wallets/",
      ),
      expect.objectContaining({
        method: "POST",
        credentials: "same-origin",
        redirect: "error",
        headers: expect.objectContaining({
          "X-Azums-CSRF": "1",
          "Idempotency-Key": "original-key",
        }),
      }),
    );
    await expect(
      nativeWalletApi("not-an-org", "wallets", walletList),
    ).rejects.toThrow();
    await expect(
      nativeWalletApi(
        "fe99d3cb-730e-47d8-8888-059b8c1a3a28",
        "../other-tenant",
        walletList,
      ),
    ).rejects.toThrow();
    expect(fetch).toHaveBeenCalledTimes(1);
  });
  it("keeps a lost mutation uncertain and never retries it", async () => {
    const fetch = vi.fn().mockRejectedValue(new Error("lost response"));
    vi.stubGlobal("fetch", fetch);
    await expect(
      nativeWalletApi(
        "fe99d3cb-730e-47d8-8888-059b8c1a3a28",
        "wallet-enrollments",
        walletList,
        {},
      ),
    ).rejects.toMatchObject({ uncertain: true });
    expect(fetch).toHaveBeenCalledTimes(1);
  });
  it("rejects fabricated capability and payment-success payloads", () => {
    expect(
      walletCapabilities.safeParse({ configured: true, connected: true })
        .success,
    ).toBe(false);
    expect(
      currencyQuote.safeParse({
        currency: "JPY",
        checkout_enabled: true,
        paid: true,
      }).success,
    ).toBe(false);
    expect(() => fromBase64Url("bad=encoding")).toThrow();
    expect([...fromBase64Url("AQID")]).toEqual([1, 2, 3]);
  });
});

it("exports exact public wallet observations without credential material or spreadsheet formulas", () => {
  const value = walletList.parse({
    environment: "staging",
    limit: 200,
    wallets: [
      {
        id: "fe99d3cb-730e-47d8-8888-059b8c1a3a28",
        enrollment_id: "fe99d3cb-730e-47d8-8888-059b8c1a3a29",
        customer_reference: "=unsafe",
        network: "base_sepolia",
        address: "0x123",
        state: "connected",
        ledger_credit_created: false,
        credential_id: "public_credential_id",
        observed_at: "2026-11-19T00:00:00Z",
        testnet: true,
        observation: {
          provider: "alchemy",
          network: "base_sepolia",
          address: "0x123",
          assets: [
            {
              symbol: "USDC",
              raw: "9007199254740993",
              decimals: 6,
              decimal: "9007199254.740993",
              token_identifier: "0x456",
              spendable_raw: null,
            },
          ],
          finality: "single_provider_reported_finalized",
          atomic_snapshot: true,
          ledger_credit_created: false,
          testnet: true,
        },
      },
    ],
  });
  const csv = walletCsv(value.wallets);
  expect(csv).toContain('"9007199254740993"');
  expect(csv).toContain("'=unsafe");
  expect(csv).not.toContain("public_credential_id");
});
