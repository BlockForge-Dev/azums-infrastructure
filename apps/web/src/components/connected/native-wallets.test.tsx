import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  act,
} from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { NativeWallets } from "./native-wallets";
import { createRequire } from "node:module";
import jsQR from "jsqr";
const state = vi.hoisted(() => ({
  admitted: false,
  lostBegin: false,
  lostCredential: false,
  failLookup: false,
  connected: false,
  scaledBrowser: false,
  org: "22222222-2222-4222-8222-222222222222",
  calls: [] as {
    org: string;
    path: string;
    body: unknown;
    key: string | undefined;
    cursor?: string;
  }[],
  passkeys: 0,
  wallets: [] as unknown[],
  pages: {} as Record<
    string,
    Record<string, { wallets: unknown[]; next_cursor: string | null }>
  >,
  assets: ["USDC"] as string[],
}));
vi.mock("./session", () => ({
  useSession: () => ({
    org: {
      id: state.org,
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
      ...(state.scaledBrowser && {
        authorization_method: "browser_key",
        provisioning_method: "scaled_browser",
        browser_public_key: "04" + "a".repeat(128),
        registration_body: null,
      }),
      creation_options:
        state.connected || state.scaledBrowser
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
        org: string,
        path: string,
        _schema: unknown,
        body: unknown,
        key?: string,
        _signal?: AbortSignal,
        page?: { cursor?: string },
      ) => {
        state.calls.push({ org, path, body, key, ...page });
        if (path === "wallets/capabilities")
          return {
            provisioning_available: false,
            manual_enrollment_available: !state.admitted,
            ...(state.scaledBrowser && {
              authorization_methods: ["browser_key"],
              scaled_browser_enrollment_available: true,
            }),
            networks: ["solana_devnet", "base_sepolia"],
            assets: state.assets,
          };
        if (path === "wallets") {
          const listing = state.pages[org]?.[page?.cursor ?? "initial"];
          return {
            environment: "staging",
            limit: 200,
            ...(listing ?? { wallets: state.wallets }),
          };
        }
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
function workspace(client: QueryClient) {
  return (
    <QueryClientProvider client={client}>
      <NativeWallets />
    </QueryClientProvider>
  );
}
function mount() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  clients.push(client);
  return render(workspace(client));
}

it("starts a second browser setup while the original queued wallet remains saved", async () => {
  state.scaledBrowser = true;
  state.admitted = true;
  state.connected = true;
  const user = "33333333-3333-4333-8333-333333333333";
  const org = "22222222-2222-4222-8222-222222222222";
  const initial = "11111111-1111-4111-8111-111111111111";
  const selection = `azums-wallet-enrollment:${user}:staging:${org}`;
  const draft = `azums-browser-wallet-draft:${user}:${org}`;
  sessionStorage.setItem(selection, initial);
  sessionStorage.setItem(draft, initial);
  sessionStorage.setItem(`${draft}:method:${initial}`, "scaled_browser");
  mount();
  fireEvent.click(await screen.findByRole("button", { name: "Create wallet" }));
  await screen.findByText(/Wallet setup queued/);
  fireEvent.click(
    screen.getByRole("button", { name: "Start another wallet setup" }),
  );
  await screen.findByLabelText("Wallet reference");
  expect(sessionStorage.getItem(selection)).toBeNull();
  expect(sessionStorage.getItem(draft)).toBeNull();
  expect(sessionStorage.getItem(`${draft}:method:${initial}`)).toBe(
    "scaled_browser",
  );
  expect(state.calls.some((call) => call.body !== undefined)).toBe(false);
});
beforeEach(() => {
  sessionStorage.clear();
  state.admitted = false;
  state.lostBegin = false;
  state.lostCredential = false;
  state.failLookup = false;
  state.connected = false;
  state.scaledBrowser = false;
  state.org = "22222222-2222-4222-8222-222222222222";
  state.calls = [];
  state.passkeys = 0;
  state.wallets = [];
  state.pages = {};
  state.assets = ["USDC"];
  vi.stubGlobal("crypto", {
    randomUUID: () => "original-setup-idempotency-key",
  });
});

it("pages through one workspace and resets the cursor, search and open account on switch", async () => {
  const firstId = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
  const secondId = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
  const otherOrg = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
  const account = (id: string, reference: string) => ({
    id,
    customer_reference: reference,
    network: "base_sepolia",
    address: "0x" + "12".repeat(20),
    state: "connected",
    ownership_verified: true,
    observation: null,
    observed_at: null,
  });
  const original = state.org;
  state.pages[original] = {
    initial: {
      wallets: [account(firstId, "earlier_account")],
      next_cursor: firstId,
    },
    [firstId]: {
      wallets: [account(secondId, "later_account")],
      next_cursor: null,
    },
  };
  state.pages[otherOrg] = {
    initial: {
      wallets: [account(otherOrg, "other_workspace_account")],
      next_cursor: null,
    },
  };
  const view = mount();
  await screen.findByText("earlier_account");
  expect(screen.getByRole("button", { name: "Previous page" })).toBeDisabled();
  fireEvent.change(
    screen.getByRole("textbox", { name: "Search wallets on this page" }),
    {
      target: { value: "later_account" },
    },
  );
  expect(screen.getByText("No matching wallets")).toBeVisible();
  fireEvent.click(screen.getByRole("button", { name: "Next page" }));
  await screen.findByText("later_account");
  expect(screen.getByText("Page 2")).toBeVisible();
  expect(screen.getByRole("button", { name: "Next page" })).toBeDisabled();
  expect(screen.getByRole("button", { name: "Export" })).toHaveAttribute(
    "title",
    "Export the filtered wallet accounts on this page",
  );
  expect(
    state.calls.filter((call) => call.path === "wallets").at(-1),
  ).toMatchObject({
    org: original,
    cursor: firstId,
  });
  fireEvent.click(screen.getByRole("button", { name: "Previous page" }));
  await screen.findByText("Page 1");
  expect(screen.queryByText("later_account")).not.toBeInTheDocument();
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Next page" })).toBeEnabled(),
  );
  fireEvent.click(screen.getByRole("button", { name: "Next page" }));
  await screen.findByText("later_account");
  fireEvent.click(
    screen.getByRole("button", { name: /View address for later_account/ }),
  );
  await screen.findByRole("dialog");
  state.org = otherOrg;
  view.rerender(workspace(clients[0]!));
  await screen.findByText("other_workspace_account");
  expect(screen.queryByText("later_account")).not.toBeInTheDocument();
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(screen.getByRole("textbox", { name: "Search wallets" })).toHaveValue(
    "",
  );
  expect(
    state.calls.filter(
      (call) => call.path === "wallets" && call.org === otherOrg,
    ),
  ).toEqual([
    { org: otherOrg, path: "wallets", body: undefined, key: undefined },
  ]);
});
afterEach(() => {
  cleanup();
  clients.splice(0).forEach((c) => c.clear());
  vi.unstubAllGlobals();
});
async function open() {
  fireEvent.click(await screen.findByRole("button", { name: "Create wallet" }));
  const button = await screen.findByRole("button", { name: "Continue" });
  await waitFor(() => expect(button).toBeEnabled());
}
it("recovers a lost setup response after reload using the same reference and key even after admission closes", async () => {
  state.lostBegin = true;
  const first = mount();
  await open();
  fireEvent.click(screen.getByRole("button", { name: "Continue" }));
  const interrupted = await screen.findByRole("button", {
    name: "Find my wallet setup",
  });
  await waitFor(() => expect(interrupted).toBeEnabled());
  first.unmount();
  mount();
  fireEvent.click(await screen.findByRole("button", { name: "Create wallet" }));
  const resume = await screen.findByRole("button", {
    name: "Find my wallet setup",
  });
  await waitFor(() => expect(resume).toBeEnabled());
  fireEvent.click(resume);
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
      network: "base_sepolia",
      address: `0x-isolated-address-${i}`,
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

it.each(["list", "grid"])(
  "shows and copies the complete backend wallet address in %s view",
  async (view) => {
    const address = "0x1234567890abcdef1234567890abcdef12345678";
    state.wallets = [
      {
        id: "11111111-1111-4111-8111-111111111111",
        customer_reference: "business_wallet",
        network: "base_sepolia",
        address,
        state: "connected",
        ownership_verified: true,
        observation: null,
        observed_at: null,
      },
    ];
    const writeText = vi.fn().mockResolvedValue(undefined);
    const browser = Object.create(navigator);
    Object.defineProperty(browser, "clipboard", { value: { writeText } });
    vi.stubGlobal("navigator", browser);
    mount();
    await screen.findByText("business_wallet");
    if (view === "grid")
      fireEvent.click(screen.getByRole("button", { name: "Grid view" }));
    fireEvent.click(
      screen.getByRole("button", {
        name: "View address for business_wallet on base_sepolia",
      }),
    );
    const dialog = await screen.findByRole("dialog");
    expect(dialog).toHaveTextContent(address);
    expect(dialog).toHaveTextContent("Base Sepolia");
    expect(dialog).toHaveTextContent("Do not send mainnet assets.");
    fireEvent.click(screen.getByRole("button", { name: "Copy address" }));
    await screen.findByRole("button", { name: "Address copied" });
    expect(writeText).toHaveBeenCalledExactlyOnceWith(address);
  },
);

it("keeps the full address available when the browser refuses clipboard access", async () => {
  const address = "0x1234567890abcdef1234567890abcdef12345678";
  state.wallets = [
    {
      id: "11111111-1111-4111-8111-111111111111",
      customer_reference: "business_wallet",
      network: "base_sepolia",
      address,
      state: "quarantined",
      ownership_verified: false,
      observation: null,
      observed_at: null,
    },
  ];
  const browser = Object.create(navigator);
  Object.defineProperty(browser, "clipboard", {
    value: { writeText: vi.fn().mockRejectedValue(Error("Clipboard refused")) },
  });
  vi.stubGlobal("navigator", browser);
  mount();
  fireEvent.click(
    await screen.findByRole("button", {
      name: "View address for business_wallet on base_sepolia",
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Copy address" }));
  await screen.findByText(/Select the full address above and copy it manually/);
  expect(screen.getByRole("dialog")).toHaveTextContent(address);
  expect(screen.getByRole("dialog")).toHaveTextContent(
    "This wallet needs review. The address is shown for your records.",
  );
  expect(screen.queryByRole("button", { name: "Address copied" })).toBeNull();
  expect(screen.queryByAltText("Address QR for Base Sepolia")).toBeNull();
});

it.each([
  ["base_sepolia", "Base Sepolia", "0x" + "12".repeat(20)],
  [
    "solana_devnet",
    "Solana Devnet",
    "9GVKmaH1x7mMVjxb6uyGDMjmx4ddFeBSw4XHNhmS5tS2",
  ],
])(
  "encodes only the exact backend %s address in a decodable QR",
  async (network, name, address) => {
    state.wallets = [
      {
        id: "11111111-1111-4111-8111-111111111111",
        customer_reference: "qr_wallet",
        network,
        address,
        state: "connected",
        ownership_verified: true,
        observation: null,
        observed_at: null,
      },
    ];
    mount();
    fireEvent.click(
      await screen.findByRole("button", {
        name: `View address for qr_wallet on ${network}`,
      }),
    );
    const img = await screen.findByAltText(`Address QR for ${name}`);
    const png = createRequire(__filename)("pngjs") as {
      PNG: {
        sync: {
          read: (data: Buffer) => {
            data: Uint8Array;
            width: number;
            height: number;
          };
        };
      };
    };
    const pixels = png.PNG.sync.read(
      Buffer.from(img.getAttribute("src")!.split(",")[1]!, "base64"),
    );
    expect(
      jsQR(new Uint8ClampedArray(pixels.data), pixels.width, pixels.height)
        ?.data,
    ).toBe(address);
    expect(screen.getByRole("dialog")).toHaveTextContent(
      `Address only · ${name}`,
    );
    expect(screen.getByRole("dialog")).toHaveTextContent(
      "Select this test network in your wallet.",
    );
    expect(state.calls.every((call) => call.body === undefined)).toBe(true);
  },
);

it("withdraws the receive QR when the current backend wallet becomes quarantined", async () => {
  const wallet = {
    id: "11111111-1111-4111-8111-111111111111",
    customer_reference: "review_qr",
    network: "base_sepolia",
    address: "0x" + "12".repeat(20),
    state: "connected",
    ownership_verified: true,
    observation: null,
    observed_at: null,
  };
  state.wallets = [wallet];
  mount();
  fireEvent.click(
    await screen.findByRole("button", {
      name: "View address for review_qr on base_sepolia",
    }),
  );
  await screen.findByAltText("Address QR for Base Sepolia");
  state.wallets = [{ ...wallet, state: "quarantined" }];
  await act(async () => {
    await clients[0]!.invalidateQueries({
      predicate: (query) => query.queryKey.at(-1) === "wallets",
    });
  });
  await waitFor(() =>
    expect(screen.queryByAltText("Address QR for Base Sepolia")).toBeNull(),
  );
  expect(screen.getByRole("dialog")).toHaveTextContent(
    "This wallet needs review.",
  );
  expect(screen.getByRole("dialog")).toHaveTextContent(wallet.address);
});

it("renders exact native and declared token units in both views without undeclared TEST_USDT", async () => {
  const address = "0x" + "34".repeat(20);
  state.wallets = [
    {
      id: "11111111-1111-4111-8111-111111111111",
      customer_reference: "precise_assets",
      network: "base_sepolia",
      address,
      state: "connected",
      ownership_verified: true,
      observed_at: new Date().toISOString(),
      observation: {
        network: "base_sepolia",
        address,
        isolated_test_data: true,
        assets: [
          { symbol: "USDC", raw: "1000001", decimals: 6, decimal: "999" },
          {
            symbol: "ETH",
            raw: "1000000000000000001",
            decimals: 18,
            decimal: "999",
          },
          { symbol: "TEST_USDT", raw: "7000000", decimals: 6, decimal: "7" },
        ],
      },
    },
  ];
  mount();
  await screen.findByText("precise_assets");
  const assets = screen.getByLabelText("Observed assets for precise_assets");
  expect(assets).toHaveTextContent("1.000001 USDC");
  expect(assets).toHaveTextContent("1.000000000000000001 ETH");
  expect(assets).not.toHaveTextContent("999");
  expect(screen.queryByText(/TEST_USDT/)).toBeNull();
  expect(screen.getByText("Observed ETH").closest("article")).toHaveTextContent(
    "1.000000000000000001",
  );
  fireEvent.click(screen.getByRole("button", { name: "Grid view" }));
  expect(
    screen.getByLabelText("Observed assets for precise_assets"),
  ).toHaveTextContent("1.000000000000000001 ETH");
  state.assets = ["USDC", "TEST_USDT"];
  await act(async () => {
    await clients[0]!.invalidateQueries({
      predicate: (query) => query.queryKey.at(-1) === "capabilities",
    });
  });
  await waitFor(() =>
    expect(
      screen.getByLabelText("Observed assets for precise_assets"),
    ).toHaveTextContent("7 TEST_USDT"),
  );
});
