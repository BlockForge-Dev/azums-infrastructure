import { z } from "zod";
import { ApiError } from "./client";
import {
  identityKeyScopes,
  type ProviderOperations,
} from "./provider-generated";
const uuid = z.string().uuid();
const env = z.enum(["staging", "production"]);
export const membersSchema = z.object({
  members: z.array(
    z.object({
      user_id: uuid,
      email: z.string(),
      display_name: z.string(),
      role: z.string(),
      active: z.boolean(),
    }),
  ),
});
export const keysSchema = z.object({
  keys: z.array(
    z.object({
      id: uuid,
      name: z.string(),
      prefix: z.string(),
      scopes: z.array(z.string()),
      created_by: uuid,
      environment: env,
      expires_at: z.string(),
      revoked_at: z.string().nullable(),
    }),
  ),
});
export const accessSchema: z.ZodType<
  ProviderOperations["get_v1_organizations_org_access"]["response"]
> = z.object({
  environment: env,
  access_mode: z.enum([
    "developer_free",
    "subscription_access",
    "payment_required",
  ]),
  testnet_only: z.boolean(),
  team_seats: z.number().int().nonnegative().nullable(),
  active_members: z.number().int().nonnegative().nullable(),
  pending_invitations: z.number().int().nonnegative().nullable(),
  can_issue_api_keys: z.boolean(),
  can_invite_members: z.boolean(),
  supported_key_scopes: z.array(z.enum(identityKeyScopes)),
  real_money_enabled: z.literal(false),
});
export const secretSchema = z
  .object({
    id: uuid,
    secret: z.string().regex(/^azums_(staging|live)_[a-f0-9]{64}$/),
    shown_once: z.literal(true),
    environment: env,
    scopes: z.array(z.string()),
    previous_id: uuid.optional(),
  })
  .superRefine((value, ctx) => {
    const prefix =
      value.environment === "staging" ? "azums_staging_" : "azums_live_";
    if (!value.secret.startsWith(prefix))
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        message: "Credential belongs to another deployment",
      });
  });
export type Member = z.infer<typeof membersSchema>["members"][number];
export type KeyRecord = z.infer<typeof keysSchema>["keys"][number];
export type IssuedSecret = z.infer<typeof secretSchema>;
export type Invite =
  ProviderOperations["post_v1_organizations_org_invitations"]["request"];
export type KeyInput =
  ProviderOperations["post_v1_organizations_org_keys"]["request"];
export type MemberChange =
  ProviderOperations["patch_v1_organizations_org_members_member"]["request"];
async function request<T>(
  org: string,
  path: string,
  method: "GET" | "POST" | "PATCH" | "DELETE",
  schema: z.ZodType<T>,
  body?: unknown,
  signal?: AbortSignal,
): Promise<T> {
  uuid.parse(org);
  if (
    !/^(access|members|members\/[a-f0-9-]{36}|invitations|keys|keys\/[a-f0-9-]{36}(?:\/rotate)?)$/.test(
      path,
    )
  )
    throw Error("Invalid identity operation");
  const mutation = method !== "GET";
  let response: Response;
  try {
    response = await fetch(`/v1/organizations/${org}/${path}`, {
      method,
      credentials: "same-origin",
      cache: "no-store",
      redirect: "error",
      ...(signal ? { signal } : {}),
      headers: {
        Accept: "application/json",
        ...(mutation
          ? { "Content-Type": "application/json", "X-Azums-CSRF": "1" }
          : {}),
      },
      ...(mutation ? { body: JSON.stringify(body ?? {}) } : {}),
    });
  } catch {
    throw new ApiError(
      0,
      "identity_transport_unavailable",
      undefined,
      mutation,
    );
  }
  const reference = response.headers.get("x-request-id") ?? undefined;
  if (!response.ok)
    throw new ApiError(
      response.status,
      "identity_request_failed",
      reference,
      mutation && response.status >= 500,
    );
  try {
    return schema.parse(await response.json());
  } catch {
    throw new ApiError(
      response.status,
      "identity_contract_mismatch",
      reference,
      mutation,
    );
  }
}
export const identity = {
  access: (org: string, signal?: AbortSignal) =>
    request(org, "access", "GET", accessSchema, undefined, signal),
  members: (org: string, signal?: AbortSignal) =>
    request(org, "members", "GET", membersSchema, undefined, signal),
  keys: (org: string, signal?: AbortSignal) =>
    request(org, "keys", "GET", keysSchema, undefined, signal),
  invite: (org: string, body: Invite) =>
    request(
      org,
      "invitations",
      "POST",
      z.object({
        invitation_id: uuid,
        delivery_mode: z.literal("smtp"),
        expires_in_seconds: z.literal(172800),
      }),
      body,
    ),
  member: (org: string, id: string, body: MemberChange) =>
    request(
      org,
      `members/${uuid.parse(id)}`,
      "PATCH",
      z.object({ user_id: uuid, role: z.string(), active: z.boolean() }),
      body,
    ),
  createKey: (org: string, body: KeyInput) =>
    request(org, "keys", "POST", secretSchema, body),
  rotateKey: (org: string, id: string) =>
    request(org, `keys/${uuid.parse(id)}/rotate`, "POST", secretSchema, {}),
  revokeKey: (org: string, id: string) =>
    request(
      org,
      `keys/${uuid.parse(id)}`,
      "DELETE",
      z.object({ id: uuid, revoked: z.literal(true) }),
      {},
    ),
};
