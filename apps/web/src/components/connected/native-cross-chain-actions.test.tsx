import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { NativeCrossChain } from "./native-cross-chain";
import { readFileSync } from "node:fs";

const auth = vi.hoisted(() => ({
  org: "11111111-1111-4111-8111-111111111111",
  permissions: ["payouts:read", "payouts:write", "payouts:approve"],
  assertion: vi.fn(),
}));
vi.mock("./session", () => ({
  useSession: () => ({
    org: {
      id: auth.org,
      environment: "staging",
      permissions: auth.permissions,
    },
    session: { user: { id: "isolated-user" } },
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Check your request.</p> : null,
}));
vi.mock("@/api/native-wallets", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/api/native-wallets")>()),
  walletAssertion: auth.assertion,
}));
const parent = "44444444-4444-4444-8444-444444444444",
  source = "55555555-5555-4555-8555-555555555555";
let client: QueryClient;
beforeEach(() => {
  auth.org = "11111111-1111-4111-8111-111111111111";
  client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  auth.assertion.mockReset();
});

const mintFile = process.env["AZUMS_NATIVE_CCTP_MINT_WIRE_FILE"];
it.skipIf(!mintFile)(
  "reviews and approves the actual Rust mint net amount without submitting it",
  async () => {
    const wire = JSON.parse(readFileSync(mintFile!, "utf8"));
    auth.org = wire.parent.organization_id;
    const workflow = wire.parent.workflows[0];
    let signed = false;
    const proof = {
      credentialId: wire.request.credential_id,
      authenticatorData: "isolated",
      clientDataJson: "isolated",
      signature: "isolated",
    };
    auth.assertion.mockResolvedValue(proof);
    const fetch = vi.fn(async (url: string, options?: RequestInit) => {
      if (url.endsWith("/destination/signing-request"))
        return new Response(JSON.stringify(wire.request));
      if (options?.method === "POST") signed = true;
      return new Response(JSON.stringify(signed ? wire.signed : wire.parent));
    });
    vi.stubGlobal("fetch", fetch);
    render(
      <QueryClientProvider client={client}>
        <NativeCrossChain />
      </QueryClientProvider>,
    );
    fireEvent.click(
      await screen.findByRole("button", { name: workflow.merchant_reference }),
    );
    const dialog = screen.getByRole("dialog");
    expect(dialog.textContent).toContain("0.999990 USDC");
    expect(dialog.textContent).toContain("Awaiting destination completion");
    fireEvent.click(
      screen.getByRole("button", {
        name: "Approve original mint with passkey",
      }),
    );
    await waitFor(() =>
      expect(auth.assertion).toHaveBeenCalledWith(
        wire.request.original_body,
        wire.request.credential_id,
        wire.request.rp_id,
      ),
    );
    await waitFor(() =>
      expect(
        fetch.mock.calls.filter((c) => c[1]?.method === "POST"),
      ).toHaveLength(1),
    );
    const post = fetch.mock.calls.find((c) => c[1]?.method === "POST")!;
    expect(post[0]).toContain(`/cross-chain/${workflow.id}/destination/sign`);
    expect(JSON.parse(String(post[1]?.body))).toEqual(proof);
    expect(fetch.mock.calls.some((c) => c[0].endsWith("dispatch"))).toBe(false);
  },
);
it.skipIf(!mintFile)(
  "rejects a mint approval whose net amount was replaced by the gross amount",
  async () => {
    const wire = JSON.parse(readFileSync(mintFile!, "utf8"));
    auth.org = wire.parent.organization_id;
    const changed = structuredClone(wire.request);
    changed.intent.amount_raw = wire.parent.workflows[0].amount_raw;
    vi.stubGlobal(
      "fetch",
      vi.fn(
        async (url: string) =>
          new Response(
            JSON.stringify(
              url.endsWith("signing-request") ? changed : wire.parent,
            ),
          ),
      ),
    );
    render(
      <QueryClientProvider client={client}>
        <NativeCrossChain />
      </QueryClientProvider>,
    );
    fireEvent.click(
      await screen.findByRole("button", {
        name: wire.parent.workflows[0].merchant_reference,
      }),
    );
    fireEvent.click(
      screen.getByRole("button", {
        name: "Approve original mint with passkey",
      }),
    );
    await screen.findByRole("alert");
    expect(auth.assertion).not.toHaveBeenCalled();
  },
);
afterEach(() => {
  cleanup();
  client.clear();
  vi.unstubAllGlobals();
});
function response(stage = "awaiting_source_signature") {
  return {
    organization_id: auth.org,
    environment: "staging",
    workflows: [
      {
        id: parent,
        merchant_reference: "isolated-original",
        source_wallet_id: source,
        destination_wallet_id: parent,
        source_network: "solana_devnet",
        destination_network: "base_sepolia",
        asset: "USDC",
        decimals: 6,
        amount_raw: "1000000",
        net_amount_raw: null,
        protocol_fee_raw: null,
        max_protocol_fee_raw: "100",
        attestation_status:
          stage === "attestation_review"
            ? "review"
            : stage === "awaiting_attestation"
              ? "pending"
              : stage === "awaiting_destination"
                ? "verified"
                : "not_recorded",
        attestation_attempts: 0,
        attested_net_amount_raw: null,
        attested_protocol_fee_raw: null,
        source_fee_held_raw: "6000000",
        destination_fee_held_raw: "1000000000000",
        fee_review: false,
        source_transfer_id: source,
        destination_transfer_id: null,
        source_transaction_id: null,
        destination_transaction_id: null,
        stage,
        created_at: "2026-11-21T00:00:00Z",
        completed_at: null,
        source_recovery_status: "not_recorded",
      },
    ],
    summary: {
      completed_net_raw: "0",
      in_transit: 0,
      needs_review: 0,
      total_count: 1,
    },
    limit: 100,
    creation_available: true,
    execution_available: false,
    real_money_enabled: false,
  };
}
async function show() {
  render(
    <QueryClientProvider client={client}>
      <NativeCrossChain />
    </QueryClientProvider>,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "isolated-original" }),
  );
}
function request(amount = "1000000") {
  return {
    id: source,
    original_body: "isolated-original-body",
    credential_id: "isolated-public-credential",
    intent: {
      network: "solana_devnet",
      amount_raw: amount,
      max_protocol_fee_raw: "100",
    },
    rp_id: "staging.getazums.com",
    requires_customer_passkey: true,
    platform_can_sign: false,
  };
}
it("reconciles an uncertain approval without asking the customer to sign again", async () => {
  const fetch = vi.fn(
    async (_url: string, _options?: RequestInit) =>
      new Response(JSON.stringify(response("source_signing_unknown"))),
  );
  vi.stubGlobal("fetch", fetch);
  await show();
  expect(
    screen.queryByRole("button", {
      name: "Approve original burn with passkey",
    }),
  ).toBeNull();
  fireEvent.click(
    screen.getByRole("button", { name: "Check original approval" }),
  );
  await waitFor(() =>
    expect(
      fetch.mock.calls.some((c) =>
        c[0].endsWith(`/cross-chain/${parent}/source/signing-reconcile`),
      ),
    ).toBe(true),
  );
  expect(auth.assertion).not.toHaveBeenCalled();
});
it("rejects a signing request that differs from the reviewed parent before invoking a passkey", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(
      async (url: string) =>
        new Response(
          JSON.stringify(
            url.endsWith("signing-request") ? request("999999") : response(),
          ),
        ),
    ),
  );
  await show();
  fireEvent.click(
    screen.getByRole("button", { name: "Approve original burn with passkey" }),
  );
  await screen.findByRole("alert");
  expect(auth.assertion).not.toHaveBeenCalled();
});
it("approves one original via passkey, suppresses concurrent clicks and does not automatically dispatch", async () => {
  const body = {
    credentialId: "isolated-public-credential",
    authenticatorData: "isolated",
    clientDataJson: "isolated",
    signature: "isolated",
  };
  let release!: (value: typeof body) => void,
    signed = false;
  auth.assertion.mockReturnValue(
    new Promise<typeof body>((resolve) => {
      release = resolve;
    }),
  );
  const fetch = vi.fn(async (url: string, options?: RequestInit) => {
    if (url.endsWith("signing-request"))
      return new Response(JSON.stringify(request()));
    if (options?.method === "POST") signed = true;
    return new Response(
      JSON.stringify(
        response(signed ? "source_signed" : "awaiting_source_signature"),
      ),
    );
  });
  vi.stubGlobal("fetch", fetch);
  await show();
  const button = screen.getByRole("button", {
    name: "Approve original burn with passkey",
  });
  fireEvent.click(button);
  fireEvent.click(button);
  await waitFor(() => expect(auth.assertion).toHaveBeenCalledTimes(1));
  expect(auth.assertion).toHaveBeenCalledWith(
    "isolated-original-body",
    body.credentialId,
    "staging.getazums.com",
  );
  release(body);
  await waitFor(() =>
    expect(
      fetch.mock.calls.filter((c) => c[1]?.method === "POST"),
    ).toHaveLength(1),
  );
  const post = fetch.mock.calls.find((c) => c[1]?.method === "POST")!;
  expect(post[0]).toContain(`/cross-chain/${parent}/source/sign`);
  expect(JSON.parse(String(post[1]?.body))).toEqual(body);
  expect(fetch.mock.calls.some((c) => c[0].endsWith("dispatch"))).toBe(false);
  expect(
    screen.queryByRole("button", { name: "Submit original burn" }),
  ).toBeNull();
});
