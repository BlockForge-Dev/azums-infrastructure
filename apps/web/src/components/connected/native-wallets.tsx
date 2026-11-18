import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Fingerprint, RefreshCw, ShieldCheck, Wallet } from "lucide-react";
import {
  createWalletPasskey,
  enrollmentSchema,
  nativeWalletApi,
  walletCapabilities,
  walletList,
  type WalletEnrollment,
} from "@/api/native-wallets";
import { useSession, ErrorNotice } from "./session";

export function NativeWallets() {
  const { org, session, expired } = useSession();
  const cache = useQueryClient();
  const root = [session.user.id, org.environment, org.id, "native-wallets"];
  const storage = `azums-wallet-enrollment:${session.user.id}:${org.environment}:${org.id}`;
  const [enrollmentId, setEnrollmentId] = useState<string>();
  const [reference, setReference] = useState("business_wallet");
  const [error, setError] = useState<unknown>();
  const [busy, setBusy] = useState(false);
  const canWrite = org.permissions.includes("wallets:write");
  useEffect(() => {
    const id = sessionStorage.getItem(storage);
    if (id) setEnrollmentId(id);
  }, [storage]);
  const capabilities = useQuery({
    queryKey: [...root, "capabilities"],
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        "wallets/capabilities",
        walletCapabilities,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
  });
  const wallets = useQuery({
    queryKey: [...root, "wallets"],
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        "wallets",
        walletList,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
  });
  const enrollment = useQuery({
    queryKey: [...root, "enrollment", enrollmentId],
    enabled: !!enrollmentId,
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        `wallet-enrollments/${enrollmentId}`,
        enrollmentSchema,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
    refetchInterval: (query) =>
      ["dispatching", "unknown_outcome"].includes(query.state.data?.state ?? "")
        ? 5000
        : false,
  });
  async function action(work: () => Promise<void>) {
    setBusy(true);
    setError(undefined);
    try {
      await work();
    } catch (e) {
      setError(e);
      if (e instanceof Error && "status" in e && e.status === 401) expired();
    } finally {
      // A lost mutation response still requires an original-record GET. It
      // must not leave a stale enrollment offering another passkey submission.
      await cache.invalidateQueries({ queryKey: root });
      setBusy(false);
    }
  }
  function begin() {
    void action(async () => {
      const keyName = `${storage}:request:${reference}`;
      let key = sessionStorage.getItem(keyName);
      if (!key) {
        key = crypto.randomUUID();
        sessionStorage.setItem(keyName, key);
      }
      const value = await nativeWalletApi(
        org.id,
        "wallet-enrollments",
        enrollmentSchema,
        { customer_reference: reference },
        key,
      );
      sessionStorage.setItem(storage, value.id);
      setEnrollmentId(value.id);
    });
  }
  function connect(value: WalletEnrollment | undefined) {
    if (!value?.creation_options) return;
    // The passkey prompt begins directly from the user's gesture, after the
    // challenge has already arrived. No private credential is read or uploaded.
    const passkey = createWalletPasskey(value.creation_options);
    void action(async () => {
      const credential = await passkey;
      await nativeWalletApi(
        org.id,
        `wallet-enrollments/${value.id}/credential`,
        enrollmentSchema,
        credential,
      );
    });
  }
  function lookup() {
    if (enrollmentId)
      void action(async () => {
        await nativeWalletApi(
          org.id,
          `wallet-enrollments/${enrollmentId}/reconcile`,
          enrollmentSchema,
          {},
        );
      });
  }
  function refresh(id: string) {
    void action(async () => {
      await nativeWalletApi(org.id, `wallets/${id}/reconcile`, walletList, {});
    });
  }
  return (
    <>
      <header className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <p className="text-sm text-muted-foreground">
            Customer-controlled wallets
          </p>
          <h1>Wallets</h1>
        </div>
        <span className="rounded-full border px-3 py-1 text-sm">
          {org.environment === "staging" ? "Test networks" : org.environment}
        </span>
      </header>
      <ErrorNotice
        error={error ?? capabilities.error ?? wallets.error ?? enrollment.error}
      />
      <section className="panel flex items-start gap-3">
        <ShieldCheck
          className="mt-1 shrink-0 text-primary"
          aria-hidden="true"
        />
        <div>
          <h2>Your passkey authorizes wallet actions</h2>
          <p>
            Azums does not receive your wallet credential. Keep your passkey
            available: platform email recovery cannot replace it.
          </p>
        </div>
      </section>
      {wallets.isPending && <p role="status">Loading wallet records…</p>}
      {wallets.data && wallets.data.wallets.length === 0 && (
        <section className="panel">
          <Wallet className="mb-3 text-primary" aria-hidden="true" />
          <h2>Connect your first wallet owner</h2>
          <p>
            Create a separate signing passkey for this business. Your existing
            Azums login stays in place.
          </p>
        </section>
      )}
      {canWrite && (
        <section className="panel">
          <h2>Wallet owner enrollment</h2>
          {!capabilities.data?.provisioning_available && (
            <p>
              New enrollment requires an approved provider provisioning window.
              Existing wallet records remain available.
            </p>
          )}
          {!enrollmentId && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                begin();
              }}
            >
              <label className="block">
                Customer reference
                <input
                  className="mt-2 block w-full rounded-lg border bg-transparent px-3 py-2"
                  value={reference}
                  onChange={(e) => setReference(e.target.value)}
                  required
                  minLength={2}
                  maxLength={80}
                  pattern="[A-Za-z0-9_-]+"
                />
              </label>
              <button
                className="mt-4"
                disabled={busy || !capabilities.data?.provisioning_available}
              >
                Start wallet enrollment
              </button>
            </form>
          )}
          {enrollment.isPending && enrollmentId && (
            <p role="status">Looking up your original enrollment…</p>
          )}
          {enrollment.data && (
            <div className="space-y-3">
              <p>
                <strong>{enrollment.data.customer_reference}</strong> ·{" "}
                {enrollment.data.state.replaceAll("_", " ")}
              </p>
              {enrollment.data.state === "awaiting_credential" &&
                enrollment.data.unexpired && (
                  <button
                    disabled={busy}
                    onClick={() => connect(enrollment.data)}
                  >
                    <Fingerprint
                      className="mr-2 inline h-4 w-4"
                      aria-hidden="true"
                    />
                    Create wallet passkey
                  </button>
                )}
              {["dispatching", "unknown_outcome"].includes(
                enrollment.data.state,
              ) && (
                <>
                  <p>
                    The original provider request is unresolved. Lookup checks
                    that request; it does not create another wallet.
                  </p>
                  <button disabled={busy} onClick={lookup}>
                    Look up original request
                  </button>
                </>
              )}
              {enrollment.data.state === "connected" && (
                <p className="text-primary">
                  Customer root and platform signing restrictions verified. Your
                  accounts are listed below.
                </p>
              )}
              {enrollment.data.state === "quarantined" && (
                <p role="alert">
                  Wallet control requires review. New wallet actions are paused.
                </p>
              )}
              {(["expired", "cancelled_authorization"].includes(
                enrollment.data.state,
              ) ||
                (enrollment.data.state === "awaiting_credential" &&
                  !enrollment.data.unexpired)) && (
                <button
                  disabled={busy}
                  onClick={() => {
                    sessionStorage.removeItem(storage);
                    sessionStorage.removeItem(
                      `${storage}:request:${enrollment.data?.customer_reference}`,
                    );
                    setEnrollmentId(undefined);
                  }}
                >
                  Start a new enrollment
                </button>
              )}
            </div>
          )}
        </section>
      )}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
        {wallets.data?.wallets.map((wallet) => (
          <section className="panel" key={wallet.id}>
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2>{wallet.customer_reference}</h2>
                <p>
                  {wallet.network === "solana_devnet"
                    ? "Solana Devnet"
                    : "Base Sepolia"}{" "}
                  · {wallet.state}
                </p>
              </div>
              <Wallet className="text-primary" aria-hidden="true" />
            </div>
            <p className="mt-3 break-all rounded-lg border bg-muted/30 p-3 font-mono text-xs">
              {wallet.address}
            </p>
            <div className="my-4 space-y-3">
              {wallet.observation ? (
                wallet.observation.assets.map((asset) => (
                  <div
                    key={asset.symbol}
                    className="flex items-center justify-between gap-4"
                  >
                    <span>{asset.symbol}</span>
                    <strong className="break-all font-mono">
                      {asset.decimal}
                    </strong>
                  </div>
                ))
              ) : (
                <p>Balance not observed yet. Refresh to query the network.</p>
              )}
            </div>
            {wallet.observed_at && (
              <p className="text-xs text-muted-foreground">
                Last observation:{" "}
                {new Date(wallet.observed_at).toLocaleString()}. Reported
                finalized by Alchemy. An observation does not establish
                spendable funds.
              </p>
            )}
            {canWrite && (
              <button
                className="mt-4"
                disabled={busy || wallet.state !== "connected"}
                onClick={() => refresh(wallet.id)}
              >
                <RefreshCw className="mr-2 inline h-4 w-4" aria-hidden="true" />
                Refresh balances
              </button>
            )}
          </section>
        ))}
      </div>
    </>
  );
}
