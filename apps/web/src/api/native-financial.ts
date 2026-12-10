import metadata from "./native-contract.json";
import type { ProviderOperations } from "./provider-generated";
import { ApiError } from "./client";
import { validate, type Schema } from "./contract";
import { compressedBrowserPublicKey } from "./native-wallets";

type Operation = keyof typeof metadata;
type Params = {
  org?: string;
  id?: string;
  token?: string;
  index?: string;
  kind?: ProviderOperations["get_v1_organizations_org_native_outcomes_kind_id"]["response"]["source"]["source_kind"];
};
export type NativeResponse<I extends Operation> =
  ProviderOperations[I]["response"];
export async function nativeCall<I extends Operation>(
  operation: I,
  params: Params,
  options: {
    body?: ProviderOperations[I]["request"];
    key?: string;
    signal?: AbortSignal;
  } = {},
): Promise<NativeResponse<I>> {
  const op = metadata[operation];
  const publicRead =
    operation.startsWith("get_v1_native_checkout_") ||
    operation.startsWith("post_v1_native_checkout_");
  const path = op.path.replace(/\{([^}]+)\}/g, (_, key: keyof Params) => {
    const value = params[key];
    if (
      !value ||
      !(
        key === "token"
          ? /^[a-f0-9]{64}$/
          : key === "kind"
            ? /^(checkout|transfer|deposit|cross_chain)$/
            : key === "index"
              ? /^(0|[1-9]|1[0-9])$/
              : /^[a-f0-9-]{36}$/
      ).test(value)
    )
      throw Error("Choose an authorized record.");
    return value;
  });
  const mutation = op.method === "POST";
  if (op.request) validate(op.request as Schema, options.body, "request");
  if (op.idempotent && !/^[a-zA-Z0-9_-]{8,80}$/.test(options.key ?? ""))
    throw Error("An original request identity is required.");
  let response: Response;
  try {
    response = await fetch(path, {
      method: op.method,
      credentials: publicRead ? "omit" : "same-origin",
      cache: "no-store",
      redirect: "error",
      ...(options.signal ? { signal: options.signal } : {}),
      headers: {
        Accept: "application/json",
        ...(mutation
          ? { "Content-Type": "application/json", "X-Azums-CSRF": "1" }
          : {}),
        ...(op.idempotent ? { "Idempotency-Key": options.key! } : {}),
      },
      ...(mutation ? { body: JSON.stringify(options.body) } : {}),
    });
  } catch {
    throw new ApiError(0, "native_transport_unavailable", undefined, mutation);
  }
  const rawId = response.headers.get("x-request-id");
  const requestId =
    rawId && /^[a-zA-Z0-9_-]{1,80}$/.test(rawId) ? rawId : undefined;
  if (!response.ok)
    throw new ApiError(
      response.status,
      "native_request_failed",
      requestId,
      mutation && response.status >= 500,
    );
  try {
    const value: unknown = await response.json();
    validate(op.response as Schema, value, "response");
    if (
      params.org &&
      value &&
      typeof value === "object" &&
      "organization_id" in value &&
      value.organization_id !== params.org
    )
      throw Error("Workspace response mismatch.");
    const record = (v: unknown): Record<string, unknown> =>
      v && typeof v === "object" && !Array.isArray(v)
        ? (v as Record<string, unknown>)
        : {};
    const payload = record(value);
    if (operation.endsWith("signing-request")) {
      const browser = payload["authorization_method"] === "browser_key";
      if (
        browser
          ? payload["requires_customer_passkey"] !== false ||
            typeof payload["browser_public_key"] !== "string" ||
            compressedBrowserPublicKey(payload["browser_public_key"]) !==
              payload["credential_id"]
          : payload["requires_customer_passkey"] !== true ||
            (payload["authorization_method"] !== undefined &&
              payload["authorization_method"] !== "passkey") ||
            payload["browser_public_key"] != null
      )
        throw Error("Wallet authorization response mismatch.");
    }
    if (
      operation === "get_v1_native_checkout_token" &&
      payload["qr_kind"] === "solana_pay_transaction" &&
      (payload["network"] !== "solana_devnet" ||
        payload["qr_payload"] !==
          `solana:https://staging.getazums.com/v1/native-checkout/${params.token}/solana-pay`)
    )
      throw Error("Payer instruction context mismatch.");
    if (params.kind) {
      const source = record(
        payload["source"] ?? record(payload["receipt"])["document"],
      );
      if (
        source["source_kind"] !== params.kind ||
        source["source_id"] !== params.id
      )
        throw Error("Original source response mismatch.");
    }
    if (payload["receipt"]) {
      const receipt = record(record(payload["receipt"])["document"]);
      if (
        receipt["organization_id"] !== params.org ||
        (operation === "get_v1_organizations_org_native_outcomes_receipts_id" &&
          receipt["receipt_id"] !== params.id)
      )
        throw Error("Receipt context mismatch.");
    }
    if (
      operation === "get_v1_organizations_org_native_billing_invoices_id" &&
      record(payload["invoice"])["id"] !== params.id
    )
      throw Error("Invoice response mismatch.");
    return value as NativeResponse<I>;
  } catch {
    throw new ApiError(
      response.status,
      "native_contract_mismatch",
      requestId,
      mutation,
    );
  }
}
export type Collection =
  NativeResponse<"get_v1_organizations_org_native_collections">["collections"][number];
export type Order =
  NativeResponse<"get_v1_organizations_org_native_orders">["orders"][number];
export type Transfer =
  NativeResponse<"get_v1_organizations_org_native_payouts">["transfers"][number];
export type PublicOrder = NativeResponse<"get_v1_native_checkout_token">;
export function usdcRaw(value: string): string {
  if (!/^(0|[1-9][0-9]*)(\.[0-9]{1,6})?$/.test(value))
    throw Error("Use up to six decimal places.");
  const [whole, fraction = ""] = value.split(".");
  const raw = BigInt(whole!) * 1000000n + BigInt(fraction.padEnd(6, "0"));
  if (raw <= 0n || raw > 100000000n)
    throw Error("Enter an amount between 0.000001 and 100 USDC.");
  return raw.toString();
}
