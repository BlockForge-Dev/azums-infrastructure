import { z } from "zod";
import type { ProviderOperations } from "./provider-generated";

export const integrationsSchema: z.ZodType<
  ProviderOperations["get_v1_internal_integrations"]["response"]
> = z.object({
  environment: z.enum(["local", "sandbox", "staging", "production"]),
  generated_at_epoch: z.number().int().nonnegative().safe(),
  real_money_enabled: z.literal(false),
  providers: z.array(
    z.object({
      id: z.enum(["alchemy", "turnkey", "paystack", "anchain"]),
      configured: z.boolean(),
      mode: z.enum(["test", "read_only_intelligence"]),
      connection: z.enum(["not_checked", "connected", "unavailable"]),
      checked_at_epoch: z.number().int().nonnegative().safe().nullable(),
      detail: z.string(),
      networks: z.array(
        z.enum([
          "solana_devnet",
          "base_sepolia",
          "solana_mainnet",
          "ethereum_mainnet",
        ]),
      ),
      production_approved: z.literal(false),
    }),
  ),
  modules: z.array(
    z.object({
      id: z.string(),
      title: z.string(),
      status: z.enum(["available", "limited", "unavailable"]),
      detail: z.string(),
      href: z.string().regex(/^\/app(\/[-a-z]+)?$/),
    }),
  ),
});
export type Integrations = z.infer<typeof integrationsSchema>;

export async function customerIntegrations(org: string, signal?: AbortSignal) {
  z.string().uuid().parse(org);
  const response = await fetch(`/v1/organizations/${org}/integrations`, {
    credentials: "same-origin",
    cache: "no-store",
    redirect: "error",
    headers: { Accept: "application/json" },
    ...(signal ? { signal } : {}),
  });
  if (!response.ok)
    throw Error(
      response.status === 401 || response.status === 403
        ? "Workspace authorization is required to view connections."
        : "Connections could not be loaded. Retry to check availability.",
    );
  return integrationsSchema.parse(await response.json());
}
