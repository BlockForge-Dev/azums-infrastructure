import { z } from "zod";
const cents = z
  .string()
  .regex(/^(0|[1-9][0-9]*)$/)
  .refine((v) => BigInt(v) <= 18446744073709551615n)
  .nullable();
export const pricingSchema = z.object({
  version: z.string(),
  status: z.literal("proposed"),
  currency: z.literal("USD"),
  minor_units: z.literal(2),
  production_purchases_enabled: z.literal(false),
  founder_approved: z.literal(false),
  cost_validated: z.literal(false),
  provider_approved: z.literal(false),
  plans: z.array(
    z.object({
      id: z.string(),
      name: z.string(),
      monthly_minor: cents,
      annual_minor: cents,
      monthly_completed_operations: z.number().int().nonnegative().nullable(),
      monthly_active_wallets: z.number().int().nonnegative().nullable(),
      team_seats: z.number().int().nonnegative().nullable(),
      testnet_only: z.boolean(),
      operation_overage_minor: cents,
      active_wallet_overage_minor: cents,
      cctp_surcharge_minor: cents,
    }),
  ),
  terms: z
    .object({ failed_renewal_grace_days: z.number().int().positive() })
    .passthrough(),
});
export type ProposedPricing = z.infer<typeof pricingSchema>;
export async function loadPricing(
  signal?: AbortSignal,
): Promise<ProposedPricing> {
  const response = await fetch("/v1/pricing", {
    method: "GET",
    credentials: "omit",
    cache: "no-store",
    redirect: "error",
    headers: { Accept: "application/json" },
    ...(signal ? { signal } : {}),
  });
  if (!response.ok)
    throw Error("The pricing catalog is temporarily unavailable.");
  return pricingSchema.parse(await response.json());
}
export function usdCents(raw: string): string {
  const n = BigInt(raw);
  return `$${(n / 100n).toLocaleString("en-US")}${n % 100n === 0n ? "" : `.${String(n % 100n).padStart(2, "0")}`}`;
}
