import { describe, expect, it } from "vitest";
import { canUse, operationsFor } from "./modules";
import { contract } from "@/api/contract";
import type { Organization } from "@/api/client";
const auditor: Organization = {
  id: "11111111-1111-4111-8111-111111111111",
  name: "Audit tenant",
  status: "active",
  environment: "sandbox",
  role: "auditor",
  production_enabled: false,
  permissions: [
    "organization:read",
    "wallets:read",
    "payouts:read",
    "billing:read",
  ],
};
describe("presentation permission filtering remains bounded by Rust", () => {
  it("keeps auditor wallet data read-only", () => {
    const ops = operationsFor("wallets");
    expect(
      canUse(
        ops.find(
          ([, o]) => o.path.endsWith("/wallets") && o.method === "GET",
        )![1],
        auditor,
      ),
    ).toBe(true);
    expect(
      canUse(
        ops.find(
          ([, o]) => o.path.endsWith("/wallets") && o.method === "POST",
        )![1],
        auditor,
      ),
    ).toBe(false);
  });
  it("does not confuse finance with treasury administration", () => {
    const finance = {
      ...auditor,
      role: "finance",
      permissions: [...auditor.permissions, "billing:write"],
    };
    expect(
      canUse(
        operationsFor("treasury").find(([, o]) => o.method === "POST")![1],
        finance,
      ),
    ).toBe(false);
  });
  it("has no browser callback, production activation or staff module action", () => {
    for (const name of [
      "wallets",
      "collections",
      "checkout",
      "payouts",
      "treasury",
      "gas",
      "cross-chain",
      "compliance",
      "outcomes",
      "recovery",
      "billing",
      "developers",
      "team",
      "support",
    ] as const)
      for (const [, op] of operationsFor(name)) {
        expect(op.path).toContain("/v1/organizations/{org}/");
        expect(op.path).not.toContain("/production/");
        expect(op.path).not.toContain("provider-callback");
      }
  });
  it("does not enable suspended organizations", () =>
    expect(
      canUse(contract.operations["get_v1_organizations_org_wallets"], {
        ...auditor,
        status: "suspended",
      }),
    ).toBe(false));
});
