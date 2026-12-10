import { readFileSync } from "node:fs";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { NativeCompliance } from "./native-compliance";
import { PendingRequests } from "@/api/pending";
import { webcrypto } from "node:crypto";
const context = vi.hoisted(() => ({
  org: "11111111-1111-4111-8111-111111111111",
  permissions: ["outcomes:read"] as string[],
  pending: undefined as unknown,
}));
vi.mock("./session", () => ({
  useSession: () => ({
    org: {
      id: context.org,
      environment: "staging",
      permissions: context.permissions,
    },
    session: { user: { id: "isolated-user" } },
    pending: context.pending,
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Please check your request.</p> : null,
}));
vi.mock("@/api/native-wallets", () => ({
  walletList: {},
  nativeWalletApi: vi.fn().mockResolvedValue({ wallets: [] }),
}));
vi.mock("./service-guide", () => ({ ServiceGuide: () => null }));
let client: QueryClient;
beforeEach(() => {
  context.org = "11111111-1111-4111-8111-111111111111";
  context.permissions = ["outcomes:read"];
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
      <NativeCompliance />
    </QueryClientProvider>,
  );
}
function empty(org = context.org) {
  return {
    organization_id: org,
    environment: "staging",
    cases: [],
    limit: 100,
    provider: "anchain_data",
    supported_financial_screening_networks: [],
    financial_clearance: false,
    sanctions_clearance: false,
    manual_hold_release_is_provider_clearance: false,
    real_money_enabled: false,
  };
}
it("shows genuine empty records without inventing provider clearance or reviewer powers", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(new Response(JSON.stringify(empty())));
  vi.stubGlobal("fetch", fetch);
  show();
  await screen.findByText("No review cases");
  expect(screen.getByText("Not connected")).toBeTruthy();
  expect(
    screen.queryByRole("button", { name: /place review hold/i }),
  ).toBeNull();
  expect(fetch).toHaveBeenCalledTimes(1);
});
it("rejects a foreign workspace response without rendering its case list", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(
      new Response(
        JSON.stringify(empty("22222222-2222-4222-8222-222222222222")),
      ),
    );
  vi.stubGlobal("fetch", fetch);
  show();
  await screen.findByRole("alert");
  expect(screen.queryByText("No review cases")).toBeNull();
  expect(fetch).toHaveBeenCalledTimes(1);
});
const evidence = process.env["AZUMS_NATIVE_COMPLIANCE_WIRE_FILE"];
describe.skipIf(!evidence)("actual Rust compliance responses", () => {
  it("retains the original release key after a lost response and never retries the mutation automatically", async () => {
    const wire = JSON.parse(readFileSync(evidence!, "utf8"));
    context.org = wire.held.organization_id;
    context.permissions = [
      "outcomes:read",
      "outcomes:write",
      "payouts:approve",
    ];
    const mutations: RequestInit[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (_url: string, init: RequestInit) => {
        if (init.method === "POST") {
          mutations.push(init);
          if (mutations.length === 1) throw Error("lost response");
          return new Response(JSON.stringify(wire.released));
        }
        return new Response(JSON.stringify(wire.held));
      }),
    );
    show();
    await screen.findByText("Under review");
    fireEvent.click(screen.getByRole("button", { name: "Review" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Review reason" }), {
      target: {
        value: "Reviewed original evidence; release this manual hold only.",
      },
    });
    fireEvent.click(screen.getByRole("checkbox"));
    fireEvent.click(
      screen.getByRole("button", { name: "Save reviewed decision" }),
    );
    await waitFor(() => expect(mutations).toHaveLength(1));
    await waitFor(() =>
      expect(
        screen
          .getByRole("button", { name: "Save reviewed decision" })
          .hasAttribute("disabled"),
      ).toBe(false),
    );
    expect(screen.getAllByRole("alert").length).toBeGreaterThan(0);
    fireEvent.click(
      screen.getByRole("button", { name: "Save reviewed decision" }),
    );
    await waitFor(() => expect(mutations).toHaveLength(2));
    expect(mutations[0]?.body).toEqual(mutations[1]?.body);
    expect(
      (mutations[0]?.headers as Record<string, string>)["Idempotency-Key"],
    ).toMatch(/^[a-f0-9-]{36}$/);
    expect(
      (mutations[0]?.headers as Record<string, string>)["Idempotency-Key"],
    ).toEqual(
      (mutations[1]?.headers as Record<string, string>)["Idempotency-Key"],
    );
  }, 15000);
});
