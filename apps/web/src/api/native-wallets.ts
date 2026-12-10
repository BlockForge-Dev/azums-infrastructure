import { z } from "zod";
import { ApiError } from "./client";
import type { ProviderOperations } from "./provider-generated";
import { formatUnits } from "./amounts";

const uuid = z.string().uuid();
export const browserPublicKeySchema = z.string().regex(/^04[0-9a-f]{128}$/);
export const browserProofSchema = z
  .object({
    public_key: browserPublicKeySchema,
    signature: z.string().regex(/^[A-Za-z0-9_-]{86}$/),
  })
  .strict();
export type BrowserProof = z.infer<typeof browserProofSchema>;
const authorizationFields = {
  authorization_method: z.enum(["passkey", "browser_key"]).default("passkey"),
  browser_public_key: browserPublicKeySchema.nullable().default(null),
};
export function compressedBrowserPublicKey(publicKey: string): string {
  browserPublicKeySchema.parse(publicKey);
  return (
    (parseInt(publicKey.slice(-1), 16) % 2 ? "03" : "02") +
    publicKey.slice(2, 66)
  );
}
function validAuthorization(value: {
  authorization_method?: string;
  browser_public_key?: string | null;
  credential_id?: string | null;
  requires_customer_passkey?: boolean;
}): boolean {
  const browser = value.authorization_method === "browser_key";
  if (browser)
    return (
      !!value.browser_public_key &&
      (value.credential_id == null ||
        value.credential_id ===
          compressedBrowserPublicKey(value.browser_public_key)) &&
      value.requires_customer_passkey !== true
    );
  return !value.browser_public_key && value.requires_customer_passkey !== false;
}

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
  browser_enrollment_available: z.boolean().default(false),
  scaled_browser_enrollment_available: z.boolean().default(false),
  authorization_methods: z
    .array(z.enum(["passkey", "browser_key"]))
    .default(["passkey"]),
  networks: z.array(z.enum(["solana_devnet", "base_sepolia"])),
  assets: z.array(z.enum(["USDC", "TEST_USDT"])),
  customer_private_keys_required_by_server: z.literal(false),
  mainnet_enabled: z.literal(false),
  balance_is_ledger_credit: z.literal(false),
});
const asset = z.object({
  symbol: z.enum(["SOL", "ETH", "USDC", "TEST_USDT"]),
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
    isolated_test_data: z.boolean().default(false),
    ledger_credit_created: z.literal(false),
    testnet: z.literal(true),
  })
  .passthrough();
const walletPageSize = z.number().int().min(1).max(200);
const walletPageQuery = z
  .object({ cursor: uuid.optional(), limit: walletPageSize.optional() })
  .strict();

export const walletList: z.ZodType<
  ProviderOperations["get_v1_organizations_org_wallets"]["response"]
> = z
  .object({
    environment: z.enum(["staging", "production"]),
    limit: walletPageSize,
    next_cursor: uuid.nullish(),
    wallets: z.array(
      z
        .object({
          id: uuid,
          enrollment_id: uuid,
          customer_reference: z.string(),
          network: z.enum(["solana_devnet", "base_sepolia"]),
          address: z.string(),
          state: z.enum(["connected", "quarantined"]),
          credential_id: z.string(),
          ...authorizationFields,
          ownership_verified: z.boolean(),
          observation: observation.nullable(),
          observed_at: z.string().nullable(),
          testnet: z.literal(true),
          ledger_credit_created: z.literal(false),
        })
        .refine(
          validAuthorization,
          "Wallet authorization does not match its registered key",
        ),
    ),
  })
  .refine(
    ({ wallets, limit, next_cursor }) =>
      wallets.length <= limit &&
      new Set(wallets.map(({ id }) => id)).size === wallets.length &&
      (next_cursor == null || wallets.at(-1)?.id === next_cursor),
    "Wallet account page continuation does not match the returned accounts",
  )
  .transform(({ next_cursor, ...page }) =>
    next_cursor === undefined ? page : { ...page, next_cursor },
  );
export const walletOwnershipSchema: z.ZodType<
  ProviderOperations["get_v1_organizations_org_wallets_wallet_ownership"]["response"]
> = z
  .object({
    organization_id: uuid,
    wallet_id: uuid,
    enrollment_id: uuid,
    ownership_verified: z.boolean(),
    credential_id: z.string(),
    rp_id: z.literal("staging.getazums.com"),
    request: z
      .object({
        id: uuid,
        wallet_id: uuid,
        original_body: z.string().max(32768),
        expires_at_epoch: z.number().int().nonnegative(),
        unexpired: z.boolean(),
        consumed: z.boolean(),
      })
      .nullable(),
    ...authorizationFields,
    requires_customer_passkey: z.boolean(),
    authorizes_transactions: z.literal(false),
    server_now_epoch: z.number().int().nonnegative(),
  })
  .refine(validAuthorization, "Wallet authorization mode mismatch");
export type WalletOwnership = z.infer<typeof walletOwnershipSchema>;
const ownershipBody = z
  .object({
    purpose: z.literal("AZUMS_WALLET_OWNERSHIP_V1"),
    request_id: uuid,
    organization_id: uuid,
    enrollment_id: uuid,
    wallet_id: uuid,
    provider_child: uuid,
    provider_wallet: uuid,
    customer_credential_id: z.string(),
    nonce: z.string().regex(/^[a-f0-9]{64}$/),
    authorizes_transactions: z.literal(false),
  })
  .strict();
const browserOwnershipBody = z
  .object({
    purpose: z.literal("AZUMS_BROWSER_KEY_OWNERSHIP_V1"),
    request_id: uuid,
    organization_id: uuid,
    enrollment_id: uuid,
    wallet_id: uuid,
    provider_child: uuid,
    provider_wallet: uuid,
    public_key: browserPublicKeySchema,
    nonce: z.string().regex(/^[a-f0-9]{64}$/),
    authorizes_transactions: z.literal(false),
  })
  .strict();
function checkedOwnership(
  v: WalletOwnership,
  org: string,
  wallet: string,
): WalletOwnership {
  if (v.organization_id !== org || v.wallet_id !== wallet)
    throw new ApiError(502, "wallet_contract_mismatch", undefined, false);
  if (v.request) {
    if (v.request.wallet_id !== wallet)
      throw new ApiError(502, "wallet_contract_mismatch", undefined, false);
    let raw: unknown;
    try {
      raw = JSON.parse(v.request.original_body);
    } catch {
      throw new ApiError(502, "wallet_contract_mismatch", undefined, false);
    }
    if (v.authorization_method === "browser_key") {
      const b = browserOwnershipBody.safeParse(raw);
      if (
        !b.success ||
        b.data.organization_id !== org ||
        b.data.enrollment_id !== v.enrollment_id ||
        b.data.wallet_id !== wallet ||
        b.data.request_id !== v.request.id ||
        b.data.public_key !== v.browser_public_key
      )
        throw new ApiError(502, "wallet_contract_mismatch", undefined, false);
      return v;
    }
    const b = ownershipBody.safeParse(raw);
    if (
      !b.success ||
      b.data.organization_id !== org ||
      b.data.enrollment_id !== v.enrollment_id ||
      b.data.wallet_id !== v.request.wallet_id ||
      b.data.request_id !== v.request.id ||
      b.data.customer_credential_id !== v.credential_id
    )
      throw new ApiError(502, "wallet_contract_mismatch", undefined, false);
  }
  return v;
}
export async function readWalletOwnership(
  org: string,
  wallet: string,
): Promise<WalletOwnership> {
  return checkedOwnership(
    await nativeWalletApi(
      org,
      `wallets/${wallet}/ownership`,
      walletOwnershipSchema,
    ),
    org,
    wallet,
  );
}
export async function beginWalletOwnership(
  org: string,
  wallet: string,
  key: string,
): Promise<WalletOwnership> {
  return checkedOwnership(
    await nativeWalletApi(
      org,
      `wallets/${wallet}/ownership-request`,
      walletOwnershipSchema,
      {},
      key,
    ),
    org,
    wallet,
  );
}
export async function proveWalletOwnership(
  org: string,
  wallet: string,
  body: ProviderOperations["post_v1_organizations_org_wallets_wallet_ownership"]["request"],
): Promise<WalletOwnership> {
  return checkedOwnership(
    await nativeWalletApi(
      org,
      `wallets/${wallet}/ownership`,
      walletOwnershipSchema,
      body,
    ),
    org,
    wallet,
  );
}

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
> = z
  .object({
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
    ...authorizationFields,
    provisioning_method: z.literal("scaled_browser").optional(),
    registration_body: z.string().max(32768).nullable().default(null),
    creation_options: options.nullable(),
    testnet: z.literal(true),
    mainnet_enabled: z.literal(false),
  })
  .refine(
    (v) =>
      validAuthorization(v) &&
      (v.provisioning_method !== "scaled_browser" ||
        v.authorization_method === "browser_key") &&
      (v.authorization_method !== "browser_key" ||
        (v.creation_options === null &&
          (!!v.registration_body ||
            (v.provisioning_method === "scaled_browser" &&
              v.state !== "awaiting_credential")))),
    "Enrollment authorization mismatch",
  )
  .transform(({ provisioning_method, ...enrollment }) => ({
    ...enrollment,
    ...(provisioning_method === undefined ? {} : { provisioning_method }),
  }));
export type WalletEnrollment = z.infer<typeof enrollmentSchema>;
export const pendingWalletEnrollments: z.ZodType<
  ProviderOperations["get_v1_organizations_org_wallet-enrollments"]["response"]
> = z.object({
  environment: z.enum(["staging", "production"]),
  limit: z.literal(20),
  enrollments: z.array(
    z
      .object({
        id: uuid,
        customer_reference: z.string(),
        provisioning_method: z.literal("scaled_browser").optional(),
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
      })
      .transform(({ provisioning_method, ...enrollment }) => ({
        ...enrollment,
        ...(provisioning_method === undefined ? {} : { provisioning_method }),
      })),
  ),
});
const credentialBytes = z.string().regex(/^[A-Za-z0-9_-]+$/);
export const walletCredentialSchema = z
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

const scaledBrowserRegistrationBody = z
  .object({
    purpose: z.literal("AZUMS_WALLET_PROVISIONING_V1"),
    organization_id: uuid,
    job_id: uuid,
    customer_reference: z.string().regex(/^[A-Za-z0-9_-]{2,80}$/),
    ownership_kind: z.literal("customer_owned"),
    public_key: browserPublicKeySchema,
    challenge: z.string().regex(/^[a-f0-9]{64}$/),
  })
  .strict();

export function checkedBrowserRegistration(
  enrollment: WalletEnrollment,
  scope: {
    organizationId: string;
    userId: string;
    origin: string;
    enrollmentId: string;
    customerReference?: string;
    provisioningMethod?: "scaled_browser";
  },
  expectedPublicKey: string,
): string {
  const body = z
    .object({
      purpose: z.literal("AZUMS_BROWSER_KEY_REGISTRATION_V1"),
      org_id: uuid,
      user_id: uuid,
      enrollment_id: uuid,
      origin: z.string().url(),
      public_key: browserPublicKeySchema,
      challenge: z.string().regex(/^[A-Za-z0-9_-]{43}$/),
    })
    .strict();
  let value: unknown;
  try {
    value = JSON.parse(enrollment.registration_body ?? "");
  } catch {
    throw new Error("Refresh the original wallet setup before continuing.");
  }
  if (
    enrollment.id !== scope.enrollmentId ||
    enrollment.authorization_method !== "browser_key" ||
    enrollment.browser_public_key !== expectedPublicKey ||
    enrollment.provisioning_method !== scope.provisioningMethod
  )
    throw new Error(
      "This wallet setup belongs to a different account or browser.",
    );
  if (enrollment.provisioning_method === "scaled_browser") {
    const checked = scaledBrowserRegistrationBody.parse(value);
    if (
      enrollment.state !== "awaiting_credential" ||
      !enrollment.unexpired ||
      enrollment.customer_reference !== scope.customerReference ||
      checked.customer_reference !== scope.customerReference ||
      checked.public_key !== expectedPublicKey ||
      checked.organization_id !== scope.organizationId ||
      checked.job_id !== scope.enrollmentId
    )
      throw new Error(
        "This wallet setup belongs to a different account or browser.",
      );
    return enrollment.registration_body!;
  }
  const checked = body.parse(value);
  if (
    checked.public_key !== expectedPublicKey ||
    checked.org_id !== scope.organizationId ||
    checked.user_id !== scope.userId ||
    checked.enrollment_id !== scope.enrollmentId ||
    checked.origin !== scope.origin
  )
    throw new Error(
      "This wallet setup belongs to a different account or browser.",
    );
  return enrollment.registration_body!;
}

export async function nativeWalletApi<T>(
  org: string,
  path: string,
  schema: z.ZodType<T>,
  body?: unknown,
  key?: string,
  signal?: AbortSignal,
  page?: z.input<typeof walletPageQuery>,
): Promise<T> {
  uuid.parse(org);
  if (
    !/^(wallets(\/capabilities|\/[a-f0-9-]{36}(\/(balances|reconcile|ownership|ownership-request))?)?|wallet-enrollments(\/[a-f0-9-]{36}(\/(credential|reconcile))?)?)$/.test(
      path,
    )
  )
    throw Error("Invalid wallet operation");
  const mutation = body !== undefined;
  const params = new URLSearchParams();
  if (page) {
    if (path !== "wallets" || mutation)
      throw Error("Wallet pagination requires an account list request");
    const { cursor, limit } = walletPageQuery.parse(page);
    if (cursor !== undefined) params.set("cursor", cursor);
    if (limit !== undefined) params.set("limit", String(limit));
  }
  const query = params.size === 0 ? "" : `?${params}`;
  let response: Response;
  try {
    response = await fetch(`/v1/organizations/${org}/${path}${query}`, {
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
