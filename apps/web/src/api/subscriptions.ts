import { z } from "zod";
import type { ProviderOperations } from "./provider-generated";
import { planSchema } from "./commercial";

const fixedPlan = planSchema
  .extend({
    renewal: z.literal("automatic"),
    provider_plan_code: z.string(),
  })
  .transform(({ provisioned_wallet_limit: limit, ...plan }) => ({
    ...plan,
    ...(limit === undefined ? {} : { provisioned_wallet_limit: limit }),
  }));
const currency = z.enum(["USD", "NGN", "GHS", "ZAR", "KES", "XOF"]);
const reference = z
  .object({
    currency,
    rate_numerator: z.string(),
    rate_denominator: z.string(),
    source_epoch: z.number().int(),
  })
  .nullable();
export const subscriptionOffersSchema: z.ZodType<
  ProviderOperations["get_v1_organizations_org_billing_subscription-offers"]["response"]
> = z.discriminatedUnion("configured", [
  z.object({
    configured: z.literal(true),
    environment: z.enum(["staging", "production"]),
    plans: z.array(fixedPlan),
    catalog_version: z.string(),
    terms_version: z.string(),
    disclosure: z.string(),
    live_collections_enabled: z.literal(false),
  }),
  z.object({
    configured: z.literal(false),
    environment: z.enum(["staging", "production"]),
    plans: z.array(fixedPlan),
    reason: z.string(),
    live_collections_enabled: z.literal(false),
  }),
]);
export const fixedOfferSchema: z.ZodType<
  ProviderOperations["post_v1_organizations_org_billing_subscription-quotes"]["response"]
> = z.object({
  id: z.string().uuid(),
  environment: z.literal("staging"),
  plan: fixedPlan,
  terms: z.object({
    terms_version: z.literal("fixed-renewal-v1"),
    disclosure: z.string(),
    catalog_version: z.string(),
    plan: fixedPlan,
    catalog_currency: z.literal("USD"),
    catalog_amount_minor: z.string(),
    settlement_reference: reference,
    renewal: z.literal("automatic_fixed_fee"),
    variable_collection_authorized: z.literal(false),
    grace_days: z.literal(7),
    preserve_paid_term_on_cancel: z.literal(true),
    environment: z.literal("staging"),
  }),
  terms_sha256: z.string(),
  created_epoch: z.number().int(),
  expires_epoch: z.number().int(),
  unexpired: z.boolean(),
  quote_kind: z.literal("fixed_subscription_offer"),
  live_collections_enabled: z.literal(false),
});
export const subscriptionStatusSchema: z.ZodType<
  ProviderOperations["get_v1_organizations_org_billing_subscriptions"]["response"]
> = z.object({
  environment: z.enum(["staging", "production"]),
  subscriptions: z.array(
    z.object({
      id: z.string().uuid(),
      checkout_id: z.string().uuid(),
      plan: fixedPlan,
      created_at: z.string(),
      provider_status: z.string().nullable(),
      paid_until: z.string().nullable(),
      cancellation_state: z
        .enum(["dispatching", "unknown", "confirmed"])
        .nullable(),
      grace_until: z.string().nullable(),
    }),
  ),
  invoices: z.array(
    z.object({
      id: z.string().uuid(),
      subscription_id: z.string().uuid(),
      provider_invoice_code: z.string(),
      period_start: z.string(),
      period_end: z.string(),
      amount_minor: z.string(),
      currency,
      outcome: z.enum(["pending", "failed", "paid", "reversed"]),
      receipt_id: z.string().uuid().nullable(),
      observed_at: z.string(),
    }),
  ),
  dispatches: z.array(
    z.object({
      checkout_id: z.string().uuid(),
      state: z.enum([
        "dispatching",
        "unknown",
        "connected",
        "rejected",
        "cancelled_before_dispatch",
        "cancelled_unaccepted",
      ]),
      dispatch_at: z.string(),
    }),
  ),
  live_collections_enabled: z.literal(false),
  variable_collection_authorized: z.literal(false),
});
export type FixedOffer = z.infer<typeof fixedOfferSchema>;
