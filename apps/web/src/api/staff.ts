import { z } from "zod";
import type { ProviderOperations } from "./provider-generated";
export const staffSession: z.ZodType<
  ProviderOperations["get_v1_internal_session"]["response"]
> = z.object({
  staff_id: z.string().uuid(),
  email: z.string().email(),
  name: z.string(),
  role: z.literal("read_only_admin"),
  permissions: z.array(z.literal("internal.overview.read")),
  mfa_verified: z.literal(true),
  environment: z.enum(["local", "sandbox", "staging"]),
  expires_epoch: z.number().int().positive(),
});
export const staffOverview: z.ZodType<
  ProviderOperations["get_v1_internal_overview"]["response"]
> = z.object({
  environment: z.enum(["local", "sandbox", "staging"]),
  organizations: z.number().int().nonnegative().safe(),
  users: z.number().int().nonnegative().safe(),
  wallets: z.number().int().nonnegative().safe(),
  verified_test_payment_receipts: z.number().int().nonnegative().safe(),
  financial_execution_enabled: z.literal(false),
  administrative_writes_enabled: z.literal(false),
});
export class StaffError extends Error {
  constructor(public status: number) {
    super(
      status === 429
        ? "Too many attempts. Wait a minute before retrying."
        : status === 401
          ? "Sign-in failed or expired. Check your credentials and staff access."
          : status === 403
            ? "Staff authorization, MFA or browser-origin requirements were not met."
            : "The staff service is unavailable. Try again later.",
    );
  }
}
export async function staffRequest<T>(
  path:
    | "session"
    | "overview"
    | "integrations"
    | "auth/login"
    | "auth/mfa"
    | "auth/logout",
  schema: z.ZodType<T>,
  body?: unknown,
  signal?: AbortSignal,
): Promise<T> {
  const response = await fetch(`/v1/internal/${path}`, {
    method: body === undefined ? "GET" : "POST",
    credentials: "same-origin",
    cache: "no-store",
    redirect: "error",
    headers: {
      Accept: "application/json",
      ...(body === undefined
        ? {}
        : { "Content-Type": "application/json", "X-Azums-CSRF": "1" }),
    },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    ...(signal ? { signal } : {}),
  });
  if (!response.ok) throw new StaffError(response.status);
  return schema.parse(await response.json());
}
export const passwordAccepted = z.object({ mfa_required: z.literal(true) });
export const mfaAccepted = z.object({ mfa_verified: z.literal(true) });
export const signedOut = z.object({ signed_out: z.literal(true) });
