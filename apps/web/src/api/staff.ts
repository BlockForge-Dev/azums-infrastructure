import { z } from "zod";
import type { ProviderOperations } from "./provider-generated";
export const staffSession: z.ZodType<
  ProviderOperations["get_v1_internal_session"]["response"]
> = z.object({
  staff_id: z.string().uuid(),
  email: z.string().email(),
  name: z.string(),
  role: z.enum(["read_only_admin", "organization_reviewer"]),
  permissions: z.array(
    z.enum([
      "internal.overview.read",
      "internal.platform.read",
      "internal.organizations.restrict",
    ]),
  ),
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
          ? "Please sign in again."
          : status === 403
            ? "You don't have access to this action."
            : "The staff service is unavailable. Try again later.",
    );
  }
}
export const staffSectionIds = [
  "organizations",
  "payments",
  "outcomes",
  "support",
  "risk",
  "compliance",
  "enforcement",
  "audit",
  "infrastructure",
  "wallets",
  "billing",
] as const;
export type StaffSectionId = (typeof staffSectionIds)[number];
export const staffSection: z.ZodType<
  ProviderOperations["get_v1_internal_sections_section"]["response"]
> = z
  .object({
    section: z.enum(staffSectionIds),
    title: z.string(),
    description: z.string(),
    environment: z.enum(["local", "sandbox", "staging"]),
    data_state: z.enum(["available", "not_connected"]),
    columns: z.array(
      z.object({
        key: z.string(),
        label: z.string(),
        kind: z.enum(["text", "money"]),
      }),
    ),
    rows: z.array(z.record(z.string(), z.string())).max(50),
    total_count: z.number().int().nonnegative().safe().nullable(),
    limit: z.literal(50),
    note: z.string(),
    administrative_writes_enabled: z.literal(false),
    financial_execution_enabled: z.literal(false),
  })
  .superRefine((value, ctx) => {
    const keys = new Set(value.columns.map((c) => c.key));
    for (const row of value.rows)
      if (!row["id"] || Object.keys(row).some((k) => !keys.has(k)))
        ctx.addIssue({
          code: "custom",
          message: "Unexpected staff record projection",
        });
    for (const row of value.rows)
      for (const column of value.columns)
        if (
          column.kind === "money" &&
          (!/^[0-9]+$/.test(row[column.key] ?? "") ||
            !["USD", "NGN", "GHS", "ZAR", "KES", "XOF"].includes(
              row["currency"] ?? "",
            ))
        )
          ctx.addIssue({
            code: "custom",
            message: "Invalid exact financial record",
          });
  });
export async function staffRequest<T>(
  path:
    | "session"
    | "overview"
    | "integrations"
    | `sections/${StaffSectionId}`
    | "auth/login"
    | "auth/mfa"
    | "auth/logout"
    | `organizations/${string}/restrictions`,
  schema: z.ZodType<T>,
  body?: unknown,
  signal?: AbortSignal,
  idempotencyKey?: string,
): Promise<T> {
  const response = await fetch(`/v1/internal/${path}`, {
    method: body === undefined ? "GET" : "POST",
    credentials: "same-origin",
    cache: "no-store",
    redirect: "error",
    headers: {
      Accept: "application/json",
      ...(idempotencyKey ? { "Idempotency-Key": idempotencyKey } : {}),
      ...(body === undefined
        ? {}
        : { "Content-Type": "application/json", "X-Azums-CSRF": "1" }),
    },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    ...(signal ? { signal } : {}),
  });
  if (!response.ok) throw new StaffError(response.status);
  try {
    return schema.parse(await response.json());
  } catch {
    throw new StaffError(502);
  }
}
export const passwordAccepted = z.object({ mfa_required: z.literal(true) });
export const mfaAccepted = z.object({ mfa_verified: z.literal(true) });
export const signedOut = z.object({ signed_out: z.literal(true) });
