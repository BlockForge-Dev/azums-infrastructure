import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { WalletBrowserKeyError } from "@/lib/wallet-browser-key";
import { WalletControl } from "./native-wallet-control";
const calls = vi.hoisted(() => ({
  read: vi.fn(),
  begin: vi.fn(),
  prove: vi.fn(),
  assertion: vi.fn(),
  browserSign: vi.fn(),
}));
vi.mock("@/api/native-wallets", () => ({
  readWalletOwnership: calls.read,
  beginWalletOwnership: calls.begin,
  proveWalletOwnership: calls.prove,
  walletAssertion: calls.assertion,
}));
vi.mock("./session", () => ({
  useSession: () => ({
    org: { id: "isolated-tenant" },
    session: { user: { id: "isolated-user" } },
    pending: {
      fingerprint: async () => "isolated-original",
      original: () => undefined,
      retain: vi.fn(),
    },
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Please try checking your request.</p> : null,
}));
vi.mock("./browser-wallet-setup", () => ({
  BrowserWalletRecovery: ({ onRestored }: { onRestored?: () => void }) => (
    <button onClick={onRestored}>Restore test key</button>
  ),
}));
vi.mock("./browser-wallet-helpers", () => ({
  browserWalletScope: (
    userId: string,
    organizationId: string,
    enrollmentId: string,
  ) => ({
    userId,
    organizationId,
    enrollmentId,
  }),
  signBrowserWalletRequest: calls.browserSign,
}));
const request = {
  id: "original-purpose-request",
  wallet_id: "original-wallet",
  original_body: "isolated-purpose-bound-body",
  unexpired: true,
  consumed: false,
  expires_at_epoch: 500,
};
const empty = {
  ownership_verified: false,
  request: null,
  credential_id: "isolated-public-credential",
  rp_id: "staging.getazums.com",
};
const prepared = { ...empty, request };
const verified = {
  ...prepared,
  ownership_verified: true,
  request: { ...request, consumed: true },
};
const browserPrepared = {
  ...prepared,
  authorization_method: "browser_key",
  enrollment_id: "isolated-enrollment",
  browser_public_key: "isolated-public-key",
};
const browserVerified = {
  ...browserPrepared,
  ownership_verified: true,
  request: { ...request, consumed: true },
};
beforeEach(() => {
  vi.resetAllMocks();
  calls.read.mockResolvedValue(empty);
  calls.begin.mockResolvedValue(prepared);
  calls.assertion.mockResolvedValue({
    credentialId: "isolated-public-credential",
  });
  calls.prove.mockResolvedValue(verified);
  calls.browserSign.mockResolvedValue({
    public_key: "isolated-public-key",
    signature: "isolated-signature",
  });
});
afterEach(cleanup);
it("prepares ownership without automatically opening or approving a wallet passkey", async () => {
  render(
    <WalletControl
      wallet="original-wallet"
      verified={false}
      onVerified={vi.fn()}
    />,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Verify wallet control" }),
  );
  await screen.findByRole("button", { name: "Verify with my wallet passkey" });
  expect(calls.begin).toHaveBeenCalledTimes(1);
  expect(calls.assertion).not.toHaveBeenCalled();
  expect(calls.prove).not.toHaveBeenCalled();
});
it("reconciles a lost proof response without asking for a second signature", async () => {
  calls.read.mockResolvedValueOnce(empty).mockResolvedValueOnce(verified);
  calls.prove.mockRejectedValue(Error("isolated lost response"));
  const onVerified = vi.fn().mockResolvedValue(undefined);
  render(
    <WalletControl
      wallet="original-wallet"
      verified={false}
      onVerified={onVerified}
    />,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Verify wallet control" }),
  );
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Verify with my wallet passkey",
    }),
  );
  await screen.findByText("Your wallet passkey control is verified.");
  expect(calls.prove).toHaveBeenCalledTimes(1);
  expect(calls.assertion).toHaveBeenCalledTimes(1);
  expect(calls.assertion).toHaveBeenCalledWith(
    request.original_body,
    empty.credential_id,
    empty.rp_id,
  );
  expect(onVerified).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("alert")).toBeNull();
});
it("concurrent clicks open only one customer prompt and retain the original target", async () => {
  let resolve: (value: unknown) => void = () => {};
  calls.assertion.mockReturnValue(
    new Promise((value) => {
      resolve = value;
    }),
  );
  const onVerified = vi.fn().mockResolvedValue(undefined);
  render(
    <WalletControl
      wallet="original-wallet"
      verified={false}
      onVerified={onVerified}
    />,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Verify wallet control" }),
  );
  const approve = await screen.findByRole("button", {
    name: "Verify with my wallet passkey",
  });
  fireEvent.click(approve);
  fireEvent.click(approve);
  expect(calls.assertion).toHaveBeenCalledTimes(1);
  resolve({ credentialId: "isolated-public-credential" });
  await waitFor(() => expect(calls.prove).toHaveBeenCalledTimes(1));
  expect(calls.prove).toHaveBeenCalledWith(
    "isolated-tenant",
    "original-wallet",
    {
      request_id: request.id,
      assertion: { credentialId: "isolated-public-credential" },
    },
  );
});

it("clears a safe missing-key warning after restore, reads and reuses the original request, and waits for an explicit signature", async () => {
  calls.read.mockResolvedValue(browserPrepared);
  calls.browserSign.mockRejectedValueOnce(
    new WalletBrowserKeyError("key_missing", "private fixture error text"),
  );
  calls.prove.mockResolvedValue(browserVerified);
  const onVerified = vi.fn().mockResolvedValue(undefined);
  render(
    <WalletControl
      wallet="original-wallet"
      verified={false}
      onVerified={onVerified}
    />,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Verify wallet control" }),
  );
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Verify with my browser wallet key",
    }),
  );
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Restore your original wallet key in this browser before verifying wallet control.",
  );
  expect(screen.queryByText("private fixture error text")).toBeNull();
  expect(calls.prove).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "Restore test key" }));
  await waitFor(() => expect(calls.read).toHaveBeenCalledTimes(2));
  const verify = await screen.findByRole("button", {
    name: "Verify with my browser wallet key",
  });
  expect(screen.queryByRole("alert")).toBeNull();
  expect(calls.begin).not.toHaveBeenCalled();
  expect(calls.browserSign).toHaveBeenCalledTimes(1);
  expect(calls.prove).not.toHaveBeenCalled();

  fireEvent.click(verify);
  await screen.findByText("Your browser wallet control is verified.");
  expect(calls.browserSign).toHaveBeenLastCalledWith(
    {
      userId: "isolated-user",
      organizationId: "isolated-tenant",
      enrollmentId: "isolated-enrollment",
    },
    request.original_body,
    browserPrepared.browser_public_key,
    browserPrepared.credential_id,
  );
  expect(calls.prove).toHaveBeenCalledExactlyOnceWith(
    "isolated-tenant",
    "original-wallet",
    {
      request_id: request.id,
      proof: {
        public_key: "isolated-public-key",
        signature: "isolated-signature",
      },
    },
  );
});

it("does not sign stale state or begin a replacement when the recovery status refresh fails", async () => {
  calls.read
    .mockResolvedValueOnce(browserPrepared)
    .mockRejectedValueOnce(Error("isolated read failure"));
  render(
    <WalletControl
      wallet="original-wallet"
      verified={false}
      onVerified={vi.fn()}
    />,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Verify wallet control" }),
  );
  await screen.findByRole("button", {
    name: "Verify with my browser wallet key",
  });
  fireEvent.click(screen.getByRole("button", { name: "Restore test key" }));
  await screen.findByRole("alert");
  expect(
    screen.queryByRole("button", { name: "Verify with my browser wallet key" }),
  ).toBeNull();
  expect(
    screen.getByRole("button", { name: "Prepare verification" }),
  ).toBeTruthy();
  expect(calls.begin).not.toHaveBeenCalled();
  expect(calls.browserSign).not.toHaveBeenCalled();
  expect(calls.prove).not.toHaveBeenCalled();
});

it("leaves an expired ownership request for explicit preparation instead of replacing it on restore", async () => {
  calls.read.mockResolvedValueOnce(browserPrepared).mockResolvedValueOnce({
    ...browserPrepared,
    request: { ...request, unexpired: false },
  });
  render(
    <WalletControl
      wallet="original-wallet"
      verified={false}
      onVerified={vi.fn()}
    />,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Verify wallet control" }),
  );
  await screen.findByRole("button", {
    name: "Verify with my browser wallet key",
  });
  fireEvent.click(screen.getByRole("button", { name: "Restore test key" }));
  await screen.findByRole("button", { name: "Prepare verification" });
  expect(calls.read).toHaveBeenCalledTimes(2);
  expect(calls.begin).not.toHaveBeenCalled();
  expect(calls.browserSign).not.toHaveBeenCalled();
  expect(calls.prove).not.toHaveBeenCalled();
});

it("serializes restoration refresh behind an already running ownership operation", async () => {
  let reject: (error: unknown) => void = () => {};
  calls.read.mockResolvedValue(browserPrepared);
  calls.browserSign.mockReturnValueOnce(
    new Promise((_resolve, failed) => {
      reject = failed;
    }),
  );
  render(
    <WalletControl
      wallet="original-wallet"
      verified={false}
      onVerified={vi.fn()}
    />,
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Verify wallet control" }),
  );
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Verify with my browser wallet key",
    }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Restore test key" }));
  expect(calls.read).toHaveBeenCalledTimes(1);
  reject(new WalletBrowserKeyError("key_missing", "isolated key error"));
  await waitFor(() => expect(calls.read).toHaveBeenCalledTimes(2));
  await screen.findByRole("button", {
    name: "Verify with my browser wallet key",
  });
  expect(screen.queryByRole("alert")).toBeNull();
  expect(calls.begin).not.toHaveBeenCalled();
  expect(calls.browserSign).toHaveBeenCalledTimes(1);
  expect(calls.prove).not.toHaveBeenCalled();
});
