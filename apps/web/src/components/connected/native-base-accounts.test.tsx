import { readFileSync } from "node:fs";
import { webcrypto } from "node:crypto";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { PendingRequests } from "@/api/pending";
import { NativeBaseAccounts } from "./native-base-accounts";
const ctx = vi.hoisted(() => ({
  org: "11111111-1111-4111-8111-111111111111",
  permissions: ["payouts:read"] as string[],
  pending: undefined as unknown,
}));
vi.mock("./session", () => ({
  useSession: () => ({
    org: { id: ctx.org, environment: "staging", permissions: ctx.permissions },
    session: { user: { id: "isolated-base-user" } },
    pending: ctx.pending,
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Please check your request.</p> : null,
}));
let cache: QueryClient;
beforeEach(() => {
  ctx.org = "11111111-1111-4111-8111-111111111111";
  ctx.permissions = ["payouts:read"];
  ctx.pending = new PendingRequests();
  cache = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  vi.stubGlobal("crypto", webcrypto);
});
afterEach(() => {
  cleanup();
  cache.clear();
  vi.unstubAllGlobals();
});
function show() {
  return render(
    <QueryClientProvider client={cache}>
      <NativeBaseAccounts />
    </QueryClientProvider>,
  );
}
function empty(org = ctx.org) {
  return {
    organization_id: org,
    environment: "staging",
    accounts: [],
    limit: 100,
    registration_available: false,
    execution_available: false,
    real_money_enabled: false,
  };
}
it("shows actual empty registration state without claiming active coverage or creating accounts", async () => {
  const fetch = vi
    .fn()
    .mockImplementation(() =>
      Promise.resolve(new Response(JSON.stringify(empty()))),
    );
  vi.stubGlobal("fetch", fetch);
  show();
  expect(await screen.findByText("No Base smart accounts")).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "Register existing account" }),
  ).toBeNull();
  expect(fetch).toHaveBeenCalledTimes(1);
});
it("does not request another tenant's or unreadable financial source accounts", async () => {
  const fetch = vi.fn();
  ctx.permissions = [];
  vi.stubGlobal("fetch", fetch);
  show();
  await waitFor(() => expect(fetch).not.toHaveBeenCalled());
});
it("rejects a cross-tenant account response", async () => {
  vi.stubGlobal(
    "fetch",
    vi
      .fn()
      .mockResolvedValue(
        new Response(
          JSON.stringify(empty("22222222-2222-4222-8222-222222222222")),
        ),
      ),
  );
  show();
  await screen.findByRole("alert");
  expect(screen.queryByText("No Base smart accounts")).toBeNull();
});
const file = process.env["AZUMS_NATIVE_BASE_ACCOUNTS_WIRE_FILE"];
it.skipIf(!file)(
  "renders the exact Rust USDC balance above the JavaScript integer boundary",
  async () => {
    const wire = JSON.parse(readFileSync(file!, "utf8"));
    ctx.org = wire.organization_id;
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue(new Response(JSON.stringify(wire))),
    );
    show();
    expect(await screen.findByText("9007199254.740993 USDC")).toBeTruthy();
    expect(screen.getByText(wire.accounts[0].address)).toBeTruthy();
    expect(screen.getByText(wire.accounts[0].owner_address)).toBeTruthy();
  },
);
it("retains one original registration request after a lost acknowledgment", async () => {
  ctx.permissions = [
    "payouts:read",
    "payouts:write",
    "payouts:approve",
    "wallets:read",
  ];
  const wallets = {
    environment: "staging",
    limit: 100,
    wallets: [
      {
        id: "33333333-3333-4333-8333-333333333333",
        enrollment_id: "44444444-4444-4444-8444-444444444444",
        customer_reference: "Isolated owner",
        network: "base_sepolia",
        address: "0x" + "11".repeat(20),
        state: "connected",
        credential_id: "isolated",
        ownership_verified: true,
        observation: null,
        observed_at: null,
        testnet: true,
        ledger_credit_created: false,
      },
    ],
  };
  const posts: RequestInit[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn().mockImplementation((url: string, options: RequestInit) => {
      if (options.method === "POST") {
        posts.push(options);
        return Promise.reject(Error("lost response"));
      }
      return Promise.resolve(
        new Response(
          JSON.stringify(
            url.endsWith("/wallets")
              ? wallets
              : { ...empty(), registration_available: true },
          ),
        ),
      );
    }),
  );
  show();
  await screen.findByText("No Base smart accounts");
  fireEvent.click(
    screen.getByRole("button", { name: "Register existing account" }),
  );
  await screen.findByRole("option", { name: /Isolated owner/ });
  fireEvent.change(screen.getByLabelText("Owner wallet"), {
    target: { value: wallets.wallets[0]!.id },
  });
  fireEvent.change(screen.getByLabelText("Existing account address"), {
    target: { value: "0x" + "22".repeat(20) },
  });
  fireEvent.click(screen.getByRole("button", { name: "Verify account" }));
  fireEvent.click(screen.getByRole("button", { name: "Verifying…" }));
  await waitFor(() => expect(posts).toHaveLength(1));
  await screen.findAllByRole("alert");
  fireEvent.click(screen.getByRole("button", { name: "Verify account" }));
  await waitFor(() => expect(posts).toHaveLength(2));
  expect(posts[1]!.body).toBe(posts[0]!.body);
  expect(posts[1]!.headers).toEqual(posts[0]!.headers);
  expect(String(posts[0]!.body)).not.toContain("policyId");
});
