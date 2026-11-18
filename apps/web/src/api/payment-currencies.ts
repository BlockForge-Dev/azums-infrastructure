import { z } from "zod";
import type { ProviderOperations } from "./provider-generated";
export const chargeCurrency = z.enum([
  "USD",
  "NGN",
  "GHS",
  "ZAR",
  "KES",
  "XOF",
]);
export const currencyCatalog: z.ZodType<
  ProviderOperations["get_v1_pricing_currencies"]["response"]
> = z.object({
  version: z.literal("paystack-currencies-2026-11-18"),
  catalog_currency: z.literal("USD"),
  provider: z.literal("paystack"),
  source: z.literal("https://paystack.com/docs/api/#supported-currency"),
  fx_attribution: z.literal("https://www.exchangerate-api.com"),
  merchant_country: z.literal("NG"),
  production_collections_enabled: z.literal(false),
  international_cards: z.string(),
  unsupported_currency_policy: z.string(),
  currencies: z.array(
    z.object({
      code: chargeCurrency,
      name: z.string(),
      currency_decimals: z.union([z.literal(0), z.literal(2)]),
      provider_decimals: z.literal(2),
      merchant_countries: z.array(z.string()),
      merchant_verified: z.literal(false),
      checkout_enabled: z.literal(false),
      status: z.literal("merchant_enablement_not_verified"),
    }),
  ),
});
const minor = z
  .string()
  .regex(/^[1-9][0-9]*$/)
  .refine((v) => BigInt(v) <= 18446744073709551615n);
export const currencyQuote: z.ZodType<
  ProviderOperations["post_v1_organizations_org_billing_quotes"]["response"]
> = z
  .object({
    id: z.string().uuid(),
    environment: z.enum(["staging", "production"]),
    catalog_version: z.string(),
    plan_id: z.enum(["launch", "growth", "scale"]),
    interval: z.enum(["monthly", "annually"]),
    catalog_currency: z.literal("USD"),
    catalog_amount_minor: minor,
    currency: chargeCurrency,
    provider_amount_minor: minor,
    provider_decimals: z.literal(2),
    currency_decimals: z.union([z.literal(0), z.literal(2)]),
    rate_numerator: z.string().regex(/^[1-9][0-9]*$/),
    rate_denominator: z.string().regex(/^[1-9][0-9]*$/),
    fx_source: z.string(),
    fx_attribution: z.literal("https://www.exchangerate-api.com").nullable(),
    fx_source_epoch: z.number().int().positive().nullable(),
    created_epoch: z.number().int().positive(),
    expires_epoch: z.number().int().positive(),
    unexpired: z.boolean(),
    rounding: z.enum([
      "up_to_whole_currency_unit",
      "up_to_provider_minor_unit",
    ]),
    quote_kind: z.literal("reference_preview"),
    merchant_verified: z.literal(false),
    checkout_enabled: z.literal(false),
    renewal_authorized: z.literal(false),
    variable_usage_collection_authorized: z.literal(false),
    production_collections_enabled: z.literal(false),
  })
  .superRefine((v, ctx) => {
    if (
      v.expires_epoch - v.created_epoch !== 600 ||
      (v.currency === "XOF" && BigInt(v.provider_amount_minor) % 100n !== 0n)
    )
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "Invalid quote precision or lifetime",
      });
  });
export async function loadPaymentCurrencies(signal?: AbortSignal) {
  const response = await fetch("/v1/pricing/currencies", {
    credentials: "omit",
    cache: "no-store",
    redirect: "error",
    headers: { Accept: "application/json" },
    ...(signal ? { signal } : {}),
  });
  if (!response.ok) throw new Error("Payment currency information unavailable");
  return currencyCatalog.parse(await response.json());
}
