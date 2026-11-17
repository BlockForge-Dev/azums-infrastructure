import { webcrypto } from "node:crypto";
import { afterEach, expect, it, vi } from "vitest";
import { PendingRequests } from "./pending";
afterEach(() => vi.unstubAllGlobals());
it("retains the original uncertain identity across form changes and JSON field ordering", async () => {
  vi.stubGlobal("crypto", webcrypto);
  const pending = new PendingRequests();
  const first = await pending.fingerprint(
    "org-a",
    "wallet-create",
    { org: "org-a" },
    { network: "solana", customer: "customer-a" },
  );
  pending.retain(first, "original-request");
  const reordered = await pending.fingerprint(
    "org-a",
    "wallet-create",
    { org: "org-a" },
    { customer: "customer-a", network: "solana" },
  );
  expect(pending.original(reordered)).toBe("original-request");
  expect(
    pending.original(
      await pending.fingerprint(
        "org-b",
        "wallet-create",
        { org: "org-b" },
        { customer: "customer-a", network: "solana" },
      ),
    ),
  ).toBeUndefined();
});
