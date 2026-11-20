import metadata from "./native-contract.json";
import type { ProviderOperations } from "./provider-generated";
import { ApiError } from "./client";
import { validate, type Schema } from "./contract";

type Operation = keyof typeof metadata;
type Params = { org?: string; id?: string; token?: string; index?: string };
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
  const publicRead = operation === "get_v1_native_checkout_token";
  const path = op.path.replace(/\{([^}]+)\}/g, (_, key: keyof Params) => {
    const value = params[key];
    if (
      !value ||
      !(
        key === "token"
          ? /^[a-f0-9]{64}$/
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
