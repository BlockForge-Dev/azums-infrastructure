import { contract, type Operation } from "@/api/contract";
import type { OperationId } from "@/api/generated";
import type { Organization } from "@/api/client";

export type ModuleName =
  | "overview"
  | "wallets"
  | "collections"
  | "checkout"
  | "payouts"
  | "treasury"
  | "gas"
  | "cross-chain"
  | "compliance"
  | "outcomes"
  | "recovery"
  | "billing"
  | "developers"
  | "team"
  | "support";
export const modules: Record<
  ModuleName,
  {
    title: string;
    group: string;
    description: string;
    prefixes: string[];
    primary: string;
    unavailable?: string;
  }
> = {
  overview: {
    title: "Overview",
    group: "Workspace",
    description: "Your organization’s operations, directly from Azums.",
    prefixes: ["developer/overview"],
    primary: "developer/overview",
    unavailable:
      "Portfolio balances and USD valuations are unavailable. Activity below is fixture evidence.",
  },
  wallets: {
    title: "Wallets",
    group: "Workspace",
    description:
      "Customer-controlled wallet provisioning and signer connections.",
    prefixes: ["wallets", "signers", "registry"],
    primary: "wallets",
    unavailable:
      "Real receiving addresses and wallet balances are unavailable. Provisioned fixture wallets cannot receive funds.",
  },
  treasury: {
    title: "Treasury",
    group: "Workspace",
    description:
      "Registered accounts, manual sweep rules and approval proposals.",
    prefixes: ["treasury", "financial"],
    primary: "treasury",
    unavailable:
      "Manual sweep only. Azums does not acquire customer signing authority.",
  },
  collections: {
    title: "Collections",
    group: "Payments",
    description:
      "Deposit registrations, retained movements and unmatched payments.",
    prefixes: [
      "collections",
      "deposit-destinations",
      "solana-indexer",
      "base-indexer",
    ],
    primary: "collections",
  },
  checkout: {
    title: "Checkout",
    group: "Payments",
    description: "Merchant settings and asset-specific payment orders.",
    prefixes: ["payment-orders", "checkout"],
    primary: "payment-orders",
    unavailable:
      "Checkout links display backend fixture status. Real payment destinations, QR codes and wallet connections remain unavailable.",
  },
  payouts: {
    title: "Payouts",
    group: "Payments",
    description:
      "Outgoing payment intents, approvals and independent batch items.",
    prefixes: ["payouts", "payout-batches"],
    primary: "payouts",
    unavailable:
      "Only fixture recipients are supported. Approval and external signing are distinct steps; unknown outcomes retain their original attempts.",
  },
  "cross-chain": {
    title: "Cross-chain",
    group: "Payments",
    description:
      "USDC intents with separate source, attestation and destination evidence.",
    prefixes: ["crosschain-intents"],
    primary: "crosschain-intents",
    unavailable:
      "CCTP supports USDC only. Solana USDT is not a CCTP asset. Native execution remains disabled.",
  },
  gas: {
    title: "Gas sponsorship",
    group: "Controls",
    description: "Native fee policies, reservations, requests and exact usage.",
    prefixes: ["solana-sponsorship", "base-sponsorship"],
    primary: "solana-sponsorship/policies",
    unavailable:
      "Solana limits use lamports; Base limits use wei. These are native daily budgets, not monthly USD allowances.",
  },
  compliance: {
    title: "Compliance",
    group: "Controls",
    description:
      "Tenant risk decisions, independent review and KYB fixture submissions.",
    prefixes: ["risk", "onboarding"],
    primary: "risk/cases",
    unavailable:
      "Fixture review does not certify real sanctions screening or permit bypassing blocked decisions.",
  },
  outcomes: {
    title: "Verified outcomes",
    group: "Controls",
    description:
      "Obligations, allocations, business acknowledgements and evidence receipts.",
    prefixes: ["obligations", "evidence"],
    primary: "obligations",
    unavailable:
      "Chain evidence, matching, ledger credit and business fulfillment are separate facts.",
  },
  recovery: {
    title: "Recovery",
    group: "Controls",
    description:
      "Investigate the original operation with revision-controlled recovery cases.",
    prefixes: ["recovery"],
    primary: "recovery/cases",
    unavailable:
      "Resolving a case does not settle a payment. Wallet key recovery and guardians are unavailable.",
  },
  billing: {
    title: "Billing",
    group: "Organization",
    description:
      "Subscriptions, canonical usage, invoices, disputes and collection attempts.",
    prefixes: ["billing"],
    primary: "billing/invoices",
    unavailable:
      "Billing uses USD minor units. Only the backend provider callback can establish collection evidence; a browser cannot mark an invoice paid.",
  },
  developers: {
    title: "Developers",
    group: "Organization",
    description:
      "API credentials, webhook deliveries and original transaction diagnostics.",
    prefixes: ["keys", "webhooks", "developer"],
    primary: "keys",
    unavailable:
      "Webhook receivers are local fixtures. Arbitrary webhook URLs and a send-test endpoint are unavailable.",
  },
  team: {
    title: "Team & organization",
    group: "Organization",
    description: "Current membership, invitations and tenant audit events.",
    prefixes: ["members", "invitations", "audit"],
    primary: "members",
  },
  support: {
    title: "Support",
    group: "Organization",
    description:
      "Tenant support requests, administrative notes and consent-bound exports.",
    prefixes: ["support"],
    primary: "support/requests",
    unavailable:
      "This is tenant support. Platform staff administration, impersonation and cross-tenant access are not available.",
  },
};
export const tenantRoot = "/v1/organizations/{org}/";
export function operationsFor(name: ModuleName): [OperationId, Operation][] {
  return (
    Object.entries(contract.operations) as [OperationId, Operation][]
  ).filter(
    ([, op]) =>
      op.path.startsWith(tenantRoot) &&
      modules[name].prefixes.some(
        (p) =>
          op.path.slice(tenantRoot.length) === p ||
          op.path.slice(tenantRoot.length).startsWith(p + "/"),
      ),
  );
}
export function primaryOperation(name: ModuleName): OperationId {
  const found = operationsFor(name).find(
    ([, op]) =>
      op.method === "GET" && op.path === tenantRoot + modules[name].primary,
  );
  if (!found) throw new Error("Missing contracted module operation");
  return found[0];
}
export function permissionFor(op: Operation): string {
  const resource = op.path.slice(tenantRoot.length).split("/")[0]!;
  const group =
    (
      {
        "payment-orders": "orders",
        checkout: "orders",
        "deposit-destinations": "destinations",
        "solana-indexer": "solana",
        "base-indexer": "base",
        "payout-batches": "payouts",
        "crosschain-intents": "payouts",
        treasury: "payouts",
        financial: "payouts",
        "solana-sponsorship": "payouts",
        "base-sponsorship": "payouts",
        risk: "payouts",
        obligations: "outcomes",
        evidence: "outcomes",
        recovery: "outcomes",
        onboarding: "organization",
        registry: "organization",
        developer: "organization",
        invitations: "members",
      } as Record<string, string>
    )[resource] ?? resource;
  if (/\/(approve|mint-approve)$/.test(op.path)) return "payouts:approve";
  return group + ":" + (op.method === "GET" ? "read" : "write");
}
export function canUse(op: Operation, org: Organization): boolean {
  if (org.status !== "active" || !org.permissions.includes("organization:read"))
    return false;
  const resource = op.path.slice(tenantRoot.length).split("/")[0];
  if (op.method !== "GET") {
    if (
      [
        "treasury",
        "financial",
        "solana-sponsorship",
        "base-sponsorship",
      ].includes(resource!)
    )
      return ["owner", "admin"].includes(org.role);
    if (resource === "risk")
      return op.path.endsWith("/review")
        ? ["owner", "admin", "approver"].includes(org.role)
        : op.path.endsWith("/control")
          ? ["owner", "admin"].includes(org.role)
          : org.permissions.includes("payouts:write");
    if (resource === "onboarding")
      return (
        ["owner", "admin"].includes(org.role) ||
        (op.path.endsWith("/plan") && org.role === "finance")
      );
    if (resource === "support" && op.path.includes("/grants"))
      return ["owner", "admin"].includes(org.role);
    if (resource === "registry")
      return (
        org.permissions.includes("organization:read") &&
        (!op.path.endsWith("/source-checks") ||
          org.permissions.includes("jobs:write"))
      );
  }
  return org.permissions.includes(permissionFor(op));
}
