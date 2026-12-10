import { expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import {
  checkedBrowserRegistration,
  compressedBrowserPublicKey,
  enrollmentSchema,
  walletList,
  readWalletOwnership,
} from "./native-wallets";

const rustWire = process.env["AZUMS_BROWSER_WALLET_WIRE_FILE"];
it.skipIf(!rustWire)(
  "decodes the actual Rust browser-wallet creation, balances and ownership evidence",
  async () => {
    const vector = JSON.parse(readFileSync(rustWire!, "utf8"));
    const creation = enrollmentSchema.parse(vector.creation);
    const original = JSON.parse(creation.registration_body!);
    expect(
      checkedBrowserRegistration(
        creation,
        {
          organizationId: original.org_id,
          userId: original.user_id,
          enrollmentId: original.enrollment_id,
          origin: original.origin,
        },
        creation.browser_public_key!,
      ),
    ).toBe(creation.registration_body);
    expect(walletList.parse(vector.balances).wallets.length).toBeGreaterThan(0);
    try {
      for (const ownership of vector.ownership) {
        vi.stubGlobal(
          "fetch",
          vi.fn().mockResolvedValue(new Response(JSON.stringify(ownership))),
        );
        expect(
          (
            await readWalletOwnership(
              ownership.organization_id,
              ownership.wallet_id,
            )
          ).ownership_verified,
        ).toBe(true);
      }
    } finally {
      vi.unstubAllGlobals();
    }
  },
);

const publicKey =
  "046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";
const scope = {
  organizationId: "11111111-1111-4111-8111-111111111111",
  userId: "22222222-2222-4222-8222-222222222222",
  enrollmentId: "33333333-3333-4333-8333-333333333333",
  origin: "https://staging.getazums.com",
};
const original = {
  purpose: "AZUMS_BROWSER_KEY_REGISTRATION_V1",
  org_id: scope.organizationId,
  user_id: scope.userId,
  enrollment_id: scope.enrollmentId,
  origin: scope.origin,
  public_key: publicKey,
  challenge: "a".repeat(43),
};
function enrollment() {
  return enrollmentSchema.parse({
    id: scope.enrollmentId,
    customer_reference: "customer_wallet",
    state: "awaiting_credential",
    credential_id: null,
    provider_suborganization: null,
    provider_wallet: null,
    dispatch_attempts: 0,
    last_code: "customer_browser_key_registration_required",
    expires_at: "2026-11-24T00:00:00Z",
    unexpired: true,
    authorization_method: "browser_key",
    browser_public_key: publicKey,
    registration_body: JSON.stringify(original),
    creation_options: null,
    testnet: true,
    mainnet_enabled: false,
  });
}
it("accepts only the exact original public registration for this user, tenant, enrollment and origin", () => {
  expect(checkedBrowserRegistration(enrollment(), scope, publicKey)).toBe(
    JSON.stringify(original),
  );
  for (const field of [
    "org_id",
    "user_id",
    "enrollment_id",
    "origin",
    "purpose",
    "public_key",
  ] as const) {
    const value = enrollment();
    value.registration_body = JSON.stringify({
      ...original,
      [field]: "substituted",
    });
    expect(() => checkedBrowserRegistration(value, scope, publicKey)).toThrow();
  }
  expect(() =>
    checkedBrowserRegistration(
      enrollment(),
      { ...scope, userId: scope.organizationId },
      publicKey,
    ),
  ).toThrow();
  expect(() =>
    checkedBrowserRegistration(
      enrollment(),
      scope,
      publicKey.replace("046", "047"),
    ),
  ).toThrow();
});
it("never interprets a browser registration as a passkey or accepts a substituted provider credential", () => {
  const value = enrollment();
  expect(compressedBrowserPublicKey(publicKey)).toBe(
    "036b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296",
  );
  expect(
    enrollmentSchema.safeParse({ ...value, credential_id: "different-root" })
      .success,
  ).toBe(false);
  expect(
    enrollmentSchema.safeParse({ ...value, authorization_method: "passkey" })
      .success,
  ).toBe(false);
  expect(
    enrollmentSchema.safeParse({ ...value, registration_body: null }).success,
  ).toBe(false);
  expect(
    enrollmentSchema.safeParse({
      ...value,
      browser_public_key: publicKey.toUpperCase(),
    }).success,
  ).toBe(false);
});
