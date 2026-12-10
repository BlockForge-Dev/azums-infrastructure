import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { webcrypto } from "node:crypto";
import { readFileSync } from "node:fs";
import { NativeGas } from "./native-gas";
import { PendingRequests } from "@/api/pending";
const context = vi.hoisted(() => ({
  org: "11111111-1111-4111-8111-111111111111",
  permissions: ["payouts:read"] as string[],
  pending: undefined as unknown,
}));
vi.mock("./session", () => ({
  useSession: () => ({
    org: {
      id: context.org,
      environment: "staging",
      permissions: context.permissions,
    },
    session: { user: { id: "isolated-gas-user" } },
    pending: context.pending,
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Please check your request.</p> : null,
}));
let client: QueryClient;
beforeEach(() => {
  context.org = "11111111-1111-4111-8111-111111111111";
  context.permissions = ["payouts:read"];
  context.pending = new PendingRequests();
  client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  vi.stubGlobal("crypto", webcrypto);
});
afterEach(() => {
  cleanup();
  client.clear();
  vi.unstubAllGlobals();
});
function show() {
  return render(
    <QueryClientProvider client={client}>
      <NativeGas />
    </QueryClientProvider>,
  );
}
function empty(org = context.org) {
  return {
    organization_id: org,
    environment: "staging",
    network: "solana_devnet",
    allocation: null,
    policy: null,
    reservations: [],
    limit: 100,
    customer_signature_required: true,
    customer_collection_authorized: false,
    dispatch_enabled: false,
    real_money_enabled: false,
    base_paymaster_connected: false,
  };
}
it("shows one genuine empty state without inventing a company budget or Base paymaster", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(new Response(JSON.stringify(empty())));
  vi.stubGlobal("fetch", fetch);
  show();
  expect(await screen.findAllByText("No sponsored transfers yet")).toHaveLength(
    1,
  );
  expect(screen.getByText("Base paymaster: not connected.")).toBeTruthy();
  expect(
    screen.getByRole<HTMLButtonElement>("button", { name: /review policy/i })
      .disabled,
  ).toBe(true);
  expect(fetch).toHaveBeenCalledTimes(1);
});
it("does not render a different organization's fee records", async () => {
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
  expect(screen.queryByText("No sponsored transfers yet")).toBeNull();
});
it("does not request fee records without the read scope", async () => {
  context.permissions = [];
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  show();
  await waitFor(() => expect(fetch).not.toHaveBeenCalled());
});
const evidence = process.env["AZUMS_NATIVE_FINANCIAL_WIRE_FILE"];
it.skipIf(!evidence)(
  "uses actual Rust fee records and retains the original opt-in key after a lost reply",
  async () => {
    const wire = JSON.parse(readFileSync(evidence!, "utf8"))[
      "get_v1_organizations_org_native_gas"
    ];
    context.org = wire.organization_id;
    context.permissions = ["payouts:read", "payouts:write", "payouts:approve"];
    const posts: RequestInit[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn().mockImplementation((_url: string, options: RequestInit) => {
        if (options.method === "POST") {
          posts.push(options);
          return Promise.reject(new Error("lost acknowledgment"));
        }
        return Promise.resolve(new Response(JSON.stringify(wire)));
      }),
    );
    show();
    await waitFor(() =>
      expect(
        screen.getByRole<HTMLButtonElement>("button", {
          name: /review policy/i,
        }).disabled,
      ).toBe(false),
    );
    fireEvent.click(screen.getByRole("button", { name: /review policy/i }));
    fireEvent.click(screen.getByLabelText(/I approve these limits/));
    fireEvent.click(screen.getByRole("button", { name: "Save policy" }));
    await screen.findByRole("alert");
    expect(posts).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Save policy" }));
    await waitFor(() => expect(posts).toHaveLength(2));
    expect(posts[1]!.body).toBe(posts[0]!.body);
    expect(
      (posts[1]!.headers as Record<string, string>)["Idempotency-Key"],
    ).toBe((posts[0]!.headers as Record<string, string>)["Idempotency-Key"]);
    expect(posts[0]!.body).not.toContain("signature");
  },
);
