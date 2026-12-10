import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { BrowserWalletSetup } from "./browser-wallet-setup";
const calls = vi.hoisted(() => ({
  api: vi.fn(),
  get: vi.fn(),
  ensure: vi.fn(),
  sign: vi.fn(),
  restore: vi.fn(),
}));
vi.mock("@/api/native-wallets", async (original) => ({
  ...(await original<typeof import("@/api/native-wallets")>()),
  nativeWalletApi: calls.api,
}));
vi.mock("@/lib/wallet-browser-key", () => ({
  getWalletBrowserKey: calls.get,
  ensureWalletBrowserKey: calls.ensure,
  signWalletBody: calls.sign,
  restoreWalletBrowserKey: calls.restore,
}));
const org = "11111111-1111-4111-8111-111111111111",
  user = "22222222-2222-4222-8222-222222222222",
  id = "33333333-3333-4333-8333-333333333333";
vi.mock("./session", () => ({
  useSession: () => ({
    org: { id: "11111111-1111-4111-8111-111111111111" },
    session: { user: { id: "22222222-2222-4222-8222-222222222222" } },
  }),
  ErrorNotice: ({ error }: { error: unknown }) =>
    error ? <p role="alert">Check your original request.</p> : null,
}));
const publicKey =
  "046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5";
const stored = {
  public_key: publicKey,
  compressed_public_key:
    "036b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296",
  encrypted_backup: '{"fixture":"encrypted ciphertext only"}',
  reused: false,
};
function value() {
  return {
    id,
    customer_reference: "customer_wallet",
    state: "awaiting_credential",
    authorization_method: "browser_key",
    browser_public_key: publicKey,
    credential_id: null,
    creation_options: null,
    dispatch_attempts: 0,
    provider_suborganization: null,
    provider_wallet: null,
    expires_at: "2026-11-24T00:00:00Z",
    unexpired: true,
    last_code: "customer_browser_key_registration_required",
    testnet: true,
    mainnet_enabled: false,
    registration_body: JSON.stringify({
      purpose: "AZUMS_BROWSER_KEY_REGISTRATION_V1",
      org_id: org,
      user_id: user,
      enrollment_id: id,
      origin: location.origin,
      public_key: publicKey,
      challenge: "a".repeat(43),
    }),
  };
}
beforeEach(() => {
  vi.resetAllMocks();
  sessionStorage.clear();
  vi.spyOn(crypto, "randomUUID").mockReturnValue(id);
  calls.get.mockResolvedValue(undefined);
  calls.ensure.mockResolvedValue(stored);
  calls.sign.mockResolvedValue({
    public_key: publicKey,
    signature: "a".repeat(86),
  });
  vi.stubGlobal("URL", URL);
  URL.createObjectURL = vi.fn(() => "blob:isolated");
  URL.revokeObjectURL = vi.fn();
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
it("keeps an accepted manual registration pending without creating or signing another request", async () => {
  calls.get.mockResolvedValue(stored);
  calls.api.mockResolvedValue({
    ...value(),
    state: "awaiting_manual_approval",
  });
  render(
    <BrowserWalletSetup
      enrollmentId={id}
      available
      onSelected={vi.fn()}
      onDone={vi.fn()}
    />,
  );
  await screen.findByText(/Your wallet key is registered/);
  expect(
    screen.queryByRole("button", { name: "Resume wallet setup" }),
  ).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Refresh setup status" }));
  await waitFor(() =>
    expect(calls.api).toHaveBeenCalledWith(
      org,
      `wallet-enrollments/${id}`,
      expect.anything(),
    ),
  );
  expect(calls.sign).not.toHaveBeenCalled();
  expect(calls.ensure).not.toHaveBeenCalled();
});
it("rejects a malformed reference before generating or locking a key", async () => {
  render(
    <BrowserWalletSetup available onSelected={vi.fn()} onDone={vi.fn()} />,
  );
  fireEvent.change(await screen.findByLabelText("Wallet reference"), {
    target: { value: "invalid reference!" },
  });
  fireEvent.change(screen.getByLabelText("Backup passphrase"), {
    target: { value: "customer backup phrase" },
  });
  fireEvent.change(screen.getByLabelText("Confirm backup passphrase"), {
    target: { value: "customer backup phrase" },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Prepare browser wallet key" }),
  );
  await screen.findByRole("alert");
  expect(calls.ensure).not.toHaveBeenCalled();
  expect(calls.api).not.toHaveBeenCalled();
});
it("allows restarting only a conclusively unused expired setup", async () => {
  const restart = vi.fn();
  calls.get.mockResolvedValue(stored);
  calls.api.mockResolvedValue({
    ...value(),
    state: "expired",
    unexpired: false,
  });
  const view = render(
    <BrowserWalletSetup
      enrollmentId={id}
      available
      onSelected={vi.fn()}
      onDone={vi.fn()}
      onRestart={restart}
    />,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Start a new unused setup" }),
  );
  expect(restart).toHaveBeenCalledTimes(1);
  view.unmount();
  calls.api.mockResolvedValue({
    ...value(),
    state: "unknown_outcome",
    dispatch_attempts: 1,
  });
  render(
    <BrowserWalletSetup
      enrollmentId={id}
      available
      onSelected={vi.fn()}
      onDone={vi.fn()}
      onRestart={restart}
    />,
  );
  await screen.findByText(/Azums is checking the original wallet request/);
  expect(
    screen.queryByRole("button", { name: "Start a new unused setup" }),
  ).not.toBeInTheDocument();
});
it("keeps backup local and reuses the exact proof after a lost creation response", async () => {
  const selected = vi.fn();
  const done = vi.fn().mockResolvedValue(undefined);
  let attempts = 0;
  calls.api.mockImplementation(async (_org, path, _schema, body) => {
    if (path.endsWith("/credential")) {
      if (attempts++ === 0) throw Error("lost response");
      return { ...value(), state: "connected", dispatch_attempts: 1 };
    }
    if (path === "wallet-enrollments") {
      calls.get.mockResolvedValue(stored);
      expect(body.enrollment_id).toBe(id);
      return value();
    }
    return value();
  });
  render(<BrowserWalletSetup available onSelected={selected} onDone={done} />);
  fireEvent.change(await screen.findByLabelText("Backup passphrase"), {
    target: { value: "customer backup phrase" },
  });
  fireEvent.change(screen.getByLabelText("Confirm backup passphrase"), {
    target: { value: "customer backup phrase" },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Prepare browser wallet key" }),
  );
  const download = await screen.findByRole("button", {
    name: "Download encrypted wallet backup",
  });
  expect(
    screen.getByRole("button", { name: "Create customer-owned wallet" }),
  ).toBeDisabled();
  fireEvent.click(download);
  fireEvent.click(screen.getByRole("checkbox"));
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: "Create customer-owned wallet" }),
    ).not.toBeDisabled(),
  );
  fireEvent.click(
    screen.getByRole("button", { name: "Create customer-owned wallet" }),
  );
  await screen.findByRole("alert");
  const complete = screen.getByRole("button", { name: "Resume wallet setup" });
  await waitFor(() => expect(complete).not.toBeDisabled());
  fireEvent.click(complete);
  await screen.findByRole("button", { name: "View connected wallets" });
  expect(calls.ensure).toHaveBeenCalledTimes(1);
  expect(calls.sign).toHaveBeenCalledTimes(1);
  const posts = calls.api.mock.calls.filter((c) =>
    String(c[1]).endsWith("/credential"),
  );
  expect(posts).toHaveLength(2);
  expect(posts[0]?.[3]).toEqual(posts[1]?.[3]);
  const wire = JSON.stringify(calls.api.mock.calls);
  expect(wire).not.toContain("customer backup phrase");
  expect(wire).not.toContain("encrypted ciphertext only");
  expect(wire).not.toContain("privateKey");
  expect(selected).toHaveBeenCalledWith(
    id,
    expect.objectContaining({ state: "connected" }),
  );
});
it("recovers the original scaled job after a lost response and clears only its completed draft", async () => {
  const draftKey = `azums-browser-wallet-draft:${user}:${org}`;
  const response = {
    ...value(),
    customer_reference: `business_wallet_${id.slice(0, 8)}`,
    authorization_method: "browser_key" as const,
    provisioning_method: "scaled_browser" as const,
    state: "awaiting_credential" as const,
    testnet: true as const,
    mainnet_enabled: false as const,
    registration_body: JSON.stringify({
      purpose: "AZUMS_WALLET_PROVISIONING_V1",
      organization_id: org,
      job_id: id,
      customer_reference: `business_wallet_${id.slice(0, 8)}`,
      ownership_kind: "customer_owned",
      public_key: publicKey,
      challenge: "a".repeat(64),
    }),
  };
  const selected = vi.fn();
  const done = vi.fn().mockResolvedValue(undefined);
  calls.api.mockImplementation(async (_org, path, _schema, body) => {
    if (path === "wallet-enrollments") {
      expect(sessionStorage.getItem(`${draftKey}:method:${id}`)).toBe(
        "scaled_browser",
      );
      expect(body).toEqual({
        customer_reference: response.customer_reference,
        authorization_method: "browser_key",
        browser_public_key: publicKey,
        enrollment_id: id,
        provisioning_method: "scaled_browser",
      });
      calls.get.mockResolvedValue(stored);
      throw Error("lost response after durable admission");
    }
    if (path === `wallet-enrollments/${id}`) return response;
    return {
      ...response,
      state: "awaiting_manual_approval",
      registration_body: null,
    };
  });
  const view = render(
    <BrowserWalletSetup
      available
      scaledAvailable
      onSelected={selected}
      onDone={done}
    />,
  );
  fireEvent.change(await screen.findByLabelText("Backup passphrase"), {
    target: { value: "customer backup phrase" },
  });
  fireEvent.change(screen.getByLabelText("Confirm backup passphrase"), {
    target: { value: "customer backup phrase" },
  });
  fireEvent.click(
    screen.getByRole("button", { name: "Prepare browser wallet key" }),
  );
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Download encrypted wallet backup",
    }),
  );
  fireEvent.click(screen.getByRole("checkbox"));
  view.rerender(
    <BrowserWalletSetup available onSelected={selected} onDone={done} />,
  );
  const create = screen.getByRole("button", {
    name: "Create customer-owned wallet",
  });
  await waitFor(() => expect(create).not.toBeDisabled());
  fireEvent.click(create);
  await screen.findByText(/Wallet setup queued/);
  expect(calls.api).toHaveBeenCalledWith(
    org,
    `wallet-enrollments/${id}`,
    expect.anything(),
  );
  expect(calls.sign).toHaveBeenCalledWith(
    expect.objectContaining({
      organizationId: org,
      userId: user,
      enrollmentId: id,
    }),
    response.registration_body,
  );
  expect(
    calls.api.mock.calls.filter((c) => c[1] === "wallet-enrollments"),
  ).toHaveLength(1);
  expect(JSON.stringify(calls.api.mock.calls)).not.toContain(
    "encrypted ciphertext only",
  );
  view.rerender(
    <BrowserWalletSetup
      enrollmentId={id}
      enrollmentStatus={{
        ...response,
        state: "connected",
        registration_body: null,
      }}
      available
      onSelected={selected}
      onDone={done}
    />,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "View connected wallets" }),
  );
  await waitFor(() => expect(done).toHaveBeenCalledOnce());
  expect(sessionStorage.getItem(draftKey)).toBeNull();
  expect(calls.restore).not.toHaveBeenCalled();
});
it("refuses a server request for another customer before asking the browser key to sign", async () => {
  calls.get.mockResolvedValue(stored);
  calls.api.mockResolvedValue({
    ...value(),
    registration_body: JSON.stringify({
      ...JSON.parse(value().registration_body),
      user_id: org,
    }),
  });
  render(
    <BrowserWalletSetup
      enrollmentId={id}
      available
      onSelected={vi.fn()}
      onDone={vi.fn()}
    />,
  );
  fireEvent.click(
    await screen.findByRole("button", {
      name: "Resume wallet setup",
    }),
  );
  await screen.findByRole("alert");
  expect(calls.sign).not.toHaveBeenCalled();
  expect(
    calls.api.mock.calls.filter((c) => String(c[1]).endsWith("/credential")),
  ).toHaveLength(0);
});
it("updates a pending setup from the parent status read without asking the customer to check", async () => {
  calls.get.mockResolvedValue(stored);
  const registered = {
    ...value(),
    authorization_method: "browser_key" as const,
    state: "awaiting_manual_approval" as const,
    testnet: true as const,
    mainnet_enabled: false as const,
  };
  const props = {
    enrollmentId: id,
    available: true,
    onSelected: vi.fn(),
    onDone: vi.fn(),
  };
  const view = render(
    <BrowserWalletSetup {...props} enrollmentStatus={registered} />,
  );
  await screen.findByText(/Your wallet key is registered/);
  view.rerender(
    <BrowserWalletSetup
      {...props}
      enrollmentStatus={{
        ...registered,
        state: "connected",
        dispatch_attempts: 1,
      }}
    />,
  );
  await screen.findByRole("button", { name: "View connected wallets" });
  expect(calls.api).not.toHaveBeenCalled();
  expect(calls.sign).not.toHaveBeenCalled();
});
it("keeps an expired registered setup even when no attempt appears on the enrollment row", async () => {
  calls.get.mockResolvedValue(stored);
  calls.api.mockResolvedValue({
    ...value(),
    state: "expired",
    unexpired: false,
    credential_id: stored.compressed_public_key,
  });
  render(
    <BrowserWalletSetup
      enrollmentId={id}
      available
      onSelected={vi.fn()}
      onDone={vi.fn()}
      onRestart={vi.fn()}
    />,
  );
  await screen.findByText(/Setup expired/);
  expect(
    screen.queryByRole("button", { name: "Start a new unused setup" }),
  ).not.toBeInTheDocument();
});
it("resolves a lost response through the original enrollment without resending accepted proof", async () => {
  calls.get.mockResolvedValue(stored);
  let accepted = false;
  calls.api.mockImplementation(async (_org, path) => {
    if (path.endsWith("/credential")) {
      accepted = true;
      throw Error("response lost after registration");
    }
    return accepted
      ? { ...value(), state: "awaiting_manual_approval" }
      : value();
  });
  render(
    <BrowserWalletSetup
      enrollmentId={id}
      available
      onSelected={vi.fn()}
      onDone={vi.fn()}
    />,
  );
  fireEvent.click(
    await screen.findByRole("button", { name: "Resume wallet setup" }),
  );
  await screen.findByText(/Your wallet key is registered/);
  expect(
    calls.api.mock.calls.filter((c) => String(c[1]).endsWith("/credential")),
  ).toHaveLength(1);
  expect(calls.sign).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
});
