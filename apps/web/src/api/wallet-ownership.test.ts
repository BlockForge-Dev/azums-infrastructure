import { afterEach, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import {
  beginWalletOwnership,
  proveWalletOwnership,
  readWalletOwnership,
} from "./native-wallets";
const org = "11111111-1111-4111-8111-111111111111",
  wallet = "22222222-2222-4222-8222-222222222222",
  request = "33333333-3333-4333-8333-333333333333",
  enrollment = "44444444-4444-4444-8444-444444444444";
function response() {
  const body = {
    purpose: "AZUMS_WALLET_OWNERSHIP_V1",
    request_id: request,
    organization_id: org,
    enrollment_id: enrollment,
    wallet_id: wallet,
    provider_child: enrollment,
    provider_wallet: wallet,
    customer_credential_id: "public-credential",
    nonce: "a".repeat(64),
    authorizes_transactions: false,
  };
  return {
    organization_id: org,
    wallet_id: wallet,
    enrollment_id: enrollment,
    ownership_verified: false,
    credential_id: "public-credential",
    rp_id: "staging.getazums.com",
    request: {
      id: request,
      wallet_id: wallet,
      original_body: JSON.stringify(body),
      expires_at_epoch: 200,
      unexpired: true,
      consumed: false,
    },
    requires_customer_passkey: true,
    authorizes_transactions: false,
    server_now_epoch: 100,
  };
}
afterEach(() => vi.unstubAllGlobals());
const rustWire = process.env["AZUMS_WALLET_OWNERSHIP_WIRE_FILE"];
if (rustWire)
  it("validates actual Rust-created ownership responses with the browser decoder", async () => {
    const vectors = JSON.parse(readFileSync(rustWire, "utf8")) as {
      organization_id: string;
      wallet_id: string;
      ownership_verified: boolean;
    }[];
    expect(vectors).toHaveLength(3);
    for (const value of vectors) {
      vi.stubGlobal(
        "fetch",
        vi.fn().mockResolvedValue(new Response(JSON.stringify(value))),
      );
      await expect(
        readWalletOwnership(value.organization_id, value.wallet_id),
      ).resolves.toMatchObject({
        ownership_verified: value.ownership_verified,
      });
    }
  });
it("keeps ownership purpose separate from any provider financial signing request", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(new Response(JSON.stringify(response())));
  vi.stubGlobal("fetch", fetch);
  await expect(readWalletOwnership(org, wallet)).resolves.toMatchObject({
    authorizes_transactions: false,
    ownership_verified: false,
  });
  for (const change of [
    (v: ReturnType<typeof response>) => {
      v.organization_id = wallet;
    },
    (v: ReturnType<typeof response>) => {
      const b = JSON.parse(v.request.original_body);
      b.purpose = "ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2";
      v.request.original_body = JSON.stringify(b);
    },
    (v: ReturnType<typeof response>) => {
      const b = JSON.parse(v.request.original_body);
      b.authorizes_transactions = true;
      v.request.original_body = JSON.stringify(b);
    },
    (v: ReturnType<typeof response>) => {
      const b = JSON.parse(v.request.original_body);
      b.request_id = wallet;
      v.request.original_body = JSON.stringify(b);
    },
  ]) {
    const changed = response();
    change(changed);
    fetch.mockResolvedValue(new Response(JSON.stringify(changed)));
    await expect(readWalletOwnership(org, wallet)).rejects.toMatchObject({
      code: "wallet_contract_mismatch",
    });
  }
});
it("reserves a request with the original identity and never retries a lost ownership response", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(new Response(JSON.stringify(response())));
  vi.stubGlobal("fetch", fetch);
  await beginWalletOwnership(org, wallet, "original_ownership_request");
  expect(fetch).toHaveBeenCalledWith(
    `/v1/organizations/${org}/wallets/${wallet}/ownership-request`,
    expect.objectContaining({
      method: "POST",
      credentials: "same-origin",
      headers: expect.objectContaining({
        "X-Azums-CSRF": "1",
        "Idempotency-Key": "original_ownership_request",
      }),
    }),
  );
  fetch.mockClear().mockRejectedValue(Error("lost response"));
  await expect(
    proveWalletOwnership(org, wallet, {
      request_id: request,
      assertion: {
        credentialId: "public",
        authenticatorData: "public",
        clientDataJson: "public",
        signature: "public",
      },
    }),
  ).rejects.toMatchObject({ uncertain: true });
  expect(fetch).toHaveBeenCalledTimes(1);
});

it("rejects a request and body targeting another wallet in the same organization", async () => {
  const changed = response();
  const otherWallet = "55555555-5555-4555-8555-555555555555";
  changed.request.wallet_id = otherWallet;
  const body = JSON.parse(changed.request.original_body);
  body.wallet_id = otherWallet;
  changed.request.original_body = JSON.stringify(body);
  const fetch = vi
    .fn()
    .mockResolvedValue(new Response(JSON.stringify(changed)));
  vi.stubGlobal("fetch", fetch);

  await expect(readWalletOwnership(org, wallet)).rejects.toMatchObject({
    code: "wallet_contract_mismatch",
    uncertain: false,
  });
  expect(fetch).toHaveBeenCalledTimes(1);
});
