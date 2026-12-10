import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { webcrypto } from "node:crypto";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { PendingRequests } from "@/api/pending";
import { NativeCrossChainCreate } from "./native-cross-chain-create";

const context = vi.hoisted(() => ({ pending: null as PendingRequests | null }));
const org = "11111111-1111-4111-8111-111111111111";
const source = "22222222-2222-4222-8222-222222222222";
const destination = "33333333-3333-4333-8333-333333333333";
vi.mock("./session", () => ({
  useSession: () => ({
    org: {
      id: org,
      environment: "staging",
      permissions: ["wallets:read", "payouts:write"],
    },
    session: { user: { id: "isolated-user" } },
    pending: context.pending,
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Check your request.</p> : null,
}));
let client: QueryClient;
beforeEach(() => {
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  context.pending = new PendingRequests();
  vi.stubGlobal("crypto", webcrypto);
});
afterEach(() => {
  cleanup();
  client.clear();
  vi.unstubAllGlobals();
});
function wallets() {
  return {
    environment: "staging",
    limit: 100,
    wallets: [
      {
        id: source,
        network: "solana_devnet",
        address: "isolated-source-address",
      },
      {
        id: destination,
        network: "base_sepolia",
        address: "isolated-destination-address",
      },
    ].map((wallet) => ({
      ...wallet,
      enrollment_id: org,
      customer_reference: wallet.network,
      state: "connected",
      credential_id: "isolated-public-credential",
      ownership_verified: true,
      observation: null,
      observed_at: null,
      testnet: true,
      ledger_credit_created: false,
    })),
  };
}
const accepted = () => ({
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
  creation_available: true,
  execution_available: false,
  real_money_enabled: false,
});
function show(refresh = vi.fn().mockResolvedValue(undefined)) {
  render(
    <QueryClientProvider client={client}>
      <NativeCrossChainCreate refresh={refresh} />
    </QueryClientProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Prepare transfer" }));
  return refresh;
}
async function fill(acknowledge = true) {
  await screen.findByRole("option", { name: /solana_devnet/ });
  for (const [label, value] of [
    ["Source wallet", source],
    ["Destination wallet", destination],
    ["Reference", "isolated-reference"],
    ["Source USDC token account", "isolated-token-account"],
    ["USDC amount", "1.000001"],
    ["Maximum protocol fee (USDC)", "0.000100"],
    ["Network fee budget (SOL)", "0.000010000"],
    ["Event account rent budget (SOL)", "0.003000000"],
    ["Destination fee budget (ETH)", "0.000001000000000000"],
  ])
    fireEvent.change(screen.getByLabelText(label!), { target: { value } });
  if (acknowledge) fireEvent.click(screen.getByRole("checkbox"));
  return screen
    .getByRole("button", { name: "Prepare original transfer" })
    .closest("form")!;
}
it("retains exact six/nine/eighteen decimal intent and one request identity after a lost response", async () => {
  const attempts: RequestInit[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, options?: RequestInit) => {
      if (url.endsWith("/wallets"))
        return new Response(JSON.stringify(wallets()));
      attempts.push(options!);
      if (attempts.length === 1) throw new TypeError("isolated lost response");
      return new Response(JSON.stringify(accepted()));
    }),
  );
  const refresh = show(),
    form = await fill();
  fireEvent.submit(form);
  await screen.findByRole("alert");
  expect(screen.getByLabelText("USDC amount")).toHaveProperty(
    "value",
    "1.000001",
  );
  fireEvent.submit(form);
  await waitFor(() => expect(refresh).toHaveBeenCalledTimes(1));
  expect(attempts).toHaveLength(2);
  expect(attempts[0]!.body).toBe(attempts[1]!.body);
  expect(new Headers(attempts[0]!.headers).get("Idempotency-Key")).toBe(
    new Headers(attempts[1]!.headers).get("Idempotency-Key"),
  );
  expect(JSON.parse(String(attempts[0]!.body))).toMatchObject({
    amount_raw: "1000001",
    max_protocol_fee_raw: "100",
    source_network_fee_budget_lamports: 10000,
    source_event_rent_budget_lamports: 3000000,
    destination_fee_budget_wei: "1000000000000",
    destination_fee_risk_acknowledged: true,
  });
});
it("rejects missing destination consent without starting financial admission", async () => {
  const fetch = vi.fn(async () => new Response(JSON.stringify(wallets())));
  vi.stubGlobal("fetch", fetch);
  show();
  fireEvent.submit(await fill(false));
  await screen.findByRole("alert");
  expect(fetch).toHaveBeenCalledTimes(1);
});
it("suppresses concurrent submissions while the original admission is pending", async () => {
  let release!: () => void;
  const wait = new Promise<void>((resolve) => {
    release = resolve;
  });
  const fetch = vi.fn(async (url: string) => {
    if (url.endsWith("/wallets"))
      return new Response(JSON.stringify(wallets()));
    await wait;
    return new Response(JSON.stringify(accepted()));
  });
  vi.stubGlobal("fetch", fetch);
  const refresh = show(),
    form = await fill();
  fireEvent.submit(form);
  fireEvent.submit(form);
  await waitFor(() => expect(fetch).toHaveBeenCalledTimes(2));
  release();
  await waitFor(() => expect(refresh).toHaveBeenCalledTimes(1));
  expect(fetch).toHaveBeenCalledTimes(2);
});
