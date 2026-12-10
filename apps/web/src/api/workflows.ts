import { z } from "zod";
import { ApiError } from "./client";
import type { ProviderOperations } from "./provider-generated";

const env = z.enum(["local", "sandbox", "staging", "production"]);
const id = z.string().uuid();
const serviceId = z.enum([
  "wallets",
  "collections",
  "checkout",
  "payouts",
  "gas",
  "treasury",
  "cross-chain",
  "compliance",
  "outcomes",
  "recovery",
  "developers",
  "billing",
]);
const rawUnits = z
  .string()
  .regex(/^(0|[1-9][0-9]*)$/)
  .max(20)
  .refine(
    (v) =>
      /^(0|[1-9][0-9]*)$/.test(v) &&
      v.length <= 20 &&
      BigInt(v) <= 18_446_744_073_709_551_615n,
  );
const workflowServices: Record<string, string> = {
  wallet_enrollment: "wallets",
  native_collection: "collections",
  native_deposit: "collections",
  native_checkout: "checkout",
  native_transfer: "payouts",
  native_sweep: "treasury",
  native_cross_chain: "cross-chain",
};
export const workflowOperation = z
  .object({
    id,
    kind: z.enum([
      "wallet_enrollment",
      "subscription_payment",
      "subscription_setup",
      "subscription_invoice",
      "native_collection",
      "native_deposit",
      "native_checkout",
      "native_transfer",
      "native_sweep",
      "native_cross_chain",
    ]),
    service: z.enum([
      "wallets",
      "billing",
      "collections",
      "checkout",
      "payouts",
      "treasury",
      "cross-chain",
    ]),
    phase: z.enum([
      "recorded",
      "awaiting_authorization",
      "in_progress",
      "awaiting_payment",
      "awaiting_verification",
      "verified",
      "failed",
      "cancelled",
      "expired",
      "reversed",
      "needs_review",
    ]),
    source_status: z.string(),
    recorded_at: z.string().datetime({ offset: true }),
    time_basis: z.enum(["original_record", "subscription_registered_at"]),
    amount: z
      .union([
        z.object({
          raw: rawUnits,
          unit: z.string().regex(/^[A-Z]{3}$/),
          decimals: z.literal(2),
          kind: z.literal("provider_minor"),
        }),
        z.object({
          raw: z
            .string()
            .regex(/^(0|[1-9][0-9]*)$/)
            .max(78)
            .refine(
              (v) =>
                /^(0|[1-9][0-9]*)$/.test(v) &&
                v.length <= 78 &&
                BigInt(v) <= 2n ** 256n - 1n,
            ),
          unit: z.literal("USDC"),
          decimals: z.literal(6),
          kind: z.literal("token_raw"),
        }),
      ])
      .nullable(),
    receipt_id: id.nullable(),
    parent_payment_id: id.nullable(),
    attention_required: z.boolean(),
    source_href: z
      .string()
      .regex(
        /^\/app\/(wallets|billing|collections|checkout|payouts|treasury|cross-chain)$/,
      ),
    stablecoin_settlement_asserted: z.literal(false),
    customer_ledger_credit_asserted: z.literal(false),
    read_only: z.literal(true),
  })
  .refine(
    (v) =>
      v.service === (workflowServices[v.kind] ?? "billing") &&
      v.source_href === `/app/${v.service}` &&
      (!v.amount ||
        (v.amount.kind === "token_raw") === v.kind.startsWith("native_")),
    "Operation does not match its product",
  )
  .refine(
    (v) =>
      !(
        v.phase === "verified" &&
        (v.kind === "subscription_payment" || v.kind === "subscription_invoice")
      ) || v.receipt_id !== null,
    "Payment verification requires a receipt",
  );
export type WorkflowOperation = z.infer<typeof workflowOperation>;
export const workflowPage: z.ZodType<
  ProviderOperations["get_v1_organizations_org_workflows"]["response"]
> = z.object({
  organization_id: id,
  environment: env,
  operations: z.array(workflowOperation).max(50),
  next_cursor: z
    .string()
    .regex(/^[A-Za-z0-9_-]{1,1024}$/)
    .nullable(),
  visibility: z.literal("current_actor_and_scopes"),
  source_time_boundary_epoch: z.number().int().safe().nonnegative(),
  states_are_current_not_a_historical_snapshot: z.literal(true),
  financial_mutations_performed: z.literal(false),
  read_only: z.literal(true),
});
export const serviceCatalog: z.ZodType<
  ProviderOperations["get_v1_organizations_org_services"]["response"]
> = z.object({
  organization_id: id,
  environment: env,
  version: z.literal("platform-services-v1"),
  organization_ledger_owned_by: z.literal("integrating_business"),
  custody: z.literal("customer_or_business_controlled"),
  modular_products: z.literal(true),
  availability_grants_execution_authority: z.literal(false),
  real_money_enabled: z.literal(false),
  services: z
    .array(
      z.object({
        id: serviceId,
        title: z.string(),
        href: z.string().regex(/^\/app\/[a-z-]+$/),
        purpose: z.string(),
        reliability: z.string(),
        customer_responsibility: z.string(),
        read_permission: z.string(),
        read_access: z.boolean(),
        connection_status: z.enum(["available", "limited", "unavailable"]),
        detail: z.string(),
        production_certified: z.literal(false),
      }),
    )
    .length(12),
});
export const reliabilitySnapshot: z.ZodType<
  ProviderOperations["get_v1_organizations_org_reliability"]["response"]
> = z.object({
  organization_id: id,
  environment: env,
  observed_at_epoch: z.number().int().safe().nonnegative(),
  visibility: z.literal("current_actor_and_scopes"),
  counts: z.object({
    visible_operations: z.number().int().safe().nonnegative(),
    unresolved_operations: z.number().int().safe().nonnegative(),
    verified_subscription_payments: z.number().int().safe().nonnegative(),
  }),
  wallet_records_visible: z.boolean(),
  billing_records_visible: z.boolean(),
  metrics: z.array(
    z.object({
      id: z.enum([
        "api_availability",
        "deposit_attribution_accuracy",
        "deposit_detection_lag",
        "duplicate_economic_actions",
        "payout_outcome_accuracy",
        "webhook_delivery_rate",
        "recovery_resolution_time",
        "reconciliation_accuracy",
        "signing_policy_violations",
        "billing_correctness",
      ]),
      value: z.null(),
      unit: z.string(),
      status: z.literal("not_measured"),
    }),
  ),
  production_sla_proven: z.literal(false),
  read_only: z.literal(true),
});
type Context = { id: string; environment: string };
async function read<T>(
  context: Context,
  suffix: string,
  schema: z.ZodType<T>,
  signal?: AbortSignal,
): Promise<T> {
  id.parse(context.id);
  env.parse(context.environment);
  const response = await fetch(`/v1/organizations/${context.id}/${suffix}`, {
    credentials: "same-origin",
    cache: "no-store",
    redirect: "error",
    headers: { Accept: "application/json" },
    signal: signal ?? null,
  });
  if (!response.ok)
    throw new ApiError(response.status, "workflow_read", undefined, false);
  const data = schema.parse(await response.json());
  if (data && typeof data === "object") {
    if (
      ("organization_id" in data && data.organization_id !== context.id) ||
      ("environment" in data && data.environment !== context.environment)
    )
      throw Error("Workspace activity could not be verified.");
  }
  return data;
}
export function loadWorkflows(
  context: Context,
  cursor?: string,
  signal?: AbortSignal,
) {
  if (cursor)
    z.string()
      .regex(/^[A-Za-z0-9_-]{1,1024}$/)
      .parse(cursor);
  return read(
    context,
    cursor ? `workflows/page/${cursor}` : "workflows",
    workflowPage,
    signal,
  );
}
export function loadServices(context: Context, signal?: AbortSignal) {
  return read(context, "services", serviceCatalog, signal);
}
export function loadReliability(context: Context, signal?: AbortSignal) {
  return read(context, "reliability", reliabilitySnapshot, signal);
}
