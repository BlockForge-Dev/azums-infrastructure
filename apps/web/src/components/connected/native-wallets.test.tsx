import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { NativeWallets } from "./native-wallets";
const state = vi.hoisted(() => ({
  admitted: false,
  lostBegin: false,
  lostCredential: false,
  failLookup: false,
  connected: false,
  calls: [] as { path: string; body: unknown; key: string | undefined }[],
  passkeys: 0,
  wallets: [] as unknown[],
}));
vi.mock("./session", () => ({
  useSession: () => ({
    org: {
      id: "22222222-2222-4222-8222-222222222222",
      environment: "staging",
      permissions: ["wallets:read", "wallets:write"],
    },
    session: { user: { id: "33333333-3333-4333-8333-333333333333" } },
    expired: vi.fn(),
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <div role="alert">Please check your request.</div> : null,
}));
vi.mock("@/api/native-wallets", async (original) => {
  const actual = await original<typeof import("@/api/native-wallets")>();
  function enrollment() {
    return {
      id: "11111111-1111-4111-8111-111111111111",
      customer_reference: "business_wallet",
      state: state.connected
        ? "awaiting_manual_approval"
        : "awaiting_credential",
      credential_id: state.connected ? "A".repeat(44) : null,
      provider_suborganization: null,
      provider_wallet: null,
      dispatch_attempts: 0,
      last_code: "isolated",
      expires_at: new Date(Date.now() + 600000).toISOString(),
      unexpired: true,
      testnet: true,
      mainnet_enabled: false,
      creation_options: state.connected
        ? null
        : {
            challenge: "A".repeat(43),
            rp: { id: "localhost", name: "Isolated test" },
            user: {
              id: "A".repeat(24),
              name: "Isolated customer",
              displayName: "Isolated customer",
            },
            pubKeyCredParams: [{ type: "public-key", alg: -7 }],
            authenticatorSelection: {
              residentKey: "required",
              userVerification: "required",
            },
            attestation: "none",
            timeout: 60000,
          },
    };
  }
  return {
    ...actual,
    createWalletPasskey: vi.fn(async () => {
      state.passkeys++;
      return {
        credentialId: "A".repeat(44),
        clientDataJson: "B".repeat(60),
        attestationObject: "C".repeat(80),
        transports: ["AUTHENTICATOR_TRANSPORT_INTERNAL"],
      };
    }),
    nativeWalletApi: vi.fn(
      async (
        _org: string,
        path: string,
        _schema: unknown,
        body: unknown,
        key?: string,
      ) => {
        state.calls.push({ path, body, key });
        if (path === "wallets/capabilities")
          return {
            provisioning_available: false,
            manual_enrollment_available: !state.admitted,
          };
        if (path === "wallets")
          return { environment: "staging", limit: 200, wallets: state.wallets };
        if (path === "wallet-enrollments") {
          if (body === undefined)
            return {
              environment: "staging",
              limit: 20,
              enrollments: state.admitted
                ? [
                    {
                      id: "11111111-1111-4111-8111-111111111111",
                      customer_reference: "business_wallet",
                      state: state.connected
                        ? "awaiting_manual_approval"
                        : "awaiting_credential",
                      expires_at: new Date(Date.now() + 600000).toISOString(),
                      unexpired: true,
                    },
                  ]
                : [],
            };
          state.admitted = true;
          if (state.lostBegin) {
            state.lostBegin = false;
            throw new Error("Isolated lost setup response");
          }
          return enrollment();
        }
        if (path.endsWith("/credential")) {
          state.connected = true;
          if (state.lostCredential) {
            state.lostCredential = false;
            state.failLookup = true;
            throw new Error("Isolated lost credential response");
          }
          state.failLookup = false;
          return enrollment();
        }
        if (
          path === `wallet-enrollments/11111111-1111-4111-8111-111111111111`
        ) {
          if (state.failLookup) throw new Error("Isolated unavailable lookup");
          return enrollment();
        }
        throw new Error("Unexpected isolated operation");
      },
    ),
  };
});
const clients: QueryClient[] = [];
function mount() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  clients.push(client);
  return render(
    <QueryClientProvider client={client}>
      <NativeWallets />
    </QueryClientProvider>,
  );
}
beforeEach(() => {
  sessionStorage.clear();
  state.admitted = false;
  state.lostBegin = false;
  state.lostCredential = false;
  state.failLookup = false;
  state.connected = false;
  state.calls = [];
  state.passkeys = 0;
  state.wallets = [];
  vi.stubGlobal("crypto", {
    randomUUID: () => "original-setup-idempotency-key",
  });
});
afterEach(() => {
  cleanup();
  clients.splice(0).forEach((c) => c.clear());
  vi.unstubAllGlobals();
});
async function open() {
  fireEvent.click(await screen.findByRole("button", { name: "Create wallet" }));
  await screen.findByRole("button", { name: "Continue" });
}
it("recovers a lost setup response after reload using the same reference and key even after admission closes", async () => {
  state.lostBegin = true;
  const first = mount();
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
  await screen.findByRole("button", { name: "Find my wallet setup" });
  first.unmount();
  mount();
  fireEvent.click(await screen.findByRole("button", { name: "Create wallet" }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Find my wallet setup" }),
  );
  await screen.findByRole("button", { name: "Create wallet passkey" });
  const requests = state.calls.filter(
    (c) => c.path === "wallet-enrollments" && c.body !== undefined,
  );
  expect(requests).toHaveLength(2);
  expect(requests[0]?.body).toEqual(requests[1]?.body);
  expect(requests[0]?.key).toBe(requests[1]?.key);
  expect(state.passkeys).toBe(0);
});
it("replays the original public attestation after a lost acknowledgement without a second passkey prompt", async () => {
  state.lostCredential = true;
  mount();
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Create wallet passkey" }),
  );
  const resume = await screen.findByRole("button", {
    name: "Continue original setup",
  });
  await waitFor(() => expect(resume).not.toBeDisabled());
  fireEvent.click(resume);
  await screen.findByRole("button", { name: "Check wallet approval" });
  const requests = state.calls.filter((c) => c.path.endsWith("/credential"));
  expect(requests).toHaveLength(2);
  expect(requests[0]?.body).toEqual(requests[1]?.body);
  expect(state.passkeys).toBe(1);
  expect(
    Object.keys(sessionStorage).some((k) => k.includes(":public-attestation:")),
  ).toBe(false);
  expect(
    state.calls.filter(
      (c) => c.path === "wallet-enrollments" && c.body !== undefined,
    ),
  ).toHaveLength(1);
});

it("resumes the creator's durable setup after browser storage is cleared without a new creation request", async () => {
  state.admitted = true;
  mount();
  fireEvent.click(await screen.findByRole("button", { name: "Create wallet" }));
  fireEvent.click(
    await screen.findByRole("button", { name: "Continue business_wallet" }),
  );
  await screen.findByRole("button", { name: "Create wallet passkey" });
  expect(
    state.calls.filter(
      (c) => c.path === "wallet-enrollments" && c.body !== undefined,
    ),
  ).toHaveLength(0);
  expect(state.passkeys).toBe(0);
});

it("excludes stale and quarantined balances from the recent total while retaining their history", async () => {
  const now = Date.now();
  state.wallets = [
    {
      reference: "recent",
      state: "connected",
      raw: "1000001",
      decimal: "999999",
      at: now,
    },
    {
      reference: "older",
      state: "connected",
      raw: "2000000",
      decimal: "2",
      at: now - 600000,
    },
    {
      reference: "review",
      state: "quarantined",
      raw: "3000000",
      decimal: "3",
      at: now,
    },
  ].map((w, i) => ({
    id: `isolated-${i}`,
    customer_reference: w.reference,
    network: "base_sepolia",
    address: `0x-isolated-address-${i}`,
    state: w.state,
    observation: {
      assets: [{ symbol: "USDC", raw: w.raw, decimals: 6, decimal: w.decimal }],
    },
    observed_at: new Date(w.at).toISOString(),
  }));
  mount();
  await screen.findByText(
    "Recent testnet observations · 1 of 3 listed accounts",
  );
  expect(
    screen.getByText("Observed USDC").closest("article"),
  ).toHaveTextContent("1.000001");
  expect(screen.getByText("older").closest("tr")).toHaveTextContent(
    "Historical observation",
  );
  const review = screen.getByText("review").closest("tr");
  expect(review).toHaveTextContent("Needs review");
  expect(screen.getByRole("button", { name: "Refresh review" })).toBeDisabled();
  expect(screen.getByText("recent").closest("tr")).not.toHaveTextContent(
    "999999",
  );
  fireEvent.click(screen.getByRole("button", { name: "Grid view" }));
  expect(screen.getByText("older").closest("article")).toHaveTextContent(
    "Historical observation",
  );
});
