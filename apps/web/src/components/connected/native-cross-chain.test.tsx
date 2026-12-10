import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { NativeCrossChain } from "./native-cross-chain";

const context = vi.hoisted(() => ({
  org: "11111111-1111-4111-8111-111111111111",
  permissions: ["payouts:read"] as string[],
}));
vi.mock("./session", () => ({
  useSession: () => ({
    org: {
      id: context.org,
      environment: "staging",
      permissions: context.permissions,
    },
    session: { user: { id: "isolated-cctp-user" } },
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Please check your request.</p> : null,
}));
let client: QueryClient;
beforeEach(() => {
  context.org = "11111111-1111-4111-8111-111111111111";
  context.permissions = ["payouts:read"];
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
});
afterEach(() => {
  cleanup();
  client.clear();
  vi.unstubAllGlobals();
});
function show() {
  return render(
    <QueryClientProvider client={client}>
      <NativeCrossChain />
    </QueryClientProvider>,
  );
}
function empty(org = context.org) {
  return {
    organization_id: org,
    environment: "staging",
    workflows: [],
    summary: {
      completed_net_raw: "0",
      in_transit: 0,
      needs_review: 0,
      total_count: 0,
    },
    limit: 100,
    creation_available: false,
    execution_available: false,
    real_money_enabled: false,
  };
}

it("renders genuine empty records without invented transfer actions or average time", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValue(new Response(JSON.stringify(empty())));
  vi.stubGlobal("fetch", fetch);
  show();
  expect(await screen.findByText("From one network to the next")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /transfer usdc/i })).toBeNull();
  expect(screen.queryByText("Average time")).toBeNull();
  expect(fetch).toHaveBeenCalledTimes(1);
});
it("does not request financial records without the existing payout read scope", async () => {
  context.permissions = [];
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  show();
  await waitFor(() => expect(fetch).not.toHaveBeenCalled());
});
it("rejects another organization's journal response", async () => {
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
  expect(screen.queryByText("From one network to the next")).toBeNull();
});
const file = process.env["AZUMS_NATIVE_CCTP_WIRE_FILE"];
it.skipIf(!file)(
  "reviews the actual Rust cross-chain outcome as a net destination payment",
  async () => {
    const wire = JSON.parse(readFileSync(file!, "utf8"));
    context.org = wire.cross_chain.organization_id;
    context.permissions = ["payouts:read", "outcomes:read"];
    const fetch = vi.fn((input: string | URL | Request) => {
      const url = String(input);
      if (url.endsWith("/native/cross-chain"))
        return Promise.resolve(new Response(JSON.stringify(wire.cross_chain)));
      if (url.includes("/native/outcomes/cross_chain/"))
        return Promise.resolve(new Response(JSON.stringify(wire.outcome)));
      return Promise.reject(new Error("Unexpected isolated request"));
    });
    vi.stubGlobal("fetch", fetch);
    show();
    fireEvent.click(
      await screen.findByRole("button", { name: "isolated-parent" }),
    );
    fireEvent.click(
      await screen.findByRole("button", { name: "Review outcome" }),
    );
    expect(await screen.findByText("Minimum destination amount")).toBeTruthy();
    expect(await screen.findByText("0.999900 USDC")).toBeTruthy();
    expect(screen.getByText("observed complete")).toBeTruthy();
    expect(fetch).toHaveBeenCalledTimes(2);
  },
);
it.skipIf(!file)(
  "renders the actual Rust parent with exact net amounts and original recovery evidence",
  async () => {
    const wire = JSON.parse(readFileSync(file!, "utf8")).cross_chain;
    expect(wire.workflows).toHaveLength(1);
    context.org = wire.organization_id;
    const fetch = vi
      .fn()
      .mockImplementation(() =>
        Promise.resolve(new Response(JSON.stringify(wire))),
      );
    vi.stubGlobal("fetch", fetch);
    show();
    fireEvent.click(
      await screen.findByRole("button", { name: "isolated-parent" }),
    );
    const dialog = await screen.findByRole("dialog");
    expect(dialog.textContent).toContain("0.999990 USDC");
    expect(dialog.textContent).toContain("0.000010 USDC");
    expect(dialog.textContent).toContain(
      wire.workflows[0].source_transaction_id,
    );
    expect(dialog.textContent).toContain(
      wire.workflows[0].destination_transaction_id,
    );
    expect(dialog.textContent).toContain("Original burn evidence retained");
    expect(dialog.textContent).not.toContain("encrypted_hex");
    expect(fetch).toHaveBeenCalledTimes(1);
  },
);
it.skipIf(!file)(
  "clears a previously visible snapshot when the authenticated read fails",
  async () => {
    const wire = JSON.parse(readFileSync(file!, "utf8")).cross_chain;
    context.org = wire.organization_id;
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(new Response(JSON.stringify(wire)))
      .mockImplementation(() =>
        Promise.resolve(new Response("{}", { status: 403 })),
      );
    vi.stubGlobal("fetch", fetch);
    show();
    await screen.findByRole("button", { name: "isolated-parent" });
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    await screen.findByRole("alert");
    expect(
      screen.queryByRole("button", { name: "isolated-parent" }),
    ).toBeNull();
  },
);
