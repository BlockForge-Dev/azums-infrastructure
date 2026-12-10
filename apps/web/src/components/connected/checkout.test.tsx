import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { afterEach, expect, it, vi } from "vitest";
import { createRequire } from "node:module";
import jsQR from "jsqr";
import { PublicCheckout } from "./checkout";

const token = "a".repeat(64);
const order = {
  id: "11111111-1111-4111-8111-111111111111",
  title: "Isolated test order",
  network: "base_sepolia",
  asset: "USDC",
  token_identifier: "0x036CbD53842c5426634e7929541eC2318f3dCF7e",
  decimals: 6,
  amount_raw: "1000001",
  amount_decimal: "1.000001",
  receiving_address: "0x" + "22".repeat(20),
  qr_kind: "receiving_address",
  qr_payload: "0x" + "22".repeat(20),
  merchant_name: "Isolated QA",
  business_identity_verified: false,
  state: "partially_paid",
  finalized_on_time_raw: "1000000",
  late_observed_raw: "0",
  remaining_raw: "1",
  overpaid_raw: "0",
  review_required: false,
  expires_at_epoch: 2000,
  server_now_epoch: 1000,
  monitoring_status: "observed",
  testnet: true,
  finality: "single_provider_reported_finalized",
  independent_finality_certified: false,
  ledger_credit_created: false,
  business_fulfillment_asserted: false,
  real_money_enabled: false,
};
function show() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  render(
    <QueryClientProvider client={client}>
      <PublicCheckout token={token} />
    </QueryClientProvider>,
  );
  return client;
}
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
it("renders the exact remaining units and independently decodable backend destination QR", async () => {
  const fetch = vi.fn().mockResolvedValue(new Response(JSON.stringify(order)));
  vi.stubGlobal("fetch", fetch);
  const client = show();
  expect(await screen.findByTestId("checkout-state")).toHaveTextContent(
    "partially paid",
  );
  const img = await screen.findByAltText(
    "QR code for the backend-issued testnet USDC receiving address",
  );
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
    jsQR(new Uint8ClampedArray(pixels.data), pixels.width, pixels.height)?.data,
  ).toBe(order.receiving_address);
  expect(screen.getByText(/Send exactly 0.000001 USDC/)).toBeInTheDocument();
  expect(fetch).toHaveBeenCalledWith(
    `/v1/native-checkout/${token}`,
    expect.objectContaining({
      credentials: "omit",
      cache: "no-store",
      redirect: "error",
    }),
  );
  await client.cancelQueries();
  client.clear();
});
it("never presents a destination for a review hold or claims business fulfillment", async () => {
  vi.stubGlobal(
    "fetch",
    vi
      .fn()
      .mockResolvedValue(
        new Response(
          JSON.stringify({ ...order, state: "review", review_required: true }),
        ),
      ),
  );
  const client = show();
  expect(await screen.findByTestId("checkout-state")).toHaveTextContent(
    "review",
  );
  expect(screen.queryByRole("img")).not.toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "Copy address" }),
  ).not.toBeInTheDocument();
  expect(screen.getByText(/needs review/)).toBeInTheDocument();
  client.clear();
});
it("encodes the backend Solana Pay request and offers a wallet link for the exact checkout", async () => {
  const payload = `solana:https://staging.getazums.com/v1/native-checkout/${token}/solana-pay`;
  vi.stubGlobal(
    "fetch",
    vi.fn().mockResolvedValue(
      new Response(
        JSON.stringify({
          ...order,
          network: "solana_devnet",
          token_identifier: "4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU",
          receiving_address: "isolated-token-account",
          qr_kind: "solana_pay_transaction",
          qr_payload: payload,
        }),
      ),
    ),
  );
  const client = show();
  const image = await screen.findByAltText(
    "Solana Pay transaction request for Solana Devnet USDC",
  );
  const png = createRequire(__filename)("pngjs") as {
    PNG: {
      sync: {
        read: (b: Buffer) => {
          data: Uint8Array;
          width: number;
          height: number;
        };
      };
    };
  };
  const decoded = png.PNG.sync.read(
    Buffer.from(image.getAttribute("src")!.split(",")[1]!, "base64"),
  );
  expect(
    jsQR(new Uint8ClampedArray(decoded.data), decoded.width, decoded.height)
      ?.data,
  ).toBe(payload);
  expect(
    screen.getByRole("link", { name: "Open Solana Pay wallet" }),
  ).toHaveAttribute("href", payload);
  expect(
    screen.getByText(/Scan with a Solana Pay wallet set to Solana Devnet/),
  ).toBeInTheDocument();
  client.clear();
});
it("rejects a Solana Pay instruction substituted for another checkout", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn().mockResolvedValue(
      new Response(
        JSON.stringify({
          ...order,
          network: "solana_devnet",
          qr_kind: "solana_pay_transaction",
          qr_payload: `solana:https://staging.getazums.com/v1/native-checkout/${"b".repeat(64)}/solana-pay`,
        }),
      ),
    ),
  );
  const client = show();
  await screen.findByRole("heading", { name: "Checkout unavailable" });
  expect(screen.queryByRole("img")).not.toBeInTheDocument();
  expect(
    screen.queryByRole("link", { name: "Open Solana Pay wallet" }),
  ).not.toBeInTheDocument();
  client.clear();
});
it("removes stale payment instructions when a new read cannot be verified", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(new Response(JSON.stringify(order)))
    .mockResolvedValue(new Response("private stack detail", { status: 503 }));
  vi.stubGlobal("fetch", fetch);
  const client = show();
  await screen.findByTestId("checkout-state");
  await client.refetchQueries();
  await waitFor(() =>
    expect(
      screen.getByRole("heading", { name: "Checkout unavailable" }),
    ).toBeInTheDocument(),
  );
  expect(
    screen.queryByRole("button", { name: "Copy address" }),
  ).not.toBeInTheDocument();
  expect(screen.queryByText("private stack detail")).not.toBeInTheDocument();
  client.clear();
});

it("keeps isolated test-token identity and exact six-decimal units in the payer view", async () => {
  const localOrder = {
    ...order,
    asset: "TEST_USDT",
    network: "solana_devnet",
    token_identifier: "C9cmcgqgaD1P1wGjyHpc1SLsHCiD8VHJCKyGciPrGyDe",
  };
  vi.stubGlobal(
    "fetch",
    vi.fn().mockResolvedValue(new Response(JSON.stringify(localOrder))),
  );
  show();
  expect(await screen.findByText(/Testnet TEST_USDT only/)).toBeInTheDocument();
  expect(
    screen.getByText(/Send exactly 0.000001 TEST_USDT/),
  ).toBeInTheDocument();
  expect(
    screen.queryByText(/Send exactly 0.000001 USDC/),
  ).not.toBeInTheDocument();
});
