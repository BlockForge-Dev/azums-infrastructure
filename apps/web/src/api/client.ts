import { z } from "zod";
import { contract, validate } from "./contract";
import type { OperationId, Operations } from "./generated";

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    public requestId: string | undefined,
    public uncertain: boolean,
    public retryAfter: string | null = null,
  ) {
    super(
      uncertain
        ? "The result is uncertain. Inspect the original request before taking another action."
        : ({
            401: "Sign in again to continue.",
            402: "Your billing controls prevent this action.",
            403: "Your current session or permissions do not allow this action.",
            404: "This record is unavailable.",
            409: "The record or request has changed. Refresh and review it.",
            429: "Request limit reached. Wait before retrying.",
          }[status] ??
            "The request could not be completed. Review the inputs and request ID."),
    );
  }
}
const safeRequestId = (s: unknown) =>
  typeof s === "string" && /^[a-zA-Z0-9_-]{1,80}$/.test(s) ? s : undefined;

export function operationPath(
  id: OperationId,
  params: Record<string, string>,
): string {
  const op = contract.operations[id];
  for (const p of op.parameters.filter((p) => p.in === "path")) {
    if (!params[p.name]) throw new Error(`Choose ${p.name}`);
    validate(p.schema, params[p.name], p.name);
    if (/[/?#\\%]/.test(params[p.name]!))
      throw new Error("Invalid path parameter");
  }
  return op.path.replace(/\{([^}]+)\}/g, (_, k: string) =>
    encodeURIComponent(params[k]!),
  );
}

type Options = {
  params?: Record<string, string>;
  body?: unknown;
  idempotencyKey?: string;
  signal?: AbortSignal;
  anonymous?: boolean;
};
export function call<I extends OperationId>(
  id: I,
  options: Omit<Options, "body" | "params"> & {
    params?: Operations[I]["params"];
    body?: Operations[I]["request"];
  } = {},
): Promise<Operations[I]["response"]> {
  return callOperation(id, options as Options) as Promise<
    Operations[I]["response"]
  >;
}
export async function callOperation(
  id: OperationId,
  options: Options = {},
): Promise<unknown> {
  const op = contract.operations[id];
  const path = operationPath(
    id,
    (options.params ?? {}) as Record<string, string>,
  );
  const mutation = op.method !== "GET";
  // The browser transport cannot be repurposed as a PSP/operator or production client.
  if (
    op.path.includes("/production/") ||
    op.path === "/v1/billing/provider-callback" ||
    (options.anonymous && id !== "get_v1_checkout_token")
  )
    throw new Error("Unavailable browser operation");
  if (op.request) validate(op.request, options.body, "request");
  const headers: Record<string, string> = { Accept: "application/json" };
  // Deployment identity comes from the server, never a browser-selected realm.
  if (mutation) {
    headers["Content-Type"] = "application/json";
    headers["X-Azums-CSRF"] = "1";
  }
  if (
    op.parameters.some(
      (p) =>
        p.in === "header" &&
        p.name.toLowerCase() === "idempotency-key" &&
        p.required,
    )
  ) {
    if (
      !options.idempotencyKey ||
      !/^[A-Za-z0-9_-]{8,80}$/.test(options.idempotencyKey)
    )
      throw new Error("An original request identity is required");
    headers["Idempotency-Key"] = options.idempotencyKey;
  }
  let response: Response;
  try {
    response = await fetch(path, {
      method: op.method,
      headers,
      credentials: options.anonymous ? "omit" : "same-origin",
      cache: "no-store",
      redirect: "error",
      ...(mutation ? { body: JSON.stringify(options.body ?? {}) } : {}),
      ...(options.signal ? { signal: options.signal } : {}),
    });
  } catch {
    throw new ApiError(0, "transport_unavailable", undefined, mutation);
  }
  const requestId = safeRequestId(response.headers.get("x-request-id"));
  let payload: unknown;
  try {
    payload = await response.json();
  } catch {
    throw new ApiError(
      response.status,
      "invalid_response",
      requestId,
      mutation,
    );
  }
  if (!response.ok) {
    const problem = z
      .object({
        code: z.string().regex(/^[a-zA-Z0-9_-]{1,80}$/),
        request_id: z.string().optional(),
      })
      .safeParse(payload);
    throw new ApiError(
      response.status,
      problem.success ? problem.data.code : "request_failed",
      requestId ??
        (problem.success ? safeRequestId(problem.data.request_id) : undefined),
      mutation && response.status >= 500,
      response.headers.get("retry-after"),
    );
  }
  try {
    const schema = op.responses[String(response.status)];
    if (schema) validate(schema, payload, "response");
  } catch {
    throw new ApiError(
      response.status,
      "contract_mismatch",
      requestId,
      mutation,
    );
  }
  return payload;
}

// These exact handler-backed decoders fill the OpenAPI Envelope-only auth gap.
export const organizationSchema = z.object({
  id: z.string().uuid(),
  name: z.string(),
  status: z.string(),
  role: z.string(),
  permissions: z.array(z.string()),
  environment: z.enum(["sandbox", "staging", "production"]),
  production_enabled: z.literal(false),
});
export const sessionSchema = z.object({
  request_id: z.string(),
  user: z.object({
    id: z.string().uuid(),
    email: z.string(),
    display_name: z.string(),
    email_verified: z.boolean(),
    email_verification_mode: z.enum(["local_fixture", "smtp"]).optional(),
    mfa_enabled: z.boolean(),
    mfa_verified: z.boolean(),
  }),
  organizations: z.array(organizationSchema),
  production_enabled: z.literal(false),
});
export type Session = z.infer<typeof sessionSchema>;
export type Organization = z.infer<typeof organizationSchema>;
export async function getSession(signal?: AbortSignal): Promise<Session> {
  const value = await call("get_v1_auth_me", signal ? { signal } : {});
  const parsed = sessionSchema.safeParse(value);
  if (!parsed.success)
    throw new ApiError(200, "session_contract_mismatch", undefined, false);
  return parsed.data;
}
