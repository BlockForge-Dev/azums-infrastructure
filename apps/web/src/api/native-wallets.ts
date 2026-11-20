import { z } from "zod";
import { ApiError } from "./client";
import type { ProviderOperations } from "./provider-generated";
import { formatUnits } from "./amounts";

const uuid = z.string().uuid();
const raw = z
  .string()
  .regex(/^(0|[1-9][0-9]*)$/)
  .refine((v) => BigInt(v) <= (1n << 256n) - 1n);
export const walletCapabilities: z.ZodType<
  ProviderOperations["get_v1_organizations_org_wallets_capabilities"]["response"]
> = z.object({
  environment: z.enum(["staging", "production"]),
  mode: z.literal("customer_passkey_testnet"),
  wallet_provider_configured: z.boolean(),
  balance_provider_configured: z.boolean(),
  provisioning_window_configured: z.boolean(),
  provisioning_available: z.boolean(),
  manual_enrollment_available: z.boolean(),
  networks: z.array(z.enum(["solana_devnet", "base_sepolia"])),
  assets: z.array(z.literal("USDC")),
  customer_private_keys_required_by_server: z.literal(false),
  mainnet_enabled: z.literal(false),
  balance_is_ledger_credit: z.literal(false),
});
const asset = z.object({
  symbol: z.enum(["SOL", "ETH", "USDC"]),
  raw,
  decimals: z.union([z.literal(6), z.literal(9), z.literal(18)]),
  decimal: z.string(),
  token_identifier: z.string().nullable(),
  spendable_raw: z.null(),
});
const observation = z
  .object({
    provider: z.literal("alchemy"),
    network: z.enum(["solana_devnet", "base_sepolia"]),
    address: z.string(),
    assets: z.array(asset),
    finality: z.literal("single_provider_reported_finalized"),
    atomic_snapshot: z.boolean(),
    ledger_credit_created: z.literal(false),
    testnet: z.literal(true),
  })
  .passthrough();
export const walletList: z.ZodType<
  ProviderOperations["get_v1_organizations_org_wallets"]["response"]
> = z.object({
  environment: z.enum(["staging", "production"]),
  limit: z.number().int(),
  wallets: z.array(
    z.object({
      id: uuid,
      enrollment_id: uuid,
      customer_reference: z.string(),
      network: z.enum(["solana_devnet", "base_sepolia"]),
      address: z.string(),
      state: z.enum(["connected", "quarantined"]),
      credential_id: z.string(),
      observation: observation.nullable(),
      observed_at: z.string().nullable(),
      testnet: z.literal(true),
      ledger_credit_created: z.literal(false),
    }),
  ),
});
const options = z.object({
  challenge: z.string(),
  rp: z.object({ id: z.string(), name: z.string() }),
  user: z.object({ id: z.string(), name: z.string(), displayName: z.string() }),
  pubKeyCredParams: z.array(
    z.object({ type: z.literal("public-key"), alg: z.literal(-7) }),
  ),
  authenticatorSelection: z.object({
    residentKey: z.literal("required"),
    userVerification: z.literal("required"),
  }),
  attestation: z.literal("none"),
  timeout: z.number().int().positive(),
});
export const enrollmentSchema: z.ZodType<
  ProviderOperations["get_v1_organizations_org_wallet-enrollments_enrollment"]["response"]
> = z.object({
  id: uuid,
  customer_reference: z.string(),
  state: z.enum([
    "awaiting_credential",
    "awaiting_manual_approval",
    "dispatching",
    "unknown_outcome",
    "connected",
    "quarantined",
    "expired",
    "cancelled_authorization",
  ]),
  credential_id: z.string().nullable(),
  provider_suborganization: uuid.nullable(),
  provider_wallet: uuid.nullable(),
  dispatch_attempts: z.number().int().min(0).max(1),
  last_code: z.string(),
  expires_at: z.string(),
  unexpired: z.boolean(),
  creation_options: options.nullable(),
  testnet: z.literal(true),
  mainnet_enabled: z.literal(false),
});
export type WalletEnrollment = z.infer<typeof enrollmentSchema>;
export const pendingWalletEnrollments: z.ZodType<
  ProviderOperations["get_v1_organizations_org_wallet-enrollments"]["response"]
> = z.object({
  environment: z.enum(["staging", "production"]),
  limit: z.literal(20),
  enrollments: z.array(
    z.object({
      id: uuid,
      customer_reference: z.string(),
      state: z.enum([
        "awaiting_credential",
        "awaiting_manual_approval",
        "dispatching",
        "unknown_outcome",
        "connected",
        "quarantined",
        "expired",
        "cancelled_authorization",
      ]),
      expires_at: z.string(),
      unexpired: z.boolean(),
    }),
  ),
});
const credentialBytes = z.string().regex(/^[A-Za-z0-9_-]+$/);
export const walletCredentialSchema: z.ZodType<
  ProviderOperations["post_v1_organizations_org_wallet-enrollments_enrollment_credential"]["request"]
> = z
  .object({
    credentialId: credentialBytes.min(20).max(2048),
    clientDataJson: credentialBytes.min(20).max(16384),
    attestationObject: credentialBytes.min(40).max(32768),
    transports: z
      .array(
        z.enum([
          "AUTHENTICATOR_TRANSPORT_BLE",
          "AUTHENTICATOR_TRANSPORT_INTERNAL",
          "AUTHENTICATOR_TRANSPORT_NFC",
          "AUTHENTICATOR_TRANSPORT_USB",
          "AUTHENTICATOR_TRANSPORT_HYBRID",
          "AUTHENTICATOR_TRANSPORT_SMART_CARD",
        ]),
      )
      .max(6),
  })
  .strict();

export async function nativeWalletApi<T>(
  org: string,
  path: string,
  schema: z.ZodType<T>,
  body?: unknown,
  key?: string,
  signal?: AbortSignal,
): Promise<T> {
  uuid.parse(org);
  if (
    !/^(wallets(\/capabilities|\/[a-f0-9-]{36}(\/(balances|reconcile))?)?|wallet-enrollments(\/[a-f0-9-]{36}(\/(credential|reconcile))?)?)$/.test(
      path,
    )
  )
    throw Error("Invalid wallet operation");
  const mutation = body !== undefined;
  let response: Response;
  try {
    response = await fetch(`/v1/organizations/${org}/${path}`, {
      method: mutation ? "POST" : "GET",
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      ...(signal ? { signal } : {}),
      headers: {
        Accept: "application/json",
        ...(mutation
          ? { "Content-Type": "application/json", "X-Azums-CSRF": "1" }
          : {}),
        ...(key ? { "Idempotency-Key": key } : {}),
      },
      ...(mutation ? { body: JSON.stringify(body) } : {}),
    });
  } catch {
    throw new ApiError(0, "wallet_transport_unavailable", undefined, mutation);
  }
  const request = response.headers.get("x-request-id") ?? undefined;
  if (!response.ok)
    throw new ApiError(
      response.status,
      "wallet_request_failed",
      request,
      mutation && response.status >= 500,
    );
  try {
    return schema.parse(await response.json());
  } catch {
    throw new ApiError(
      response.status,
      "wallet_contract_mismatch",
      request,
      mutation,
    );
  }
}
export function fromBase64Url(text: string): Uint8Array<ArrayBuffer> {
  if (!/^[A-Za-z0-9_-]+$/.test(text))
    throw Error("Invalid credential encoding");
  const value = atob(
    text.replace(/-/g, "+").replace(/_/g, "/") +
      "=".repeat((4 - (text.length % 4)) % 4),
  );
  return Uint8Array.from(value, (c) => c.charCodeAt(0));
}
function encoded(buffer: ArrayBuffer): string {
  return btoa(String.fromCharCode(...new Uint8Array(buffer)))
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
}
export async function createWalletPasskey(
  value: NonNullable<WalletEnrollment["creation_options"]>,
) {
  if (!window.isSecureContext || !navigator.credentials?.create)
    throw Error("A secure browser with passkey support is required.");
  if (value.rp.id !== window.location.hostname)
    throw Error("The wallet credential belongs to another deployment.");
  const credential = await navigator.credentials.create({
    publicKey: {
      ...value,
      challenge: fromBase64Url(value.challenge),
      user: { ...value.user, id: fromBase64Url(value.user.id) },
    },
  });
  if (
    !(credential instanceof PublicKeyCredential) ||
    !(credential.response instanceof AuthenticatorAttestationResponse)
  )
    throw Error("Wallet passkey creation did not complete.");
  const transports: Record<string, string> = {
    ble: "AUTHENTICATOR_TRANSPORT_BLE",
    internal: "AUTHENTICATOR_TRANSPORT_INTERNAL",
    nfc: "AUTHENTICATOR_TRANSPORT_NFC",
    usb: "AUTHENTICATOR_TRANSPORT_USB",
    hybrid: "AUTHENTICATOR_TRANSPORT_HYBRID",
    "smart-card": "AUTHENTICATOR_TRANSPORT_SMART_CARD",
  };
  return walletCredentialSchema.parse({
    credentialId: encoded(credential.rawId),
    clientDataJson: encoded(credential.response.clientDataJSON),
    attestationObject: encoded(credential.response.attestationObject),
    transports: credential.response.getTransports().map((v) => {
      if (!transports[v]) throw Error("Unsupported passkey transport");
      return transports[v];
    }),
  });
}

export async function walletAssertion(
  originalBody: string,
  credentialId: string,
  rpId: string,
) {
  if (rpId !== window.location.hostname || !window.isSecureContext)
    throw Error("Wallet signing origin mismatch");
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(originalBody),
  );
  const hex = Array.from(new Uint8Array(digest), (x) =>
    x.toString(16).padStart(2, "0"),
  ).join("");
  const credential = await navigator.credentials.get({
    publicKey: {
      rpId,
      challenge: new TextEncoder().encode(hex),
      allowCredentials: [
        { id: fromBase64Url(credentialId), type: "public-key" },
      ],
      userVerification: "required",
      timeout: 60000,
    },
  });
  if (
    !(credential instanceof PublicKeyCredential) ||
    !(credential.response instanceof AuthenticatorAssertionResponse)
  )
    throw Error("Wallet signing approval did not complete");
  return {
    credentialId: encoded(credential.rawId),
    authenticatorData: encoded(credential.response.authenticatorData),
    clientDataJson: encoded(credential.response.clientDataJSON),
    signature: encoded(credential.response.signature),
  };
}

// Authorized public wallet metadata only. No signing keys or provider credentials.
export type NativeWallet = z.infer<typeof walletList>["wallets"][number];
export function walletObservationStatus(wallet: NativeWallet, now: number) {
  if (wallet.state === "quarantined") return "Needs review";
  if (!wallet.observation) return "Not observed";
  const at = Date.parse(wallet.observed_at ?? "");
  return Number.isFinite(at) && at <= now + 30_000 && now - at <= 180_000
    ? "Recently observed"
    : "Historical observation";
}
export function walletUsdcBalance(wallet: NativeWallet): string {
  const amount = wallet.observation?.assets.find(
    (a) => a.symbol === "USDC" && a.decimals === 6,
  );
  return amount
    ? formatUnits(amount.raw, 6)
        .replace(/(\.\d*?)0+$/, "$1")
        .replace(/\.$/, "")
    : "Not observed";
}

export function walletCsv(
  wallets: z.infer<typeof walletList>["wallets"],
): string {
  const cell = (raw: string) => {
    const safe = /^[=+@\-\t\r]/.test(raw) ? "'" + raw : raw;
    return '"' + safe.replaceAll('"', '""') + '"';
  };
  const rows = [
    [
      "wallet_id",
      "customer_reference",
      "network",
      "address",
      "state",
      "observed_at",
      "asset",
      "raw_units",
      "decimals",
    ],
  ];
  for (const wallet of wallets) {
    const assets = wallet.observation?.assets;
    if (assets?.length) {
      for (const asset of assets)
        rows.push([
          wallet.id,
          wallet.customer_reference,
          wallet.network,
          wallet.address,
          wallet.state,
          wallet.observed_at ?? "",
          asset.symbol,
          asset.raw,
          String(asset.decimals),
        ]);
    } else
      rows.push([
        wallet.id,
        wallet.customer_reference,
        wallet.network,
        wallet.address,
        wallet.state,
        "",
        "",
        "",
        "",
      ]);
  }
  return rows.map((row) => row.map(cell).join(",")).join("\r\n") + "\r\n";
}
