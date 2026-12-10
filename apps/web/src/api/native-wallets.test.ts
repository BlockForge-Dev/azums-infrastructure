import { afterEach, describe, expect, it, vi } from "vitest";
import {
  checkedBrowserRegistration,
  enrollmentSchema,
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

it("binds a scaled proof to the original customer wallet intent", () => {
  const org = "fe99d3cb-730e-47d8-8888-059b8c1a3a28";
  const id = "fe99d3cb-730e-47d8-8888-059b8c1a3a29";
  const publicKey = `04${"12".repeat(64)}`;
  const referenceScope = {
    organizationId: org,
    userId: "fe99d3cb-730e-47d8-8888-059b8c1a3a30",
    origin: "https://staging.getazums.com",
    enrollmentId: id,
    customerReference: "original_wallet",
  };
  const scope = {
    ...referenceScope,
    provisioningMethod: "scaled_browser" as const,
  };
  const challenge = {
    purpose: "AZUMS_WALLET_PROVISIONING_V1",
    organization_id: org,
    job_id: id,
    customer_reference: scope.customerReference,
    ownership_kind: "customer_owned",
    public_key: publicKey,
    challenge: "ab".repeat(32),
  };
  const wire = {
    id,
    customer_reference: scope.customerReference,
    state: "awaiting_credential",
    credential_id: null,
    provider_suborganization: null,
    provider_wallet: null,
    dispatch_attempts: 0,
    last_code: "wallet_setup_pending",
    expires_at: "2026-11-27T08:00:00Z",
    unexpired: true,
    authorization_method: "browser_key",
    browser_public_key: publicKey,
    provisioning_method: "scaled_browser",
    registration_body: JSON.stringify(challenge),
    creation_options: null,
    testnet: true,
    mainnet_enabled: false,
  };
  const value = enrollmentSchema.parse(wire);
  expect(checkedBrowserRegistration(value, scope, publicKey)).toBe(
    wire.registration_body,
  );
  for (const field of [
    { organization_id: scope.userId },
    { job_id: scope.userId },
    { customer_reference: "different_wallet" },
    { public_key: `04${"34".repeat(64)}` },
    { ownership_kind: "business_owned" },
    { purpose: "AZUMS_BROWSER_KEY_REGISTRATION_V1" },
    { challenge: "AB".repeat(32) },
    { extra_field: true },
  ]) {
    const updated = enrollmentSchema.parse({
      ...wire,
      registration_body: JSON.stringify({ ...challenge, ...field }),
    });
    expect(() =>
      checkedBrowserRegistration(updated, scope, publicKey),
    ).toThrow();
  }
  expect(() =>
    checkedBrowserRegistration(value, referenceScope, publicKey),
  ).toThrow();
  expect(() =>
    checkedBrowserRegistration(
      { ...value, customer_reference: "different_wallet" },
      scope,
      publicKey,
    ),
  ).toThrow();
  expect(() =>
    checkedBrowserRegistration(
      { ...value, unexpired: false },
      scope,
      publicKey,
    ),
  ).toThrow();
  expect(
    enrollmentSchema.safeParse({ ...wire, registration_body: null }).success,
  ).toBe(false);
  expect(
    enrollmentSchema.safeParse({
      ...wire,
      state: "awaiting_manual_approval",
      registration_body: null,
    }).success,
  ).toBe(true);
});

describe("genuine wallet and quote wire boundaries", () => {
  it("sends pagination only on bounded tenant account list reads", async () => {
    const org = "fe99d3cb-730e-47d8-8888-059b8c1a3a28";
    const cursor = "fe99d3cb-730e-47d8-8888-059b8c1a3a29";
    const request = vi.fn().mockResolvedValue(
      new Response(
        JSON.stringify({
          environment: "staging",
          limit: 1,
          wallets: [],
          next_cursor: null,
        }),
      ),
    );
    vi.stubGlobal("fetch", request);
    const read = (
      path: string,
      page: { cursor?: string; limit?: number },
      body?: unknown,
    ) =>
      nativeWalletApi(org, path, walletList, body, undefined, undefined, page);
    const response = await read("wallets", { cursor, limit: 1 });
    expect(response.next_cursor).toBeNull();
    expect(request).toHaveBeenCalledWith(
      `/v1/organizations/${org}/wallets?cursor=${cursor}&limit=1`,
      expect.objectContaining({ method: "GET", credentials: "same-origin" }),
    );
    await expect(read("wallets", { cursor: "invalid" })).rejects.toThrow();
    await expect(read("wallets", { limit: 201 })).rejects.toThrow();
    await expect(read("wallets", { limit: 1 }, {})).rejects.toThrow();
    await expect(read("wallets/capabilities", { limit: 1 })).rejects.toThrow();
    expect(request).toHaveBeenCalledTimes(1);
  });

  it("accepts legacy pages and rejects cursors detached from the final account", () => {
    const id = "fe99d3cb-730e-47d8-8888-059b8c1a3a28";
    const other = "fe99d3cb-730e-47d8-8888-059b8c1a3a29";
    const account = {
      id,
      enrollment_id: id,
      customer_reference: "test_account",
      network: "base_sepolia",
      address: "0x123",
      state: "connected",
      credential_id: "public",
      ownership_verified: true,
      observation: null,
      observed_at: null,
      testnet: true,
      ledger_credit_created: false,
    };
    const page = { environment: "staging", limit: 1, wallets: [account] };
    expect(walletList.safeParse(page).success).toBe(true);
    expect(walletList.safeParse({ ...page, next_cursor: id }).success).toBe(
      true,
    );
    expect(walletList.safeParse({ ...page, next_cursor: other }).success).toBe(
      false,
    );
    expect(
      walletList.safeParse({ ...page, wallets: [], next_cursor: id }).success,
    ).toBe(false);
    expect(
      walletList.safeParse({ ...page, limit: 2, wallets: [account, account] })
        .success,
    ).toBe(false);
  });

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
          ownership_verified: false,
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
        ownership_verified: false,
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
