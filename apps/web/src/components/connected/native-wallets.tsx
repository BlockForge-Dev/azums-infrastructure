import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Fingerprint,
  RefreshCw,
  ShieldCheck,
  Wallet,
  Plus,
  Download,
  Search,
  List,
  LayoutGrid,
  ChevronRight,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import {
  PageHeader,
  MetricCard,
  NetworkIcon,
  EmptyState,
} from "./design-primitives";
import {
  createWalletPasskey,
  enrollmentSchema,
  nativeWalletApi,
  walletCapabilities,
  walletList,
  walletCsv,
  walletCredentialSchema,
  pendingWalletEnrollments,
  walletObservationStatus,
  walletUsdcBalance,
  type WalletEnrollment,
} from "@/api/native-wallets";
import { formatUnits } from "@/api/amounts";
import { useSession, ErrorNotice } from "./session";

export function NativeWallets() {
  const { org, session, expired } = useSession();
  const cache = useQueryClient();
  const root = [session.user.id, org.environment, org.id, "native-wallets"];
  const storage = `azums-wallet-enrollment:${session.user.id}:${org.environment}:${org.id}`;
  const [enrollmentId, setEnrollmentId] = useState<string>();
  const [pendingReference, setPendingReference] = useState<string>();
  const [savedCredential, setSavedCredential] = useState(false);
  const [reference, setReference] = useState("business_wallet");
  const [error, setError] = useState<unknown>();
  const [busy, setBusy] = useState(false);
  const [setupOpen, setSetupOpen] = useState(false);
  const [view, setView] = useState<"list" | "grid">("list");
  const [search, setSearch] = useState("");
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 30000);
    return () => clearInterval(timer);
  }, []);
  const canWrite = org.permissions.includes("wallets:write");
  useEffect(() => {
    const id = sessionStorage.getItem(storage);
    if (id) setEnrollmentId(id);
    const pending = sessionStorage.getItem(`${storage}:pending-reference`);
    if (pending) setPendingReference(pending);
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
  const pending = useQuery({
    queryKey: [...root, "pending-setups"],
    enabled: canWrite,
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        "wallet-enrollments",
        pendingWalletEnrollments,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
    refetchInterval: 30000,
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
    refetchInterval: 30000,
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
      ["awaiting_manual_approval", "dispatching", "unknown_outcome"].includes(
        query.state.data?.state ?? "",
      )
        ? 5000
        : false,
  });
  useEffect(() => {
    if (!enrollmentId) return;
    const key = `${storage}:public-attestation:${enrollmentId}`;
    const value = enrollment.data;
    if (value && value.state !== "awaiting_credential") {
      // Only the public enrollment attestation was retained. No signing key or
      // transaction assertion is ever stored here.
      sessionStorage.removeItem(key);
      setSavedCredential(false);
    } else setSavedCredential(sessionStorage.getItem(key) !== null);
  }, [storage, enrollmentId, enrollment.data]);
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
  function begin(originalReference = reference) {
    void action(async () => {
      const keyName = `${storage}:request:${originalReference}`;
      let key = sessionStorage.getItem(keyName);
      if (!key) {
        key = crypto.randomUUID();
        sessionStorage.setItem(keyName, key);
      }
      sessionStorage.setItem(`${storage}:pending-reference`, originalReference);
      setPendingReference(originalReference);
      const value = await nativeWalletApi(
        org.id,
        "wallet-enrollments",
        enrollmentSchema,
        { customer_reference: originalReference },
        key,
      );
      sessionStorage.setItem(storage, value.id);
      setEnrollmentId(value.id);
      sessionStorage.removeItem(`${storage}:pending-reference`);
      setPendingReference(undefined);
    });
  }
  function connect(value: WalletEnrollment | undefined) {
    if (!value?.creation_options) return;
    // The passkey prompt begins directly from the user's gesture, after the
    // challenge has already arrived. No private credential is read or uploaded.
    const key = `${storage}:public-attestation:${value.id}`;
    const retained = sessionStorage.getItem(key);
    const options = value.creation_options;
    // Recovery submits the exact original public attestation. It cannot open a
    // second passkey prompt after a lost server response.
    const passkey = retained ? undefined : createWalletPasskey(options);
    void action(async () => {
      const credential = walletCredentialSchema.parse(
        retained
          ? (() => {
              const saved = JSON.parse(retained);
              if (saved.challenge !== options.challenge)
                throw Error("Your original wallet setup needs a status check.");
              return saved.credential;
            })()
          : await passkey,
      );
      sessionStorage.setItem(
        key,
        JSON.stringify({ challenge: options.challenge, credential }),
      );
      setSavedCredential(true);
      await nativeWalletApi(
        org.id,
        `wallet-enrollments/${value.id}/credential`,
        enrollmentSchema,
        credential,
      );
      sessionStorage.removeItem(key);
      setSavedCredential(false);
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
  const rows = wallets.data?.wallets.filter((w) =>
    `${w.customer_reference} ${w.address} ${w.network}`
      .toLowerCase()
      .includes(search.toLowerCase()),
  );
  const connected = wallets.data?.wallets.filter(
    (w) => w.state === "connected",
  ).length;
  const needsReview = wallets.data?.wallets.filter(
    (w) => w.state === "quarantined",
  ).length;
  const recent = (wallets.data?.wallets ?? []).filter(
    (w) => walletObservationStatus(w, now) === "Recently observed",
  );
  const observed = recent.flatMap(
    (w) =>
      w.observation?.assets.filter(
        (a) => a.symbol === "USDC" && a.decimals === 6,
      ) ?? [],
  );
  function exportRows() {
    if (!rows) return;
    const url = URL.createObjectURL(
      new Blob([walletCsv(rows)], { type: "text/csv;charset=utf-8" }),
    );
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `azums-${org.environment}-wallet-accounts.csv`;
    anchor.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  return (
    <>
      <PageHeader
        eyebrow="CUSTOMER-CONTROLLED INFRASTRUCTURE"
        title="Wallets"
        description="Your wallet infrastructure, organized in one place."
        actions={
          <>
            <Button
              variant="outline"
              disabled={!wallets.data}
              onClick={exportRows}
              title="Export the currently loaded and filtered wallet accounts (up to 200)"
            >
              <Download />
              Export
            </Button>
            {canWrite && (
              <Button onClick={() => setSetupOpen(true)}>
                <Plus />
                Create wallet
              </Button>
            )}
          </>
        }
      />
      <div className="metrics-grid wallet-metrics">
        <MetricCard
          label="Observed USDC"
          value={
            observed.length
              ? formatUnits(
                  observed
                    .reduce((sum, a) => sum + BigInt(a.raw), 0n)
                    .toString(),
                  6,
                )
              : "?"
          }
          icon={<Wallet />}
          footnote={`Recent testnet observations · ${observed.length} of ${wallets.data?.wallets.length ?? 0} listed accounts`}
        />
        <MetricCard
          label="Wallet accounts"
          value={connected === undefined ? "Loading..." : String(connected)}
          icon={<ShieldCheck />}
          footnote="Customer-owned network accounts"
        />
        <MetricCard
          label="Needs attention"
          value={needsReview === undefined ? "Loading..." : String(needsReview)}
          icon={<RefreshCw />}
          footnote="Wallet control reviews"
        />
      </div>
      <ErrorNotice
        error={
          setupOpen
            ? undefined
            : (error ?? capabilities.error ?? wallets.error ?? enrollment.error)
        }
      />
      <div className="section-heading">
        <div>
          <h2>All wallets</h2>
          {wallets.data && (
            <span className="section-count">{wallets.data.wallets.length}</span>
          )}
        </div>
        <div className="design-wallet-toolbar">
          <div className="search-field">
            <Search size={14} />
            <input
              aria-label="Search wallets"
              placeholder="Search wallets..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>
          <div className="view-toggle">
            <Button
              variant="ghost"
              size="icon"
              aria-label="List view"
              aria-pressed={view === "list"}
              onClick={() => setView("list")}
            >
              <List size={15} />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Grid view"
              aria-pressed={view === "grid"}
              onClick={() => setView("grid")}
            >
              <LayoutGrid size={15} />
            </Button>
          </div>
        </div>
      </div>
      <section className="panel">
        <div className="filter-bar design-filter">
          <Button variant="ghost" className="selected" aria-pressed>
            All wallets
          </Button>
          <span>
            <ShieldCheck size={12} />
            Customer-controlled
          </span>
        </div>
        {wallets.isPending ? (
          <EmptyState
            title="Loading your wallets"
            description="Retrieving your organization's wallet records."
          />
        ) : rows?.length === 0 ? (
          <EmptyState
            title={
              search ? "No matching wallets" : "Your first wallet starts here"
            }
            description={
              search
                ? "Try another wallet reference or address."
                : "Connect a customer-owned wallet and manage its real addresses and balances here."
            }
            action={
              canWrite && !search ? (
                <Button variant="outline" onClick={() => setSetupOpen(true)}>
                  <Plus size={14} />
                  Set up a wallet
                </Button>
              ) : undefined
            }
          />
        ) : view === "list" ? (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  {[
                    "Wallet",
                    "Balance",
                    "Network",
                    "Status",
                    "Last observed",
                    "",
                  ].map((v, i) => (
                    <th key={i}>{v}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {rows?.map((w) => (
                  <tr key={w.id}>
                    <td>
                      <div className="table-identity">
                        <NetworkIcon network={w.network} />
                        <div>
                          <strong>{w.customer_reference}</strong>
                          <span className="table-subtitle" title={w.address}>
                            {w.address.slice(0, 9)}...{w.address.slice(-6)}
                          </span>
                        </div>
                      </div>
                    </td>
                    <td>
                      {walletUsdcBalance(w)}
                      <span className="table-subtitle">
                        USDC · {walletObservationStatus(w, now)}
                      </span>
                    </td>
                    <td>
                      {w.network === "base_sepolia"
                        ? "Base Sepolia"
                        : "Solana Devnet"}
                    </td>
                    <td>
                      <span
                        className={`status-badge ${w.state === "connected" ? "status-good" : "status-warning"}`}
                      >
                        {w.state === "connected" ? "Connected" : "Needs review"}
                      </span>
                    </td>
                    <td className="table-time">
                      {w.observed_at
                        ? new Date(w.observed_at).toLocaleString()
                        : "Not observed"}
                    </td>
                    <td>
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Refresh ${w.customer_reference}`}
                        disabled={busy || !canWrite || w.state !== "connected"}
                        onClick={() => refresh(w.id)}
                      >
                        <RefreshCw size={15} />
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="wallet-grid design-wallet-grid">
            {rows?.map((w) => (
              <article className="wallet-card" key={w.id}>
                <div className="panel-heading">
                  <NetworkIcon network={w.network} />
                  <span className="design-muted-tag">{w.state}</span>
                </div>
                <h3>{w.customer_reference}</h3>
                <p className="table-subtitle" title={w.address}>
                  {w.address.slice(0, 12)}...{w.address.slice(-8)}
                </p>
                <div className="metric-value">
                  {walletUsdcBalance(w)}
                  <small> USDC</small>
                </div>
                <p className="table-subtitle">
                  {walletObservationStatus(w, now)}
                </p>
                <Button
                  variant="ghost"
                  disabled={busy || !canWrite || w.state !== "connected"}
                  onClick={() => refresh(w.id)}
                >
                  Refresh balances
                  <ChevronRight size={13} />
                </Button>
              </article>
            ))}
          </div>
        )}
      </section>
      <div className="design-wallet-security">
        <ShieldCheck size={14} />
        <span>
          Your passkey authorizes wallet actions. Azums never receives your
          signing credential.
        </span>
        {enrollmentId && (
          <Button variant="link" onClick={() => setSetupOpen(true)}>
            View original setup
          </Button>
        )}
      </div>
      <Dialog open={setupOpen} onOpenChange={setSetupOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Set up a customer-owned wallet</DialogTitle>
            <DialogDescription>
              Secure this business wallet with your own passkey. Your Azums
              account and wallet approval are separate.
            </DialogDescription>
          </DialogHeader>
          {canWrite && (
            <section className="wallet-enrollment-content">
              <ErrorNotice
                error={
                  error ||
                  enrollment.error ||
                  capabilities.error ||
                  pending.error
                }
              />
              {!enrollmentId && !!pending.data?.enrollments.length && (
                <div className="space-y-3">
                  <p>
                    Your wallet setup is saved. Continue an existing request.
                  </p>
                  {pending.data.enrollments.map((value) => (
                    <Button
                      key={value.id}
                      variant="outline"
                      disabled={busy}
                      onClick={() => {
                        sessionStorage.setItem(storage, value.id);
                        setEnrollmentId(value.id);
                        sessionStorage.removeItem(
                          `${storage}:pending-reference`,
                        );
                        setPendingReference(undefined);
                      }}
                    >
                      Continue {value.customer_reference}
                    </Button>
                  ))}
                </div>
              )}
              {!capabilities.data?.provisioning_available &&
                !capabilities.data?.manual_enrollment_available && (
                  <p>
                    Wallet setup is not available for this workspace yet. You
                    can still view existing wallet records.
                  </p>
                )}
              {capabilities.data?.manual_enrollment_available && (
                <p>
                  Create your wallet passkey first. Wallet creation then
                  requires a separate device approval.
                </p>
              )}
              {!enrollmentId && pendingReference && (
                <div className="space-y-3">
                  <p role="status">
                    Your original wallet setup needs a status check.
                  </p>
                  <Button
                    disabled={busy}
                    onClick={() => begin(pendingReference)}
                  >
                    Find my wallet setup
                  </Button>
                </div>
              )}
              {!enrollmentId && !pendingReference && pending.isPending && (
                <p role="status">Checking your saved wallet setup...</p>
              )}
              {!enrollmentId && pending.isError && (
                <Button
                  variant="outline"
                  disabled={busy || pending.isFetching}
                  onClick={() => void pending.refetch()}
                >
                  Check saved wallet setup
                </Button>
              )}
              {!enrollmentId &&
                !pendingReference &&
                pending.isSuccess &&
                pending.data.enrollments.length === 0 && (
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      begin();
                    }}
                  >
                    <label className="block">
                      Wallet reference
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
                      disabled={
                        busy ||
                        !(
                          capabilities.data?.provisioning_available ||
                          capabilities.data?.manual_enrollment_available
                        )
                      }
                    >
                      Continue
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
                    {
                      (
                        {
                          awaiting_credential: "Passkey required",
                          awaiting_manual_approval: "Awaiting wallet approval",
                          dispatching: "Setting up your wallet",
                          unknown_outcome: "Checking your original request",
                          connected: "Connected",
                          quarantined: "Needs review",
                          expired: "Setup expired",
                          cancelled_authorization: "Setup cancelled",
                        } as const
                      )[enrollment.data.state]
                    }
                  </p>
                  {enrollment.data.state === "awaiting_credential" &&
                    enrollment.data.unexpired && (
                      <>
                        <p>
                          Save your passkey in a passkey manager you can
                          recover. Azums cannot replace it or move funds for
                          you.
                        </p>
                        <button
                          disabled={busy}
                          onClick={() => connect(enrollment.data)}
                        >
                          <Fingerprint
                            className="mr-2 inline h-4 w-4"
                            aria-hidden="true"
                          />
                          {savedCredential
                            ? "Continue original setup"
                            : "Create wallet passkey"}
                        </button>
                      </>
                    )}
                  {["dispatching", "unknown_outcome"].includes(
                    enrollment.data.state,
                  ) && (
                    <>
                      <p>
                        The original provider request is unresolved. Lookup
                        checks that request; it does not create another wallet.
                      </p>
                      <button disabled={busy} onClick={lookup}>
                        Look up original request
                      </button>
                    </>
                  )}
                  {enrollment.data.state === "awaiting_manual_approval" && (
                    <>
                      <p role="status">
                        Your passkey is ready. Your wallet will appear here
                        after the separate approval and ownership checks are
                        complete. No transfer has been authorized.
                      </p>
                      <Button
                        variant="outline"
                        disabled={busy}
                        onClick={lookup}
                      >
                        Check wallet approval
                      </Button>
                    </>
                  )}
                  {enrollment.data.state === "connected" && (
                    <p className="text-primary">
                      Your customer-owned wallet is connected. Your accounts are
                      ready to view.
                    </p>
                  )}
                  {enrollment.data.state === "quarantined" && (
                    <p role="alert">
                      Wallet control requires review. New wallet actions are
                      paused.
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
                      {capabilities.data?.provisioning_available ||
                      capabilities.data?.manual_enrollment_available
                        ? "Start a new setup"
                        : "Close setup"}
                    </button>
                  )}
                </div>
              )}
            </section>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}
