import { webcrypto } from "node:crypto";
import { readFileSync } from "node:fs";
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
import { NativeBaseSponsorship } from "./native-base-sponsorship";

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
    session: { user: { id: "isolated-base-sponsorship-user" } },
    pending: context.pending,
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Please check your request.</p> : null,
}));
vi.mock("@tanstack/react-router", () => ({
  Link: ({ children }: { children: React.ReactNode }) => (
    <span>{children}</span>
  ),
}));
let cache: QueryClient;
beforeEach(() => {
  context.org = "11111111-1111-4111-8111-111111111111";
  context.permissions = ["payouts:read"];
  context.pending = new PendingRequests();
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
      <NativeBaseSponsorship />
    </QueryClientProvider>,
  );
}
function empty(org = context.org) {
  return {
    organization_id: org,
    environment: "staging",
    network: "base_sepolia",
    allocation: null,
    policy: null,
    requests: [],
    limit: 100,
    preparation_available: false,
    execution_available: false,
    customer_signature_required: true,
    customer_collection_authorized: false,
    real_money_enabled: false,
  };
}
function accounts() {
  return {
    organization_id: context.org,
    environment: "staging",
    accounts: [],
    limit: 100,
    registration_available: false,
    execution_available: false,
    real_money_enabled: false,
  };
}
function respond(gas: unknown) {
  return vi
    .fn()
    .mockImplementation((url: string) =>
      Promise.resolve(
        new Response(
          JSON.stringify(url.endsWith("base-accounts") ? accounts() : gas),
        ),
      ),
    );
}
it("shows unconfigured gas honestly without preparing a payout or inventing an allocation", async () => {
  const fetch = respond(empty());
  vi.stubGlobal("fetch", fetch);
  show();
  expect(
    await screen.findByText(/Base sponsorship is not connected/),
  ).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: "Prepare sponsored payout" }),
  ).toBeNull();
  expect(screen.queryByRole("button", { name: "Base gas policy" })).toBeNull();
  expect(fetch).toHaveBeenCalledTimes(2);
});
it("rejects a foreign tenant gas response and never renders its journal", async () => {
  vi.stubGlobal(
    "fetch",
    respond(empty("22222222-2222-4222-8222-222222222222")),
  );
  show();
  await screen.findByRole("alert");
  expect(
    screen.queryByText("Your sponsorship requests will appear here."),
  ).toBeNull();
});
it("does not request financial records without read permission", async () => {
  context.permissions = [];
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  show();
  await waitFor(() => expect(fetch).not.toHaveBeenCalled());
});
it("retains an exact ETH policy and its original identity after a lost response and duplicate clicks", async () => {
  context.permissions = [
    "payouts:read",
    "payouts:write",
    "payouts:approve",
    "wallets:read",
  ];
  const posts: RequestInit[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn().mockImplementation((url: string, options: RequestInit) => {
      if (options.method === "POST") {
        posts.push(options);
        return Promise.reject(new Error("lost response"));
      }
      return Promise.resolve(
        new Response(
          JSON.stringify(url.endsWith("base-accounts") ? accounts() : empty()),
        ),
      );
    }),
  );
  show();
  await screen.findByText(/Base sponsorship is not connected/);
  fireEvent.click(screen.getByRole("button", { name: "Base gas policy" }));
  fireEvent.change(screen.getByLabelText("Daily prefund (ETH)"), {
    target: { value: "0.009007199254740993" },
  });
  fireEvent.change(screen.getByLabelText("Per-payout prefund (ETH)"), {
    target: { value: "0.0000008" },
  });
  fireEvent.change(screen.getByLabelText("Quote requests per day"), {
    target: { value: "2" },
  });
  fireEvent.click(screen.getByLabelText(/I approve these exact/));
  const button = screen.getByRole("button", { name: "Save Base policy" });
  fireEvent.click(button);
  fireEvent.click(button);
  await screen.findByRole("alert");
  expect(posts).toHaveLength(1);
  expect(JSON.parse(posts[0]!.body as string)).toMatchObject({
    daily_limit_wei: "9007199254740993",
    per_operation_limit_wei: "800000000000",
    enabled: false,
  });
  fireEvent.click(screen.getByRole("button", { name: "Save Base policy" }));
  await waitFor(() => expect(posts).toHaveLength(2));
  expect(posts[1]!.body).toBe(posts[0]!.body);
  expect((posts[1]!.headers as Record<string, string>)["Idempotency-Key"]).toBe(
    (posts[0]!.headers as Record<string, string>)["Idempotency-Key"],
  );
  expect(posts.every((p) => !String(p.body).includes("signature"))).toBe(true);
});
const evidence = process.env["AZUMS_NATIVE_BASE_SPONSORSHIP_WIRE_FILE"];
it.skipIf(!evidence)(
  "renders the actual Rust original quote without automatically signing or submitting it",
  async () => {
    const wire = JSON.parse(readFileSync(evidence!, "utf8")).response;
    context.org = wire.organization_id;
    const fetch = respond(wire);
    vi.stubGlobal("fetch", fetch);
    show();
    expect(
      await screen.findByText(wire.requests[0].merchant_reference),
    ).toBeTruthy();
    expect(screen.getByText("awaiting signature")).toBeTruthy();
    expect(screen.getByText("Review payout")).toBeTruthy();
    expect(
      fetch.mock.calls.every(([, o]) => (o as RequestInit).method === "GET"),
    ).toBe(true);
  },
);
