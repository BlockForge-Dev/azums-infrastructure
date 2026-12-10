import { z } from "zod";
import { staffRequest, StaffError } from "./staff";
import type { ProviderOperations } from "./provider-generated";

export const restrictionStates = [
  "active",
  "under_review",
  "restricted",
  "suspended",
  "reinstated",
] as const;
export const restrictionState = z.enum(restrictionStates);
export const restrictionView: z.ZodType<
  ProviderOperations["get_v1_internal_organizations_org_restrictions"]["response"]
> = z.object({
  organization_id: z.string().uuid(),
  state: restrictionState,
  revision: z.number().int().nonnegative().safe(),
  new_financial_work_allowed: z.boolean(),
  can_write: z.boolean(),
  limit: z.literal(50),
  recent_mfa_required: z.literal(true),
  customer_signing_authority_granted: z.literal(false),
  real_money_enabled: z.literal(false),
  history: z
    .array(
      z.object({
        id: z.string().uuid(),
        revision: z.number().int().positive().safe(),
        previous_revision: z.number().int().nonnegative().safe(),
        previous_state: restrictionState,
        state: restrictionState,
        reason: z.string(),
        case_reference: z.string(),
        actor_id: z.string().uuid(),
        request_id: z.string().uuid(),
        created_at: z.string(),
      }),
    )
    .max(50),
});
export const restrictionResult: z.ZodType<
  ProviderOperations["post_v1_internal_organizations_org_restrictions"]["response"]
> = z.object({
  id: z.string().uuid(),
  organization_id: z.string().uuid(),
  previous_state: restrictionState,
  state: restrictionState,
  revision: z.number().int().positive().safe(),
  case_reference: z.string(),
  accepted: z.literal(true),
  customer_signing_authority_granted: z.literal(false),
  real_money_enabled: z.literal(false),
});
export type Restriction = z.infer<typeof restrictionView>;
export type RestrictionInput =
  ProviderOperations["post_v1_internal_organizations_org_restrictions"]["request"];
function path(org: string): `organizations/${string}/restrictions` {
  if (!z.string().uuid().safeParse(org).success) throw new StaffError(400);
  return `organizations/${org}/restrictions`;
}
export async function loadRestriction(org: string, signal?: AbortSignal) {
  const result = await staffRequest(
    path(org),
    restrictionView,
    undefined,
    signal,
  );
  if (result.organization_id !== org) throw new StaffError(502);
  return result;
}
export async function changeRestriction(
  org: string,
  key: string,
  body: RestrictionInput,
) {
  if (!/^[A-Za-z0-9_-]{8,80}$/.test(key)) throw new StaffError(400);
  const result = await staffRequest(
    path(org),
    restrictionResult,
    body,
    undefined,
    key,
  );
  if (
    result.organization_id !== org ||
    result.revision !== body.expected_revision + 1 ||
    result.state !== body.state
  )
    throw new StaffError(502);
  return result;
}
