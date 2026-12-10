import { z } from "zod";
import { ApiError } from "./client";

const minor = z
  .string()
  .regex(/^[1-9][0-9]*$/)
  .refine((v) => BigInt(v) <= 18446744073709551615n);
export const planSchema = z.object({
  id: z.string(),
  name: z.string(),
  currency: z.enum(["NGN", "USD", "GHS", "ZAR", "KES", "XOF"]),
  amount_minor: minor,
  interval: z.enum(["monthly", "annually"]),
  renewal: z.enum(["manual", "automatic"]),
  provider_plan_code: z.string().optional(),
  features: z.array(z.string()),
  provisioned_wallet_limit: z
    .number()
    .int()
    .positive()
    .max(2147483647)
    .optional(),
});
export const plansSchema = z.object({
  configured: z.boolean(),
  catalog_version: z.string().optional(),
  plans: z.array(planSchema),
  environment: z.enum(["staging", "production"]),
  reason: z.string().optional(),
});
export const checkoutSchema = z.object({
  id: z.string().uuid(),
  plan: planSchema,
  amount_minor: minor,
  currency: z.string(),
  state: z.enum([
    "initializing",
    "ready",
    "initialization_unknown",
    "pending",
    "paid",
    "failed",
    "reversed",
  ]),
  reference: z.string(),
  authorization_url: z.string().url().nullable(),
  created_at: z.string(),
});
export const statusSchema = z.object({
  environment: z.enum(["staging", "production"]),
  grants: z.array(
    z.object({
      id: z.string().uuid(),
      plan: planSchema,
      valid_from: z.string(),
      valid_until: z.string(),
    }),
  ),
});
export const checkoutsSchema = z.object({ checkouts: z.array(checkoutSchema) });
export const receiptsSchema = z.object({
  receipts: z.array(
    z.object({
      id: z.string().uuid(),
      checkout_id: z.string().uuid(),
      provider_transaction_id: z.string(),
      provider_reference: z.string(),
      amount_minor: minor,
      currency: z.string(),
      fees_minor: z.string().nullable(),
      verified_at: z.string(),
      reversed: z.boolean(),
    }),
  ),
});
export type Checkout = z.infer<typeof checkoutSchema>;

// These endpoints have a dedicated Rust contract; the historical M30 contract
// remains immutable. Browser redirects/queries are never proof of payment.
export async function commercial<T>(
  org: string,
  path: string,
  schema: z.ZodType<T>,
  body?: unknown,
  key?: string,
  signal?: AbortSignal,
): Promise<T> {
  if (
    !z.string().uuid().safeParse(org).success ||
    !/^(plans|status|checkout|checkouts|receipts|currencies|quotes|subscription-offers|subscription-quotes|subscriptions|subscription-quotes\/[a-f0-9-]{36}|subscriptions\/[a-f0-9-]{36}\/(cancel|reconcile)|quotes\/[a-f0-9-]{36}|checkouts\/[a-f0-9-]{36}(\/verify)?)$/.test(
      path,
    )
  )
    throw new Error("Invalid billing path");
  const mutation = body !== undefined;
  let response: Response;
  try {
    response = await fetch(`/v1/organizations/${org}/billing/${path}`, {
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
    throw new ApiError(0, "transport_unavailable", undefined, mutation);
  }
  const requestId = response.headers.get("x-request-id") ?? undefined;
  if (!response.ok)
    throw new ApiError(
      response.status,
      "billing_request_failed",
      requestId,
      mutation && response.status >= 500,
    );
  try {
    return schema.parse(await response.json());
  } catch {
    throw new ApiError(
      response.status,
      "billing_contract_mismatch",
      requestId,
      mutation,
    );
  }
}
export function money(value: string, currency: string): string {
  if (!/^[0-9]+$/.test(value)) throw new Error("Exact minor units required");
  const amount = BigInt(value);
  if (currency === "XOF") {
    if (amount % 100n !== 0n) throw new Error("Whole XOF required");
    return `${currency} ${(amount / 100n).toLocaleString("en-US")}`;
  }
  return `${currency} ${(amount / 100n).toLocaleString("en-US")}.${(amount % 100n).toString().padStart(2, "0")}`;
}
export function checkoutDestination(raw: string): string {
  const url = new URL(raw);
  if (
    url.protocol !== "https:" ||
    url.hostname !== "checkout.paystack.com" ||
    url.port ||
    url.username ||
    url.password ||
    url.hash ||
    url.pathname === "/"
  )
    throw new Error("Untrusted payment destination");
  return url.href;
}
