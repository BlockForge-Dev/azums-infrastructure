import { useState, type FormEvent, type ReactNode } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ArrowDownLeft,
  ArrowUpRight,
  Plus,
  RefreshCw,
  ShieldCheck,
  Link as LinkIcon,
} from "lucide-react";
import {
  nativeCall,
  usdcRaw,
  type Collection,
  type Order,
  type Transfer,
} from "@/api/native-financial";
import {
  nativeWalletApi,
  walletList,
  walletAssertion,
} from "@/api/native-wallets";
import { formatUnits } from "@/api/amounts";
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
  EmptyState,
  NetworkIcon,
} from "./design-primitives";
import { useSession, ErrorNotice } from "./session";
import { ServiceGuide } from "./service-guide";
import { NativeBatches } from "./native-batches";

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="grid gap-2 text-sm font-medium">
      {label}
      {children}
    </label>
  );
}
function formValue(form: FormData, name: string) {
  return String(form.get(name) ?? "").trim();
}
function status(value: string) {
  return value.replaceAll("_", " ");
}
function usePayments() {
  const { org, session, pending } = useSession();
  const cache = useQueryClient();
  const root = [
    session.user.id,
    org.environment,
    org.id,
    [...org.permissions].sort().join(","),
    "native-financial",
  ];
  const can = (scope: string) => org.permissions.includes(scope);
  const wallets = useQuery({
    queryKey: [...root, "wallets"],
    enabled: can("wallets:read"),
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
  const connected =
    wallets.data?.wallets.filter((w) => w.state === "connected") ?? [];
  async function original(operation: string, body: unknown) {
    const fingerprint = await pending.fingerprint(org.id, operation, {}, body);
    const key = pending.original(fingerprint) ?? crypto.randomUUID();
    pending.retain(fingerprint, key);
    return key;
  }
  const refresh = () => cache.invalidateQueries({ queryKey: root });
  return { org, root, can, wallets, connected, original, refresh };
}

export function NativeCollections({
  checkout = false,
}: {
  checkout?: boolean;
}) {
  const p = usePayments();
  const { org, root, can } = p;
  const [open, setOpen] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const [notice, setNotice] = useState("");
  const [observe, setObserve] = useState<Collection>();
  const collections = useQuery({
    queryKey: [...root, "collections"],
    enabled: can("collections:read"),
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_collections",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 30000,
  });
  const orders = useQuery({
    queryKey: [...root, "orders"],
    enabled: can("orders:read"),
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_orders",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 10000,
  });
  const available =
    collections.data?.collections.filter(
      (c) =>
        c.verified_deposits === 0 &&
        !orders.data?.orders.some((o) => o.collection_id === c.id),
    ) ?? [];
  const ready = checkout
    ? available.length > 0 && !orders.isError
    : p.connected.length > 0;
  async function create(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = e.currentTarget,
      data = new FormData(form);
    setBusy(true);
    setError(undefined);
    setNotice("");
    try {
      if (checkout) {
        const body = {
          collection_id: formValue(data, "collection"),
          merchant_reference: formValue(data, "reference"),
          title: formValue(data, "title"),
          amount_raw: usdcRaw(formValue(data, "amount")),
          expires_in_seconds: Number(formValue(data, "expiry")),
        };
        await nativeCall(
          "post_v1_organizations_org_native_orders",
          { org: org.id },
          { body, key: await p.original("create-native-order", body) },
        );
        setNotice("Checkout created. Open its payment link below.");
      } else {
        const body = {
          wallet_id: formValue(data, "wallet"),
          token_account: formValue(data, "token_account") || null,
        };
        await nativeCall(
          "post_v1_organizations_org_native_collections",
          { org: org.id },
          { body, key: await p.original("register-native-collection", body) },
        );
        setNotice(
          "Receiving account verified and registered. Monitoring starts automatically.",
        );
      }
      form.reset();
      setOpen(false);
      await p.refresh();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  async function lookup(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!observe) return;
    setBusy(true);
    setError(undefined);
    const transaction_id = formValue(
      new FormData(e.currentTarget),
      "transaction",
    );
    try {
      await nativeCall(
        "post_v1_organizations_org_native_collections_id_observe",
        { org: org.id, id: observe.id },
        { body: { transaction_id } },
      );
      setObserve(undefined);
      setNotice("Finalized transfer evidence checked.");
      await p.refresh();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  const total = collections.data?.collections.reduce(
    (n, c) => n + BigInt(c.received_raw),
    0n,
  );
  return (
    <>
      <PageHeader
        eyebrow="Payments"
        title={checkout ? "Checkout" : "Collections"}
        description={
          checkout
            ? "Create a USDC payment link with a dedicated receiving destination."
            : "Verify customer-controlled receiving accounts and track finalized USDC transfers."
        }
        actions={
          <>
            <Button variant="outline" onClick={() => void p.refresh()}>
              <RefreshCw size={16} />
              Refresh
            </Button>
            {can(checkout ? "orders:write" : "collections:write") && (
              <Button
                onClick={() => {
                  setOpen(true);
                  setError(undefined);
                }}
              >
                <Plus size={16} />
                {checkout ? "Create checkout" : "Add receiving account"}
              </Button>
            )}
          </>
        }
      />
      <ErrorNotice
        error={error ?? (checkout ? orders.error : collections.error)}
      />
      {notice && (
        <p role="status" className="connected-notice">
          {notice}
        </p>
      )}
      <div className="metrics-grid">
        <MetricCard
          label={checkout ? "Payment links" : "Receiving accounts"}
          value={String(
            (checkout
              ? orders.data?.orders.length
              : collections.data?.collections.length) ?? "—",
          )}
          icon={<LinkIcon size={18} />}
          footnote="Latest 100 records"
        />
        <MetricCard
          label="Observed USDC"
          value={total === undefined ? "—" : formatUnits(total.toString(), 6)}
          icon={<ArrowDownLeft size={18} />}
          footnote="Testnet finalized observations"
        />
      </div>
      <section className="panel">
        {(checkout ? orders.isPending : collections.isPending) ? (
          <p role="status">Loading records...</p>
        ) : checkout ? (
          <OrderTable orders={orders.data?.orders ?? []} />
        ) : !collections.data?.collections.length ? (
          <EmptyState
            title="No receiving accounts yet"
            description="Connect your customer-controlled wallet, then register its existing USDC receiving account."
            action={<a href="/app/wallets">Open wallets</a>}
          />
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Network</th>
                  <th>Receiving address</th>
                  <th>Received</th>
                  <th>Monitoring</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {collections.data.collections.map((c) => (
                  <tr key={c.id}>
                    <td>
                      <NetworkIcon network={c.network} small />
                      {c.network === "base_sepolia"
                        ? "Base Sepolia"
                        : "Solana Devnet"}
                    </td>
                    <td className="max-w-64 break-all font-mono text-xs">
                      {c.receiving_address}
                    </td>
                    <td>{formatUnits(c.received_raw, 6)} USDC</td>
                    <td>{status(c.monitoring_status)}</td>
                    <td>
                      {can("collections:write") && (
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => {
                            setObserve(c);
                            setError(undefined);
                          }}
                        >
                          Check transaction
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {checkout ? "Create checkout" : "Add receiving account"}
            </DialogTitle>
            <DialogDescription>
              {checkout
                ? "Each checkout keeps its own destination permanently. Amounts are exact USDC units."
                : "Azums verifies the wallet and token account with its providers. This grants no signing permission."}
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error ?? p.wallets.error} />
          {!ready ? (
            <EmptyState
              title={
                checkout
                  ? "A fresh receiving account is required"
                  : "Connect a wallet first"
              }
              description={
                checkout
                  ? "Add an unused receiving account in Collections before creating this payment link."
                  : "No connected customer wallet is available in this workspace."
              }
              action={
                <a href={checkout ? "/app/collections" : "/app/wallets"}>
                  {checkout ? "Open collections" : "Open wallets"}
                </a>
              }
            />
          ) : (
            <form className="grid gap-4" onSubmit={(e) => void create(e)}>
              {checkout ? (
                <>
                  <Field label="Receiving account">
                    <select name="collection" required>
                      {available.map((c) => (
                        <option key={c.id} value={c.id}>
                          {c.network} · {c.receiving_address}
                        </option>
                      ))}
                    </select>
                  </Field>
                  <Field label="Reference">
                    <input name="reference" maxLength={80} required />
                  </Field>
                  <Field label="Title">
                    <input name="title" maxLength={120} required />
                  </Field>
                  <Field label="Amount (USDC)">
                    <input
                      name="amount"
                      inputMode="decimal"
                      pattern="(0|[1-9][0-9]*)(\.[0-9]{1,6})?"
                      placeholder="1.000001"
                      required
                    />
                  </Field>
                  <Field label="Expires after">
                    <select name="expiry">
                      <option value="900">15 minutes</option>
                      <option value="3600">1 hour</option>
                      <option value="86400">24 hours</option>
                    </select>
                  </Field>
                </>
              ) : (
                <>
                  <Field label="Wallet">
                    <select name="wallet" required>
                      {p.connected.map((w) => (
                        <option key={w.id} value={w.id}>
                          {w.customer_reference} · {w.network}
                        </option>
                      ))}
                    </select>
                  </Field>
                  <Field label="Solana USDC token account (leave blank for Base)">
                    <input name="token_account" autoComplete="off" />
                  </Field>
                </>
              )}
              <Button disabled={busy} type="submit">
                {busy
                  ? "Checking..."
                  : checkout
                    ? "Create payment link"
                    : "Verify receiving account"}
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
      <Dialog
        open={!!observe}
        onOpenChange={(value) => {
          if (!value) setObserve(undefined);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Check original transaction</DialogTitle>
            <DialogDescription>
              Paste its transaction hash or Solana signature. Status is verified
              through the network.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          <form onSubmit={(e) => void lookup(e)} className="grid gap-4">
            <Field label="Transaction ID">
              <input name="transaction" required autoComplete="off" />
            </Field>
            <Button type="submit" disabled={busy}>
              Verify finalized transfer
            </Button>
          </form>
        </DialogContent>
      </Dialog>
      <ServiceGuide service={checkout ? "checkout" : "collections"} />
    </>
  );
}
function OrderTable({ orders }: { orders: Order[] }) {
  return orders.length ? (
    <div className="table-scroll">
      <table className="data-table">
        <thead>
          <tr>
            <th>Reference</th>
            <th>Amount</th>
            <th>Received</th>
            <th>Status</th>
            <th>Payment link</th>
          </tr>
        </thead>
        <tbody>
          {orders.map((o) => (
            <tr key={o.id}>
              <td>
                {o.merchant_reference}
                <p className="text-muted-foreground text-xs">{o.title}</p>
              </td>
              <td>{formatUnits(o.amount_raw, 6)} USDC</td>
              <td>{formatUnits(o.finalized_on_time_raw, 6)} USDC</td>
              <td>{status(o.state)}</td>
              <td>
                <a
                  href={o.checkout_path}
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  Open checkout
                </a>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  ) : (
    <EmptyState
      title="No payment links yet"
      description="Create a checkout using a verified, unused receiving account."
    />
  );
}

export function NativePayouts() {
  const p = usePayments(),
    { org, root, can } = p;
  const [open, setOpen] = useState(false),
    [policyOpen, setPolicyOpen] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const [review, setReview] = useState<Transfer>();
  const transfers = useQuery({
    queryKey: [...root, "payouts"],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_payouts",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 15000,
  });
  const policy = useQuery({
    queryKey: [...root, "policy"],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_policy",
        { org: org.id },
        { signal },
      ),
    retry: false,
  });
  async function create(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = e.currentTarget,
      data = new FormData(form);
    setError(undefined);
    setBusy(true);
    try {
      const body = {
        wallet_id: formValue(data, "wallet"),
        merchant_reference: formValue(data, "reference"),
        recipient: formValue(data, "recipient"),
        amount_raw: usdcRaw(formValue(data, "amount")),
        max_fee_raw: formValue(data, "fee"),
        source_token_account: formValue(data, "source") || null,
        destination_token_account: formValue(data, "destination") || null,
      };
      await nativeCall(
        "post_v1_organizations_org_native_payouts",
        { org: org.id },
        { body, key: await p.original("create-native-payout", body) },
      );
      form.reset();
      setOpen(false);
      await p.refresh();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  async function changePolicy(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = e.currentTarget,
      data = new FormData(form);
    setError(undefined);
    setBusy(true);
    try {
      await nativeCall(
        "post_v1_organizations_org_native_policy",
        { org: org.id },
        {
          body: {
            expected_revision: policy.data?.policy?.revision ?? 0,
            enabled: data.get("enabled") === "on",
            max_operation_raw: usdcRaw(formValue(data, "max")),
            max_daily_raw: usdcRaw(formValue(data, "daily")),
            recipients: formValue(data, "recipients")
              .split(/\s+/)
              .filter(Boolean),
            wallet_ids: data.getAll("wallet").map(String),
            testnet_unscreened_acknowledged: true,
            valid_for_seconds: 3600,
          },
        },
      );
      setPolicyOpen(false);
      await p.refresh();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  async function action(
    t: Transfer,
    action: "sign" | "dispatch" | "reconcile" | "cancel" | "signing",
  ) {
    setBusy(true);
    setError(undefined);
    try {
      const params = { org: org.id, id: t.id };
      if (action === "sign") {
        const request = await nativeCall(
          "get_v1_organizations_org_native_payouts_id_signing-request",
          params,
        );
        const body = await walletAssertion(
          request.original_body,
          request.credential_id,
          request.rp_id,
        );
        await nativeCall(
          "post_v1_organizations_org_native_payouts_id_sign",
          params,
          { body },
        );
      } else if (action === "signing")
        await nativeCall(
          "post_v1_organizations_org_native_payouts_id_signing-reconcile",
          params,
          { body: {} },
        );
      else if (action === "dispatch")
        await nativeCall(
          "post_v1_organizations_org_native_payouts_id_dispatch",
          params,
          { body: {} },
        );
      else if (action === "reconcile")
        await nativeCall(
          "post_v1_organizations_org_native_payouts_id_reconcile",
          params,
          { body: {} },
        );
      else
        await nativeCall(
          "post_v1_organizations_org_native_payouts_id_cancel",
          params,
          { body: {} },
        );
      setReview(undefined);
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
      await p.refresh();
    }
  }
  return (
    <>
      <PageHeader
        eyebrow="Payments"
        title="Payouts"
        description="Prepare an exact USDC transfer, review its limits, and approve with your wallet passkey."
        actions={
          <>
            <Button variant="outline" onClick={() => void p.refresh()}>
              <RefreshCw size={16} />
              Refresh
            </Button>
            {can("payouts:approve") && (
              <Button
                variant="outline"
                onClick={() => {
                  setError(undefined);
                  setPolicyOpen(true);
                }}
              >
                <ShieldCheck size={16} />
                Transfer policy
              </Button>
            )}
            {can("payouts:write") && (
              <Button
                onClick={() => {
                  setError(undefined);
                  setOpen(true);
                }}
              >
                <Plus size={16} />
                Create payout
              </Button>
            )}
          </>
        }
      />
      <ErrorNotice error={error ?? transfers.error ?? policy.error} />
      {transfers.data && !transfers.data.dispatch_enabled && (
        <div className="connected-notice">
          Network submission is awaiting operator activation. You can review
          transfer records and limits.
        </div>
      )}
      <div className="metrics-grid">
        <MetricCard
          label="Transfers"
          value={String(transfers.data?.transfers.length ?? "—")}
          footnote="Latest 100 original intents"
          icon={<ArrowUpRight size={18} />}
        />
        <MetricCard
          label="Transfer policy"
          value={
            policy.data
              ? policy.data.policy?.enabled
                ? "Active"
                : "Paused"
              : "—"
          }
          footnote={
            policy.data?.policy
              ? `Version ${policy.data.policy.revision}`
              : "Configure before creating a payout"
          }
          icon={<ShieldCheck size={18} />}
        />
      </div>
      <section className="panel">
        {transfers.isPending ? (
          <p role="status">Loading payouts...</p>
        ) : !transfers.data?.transfers.length ? (
          <EmptyState
            title="No payouts yet"
            description="Connect your wallet and set an explicit transfer policy before creating a payout."
            action={<a href="/app/wallets">Open wallets</a>}
          />
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Reference</th>
                  <th>Recipient</th>
                  <th>Amount</th>
                  <th>Status</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {transfers.data.transfers.map((t) => (
                  <tr key={t.id}>
                    <td>{t.merchant_reference}</td>
                    <td className="max-w-64 break-all font-mono text-xs">
                      {t.recipient}
                    </td>
                    <td>{formatUnits(t.amount_raw, 6)} USDC</td>
                    <td>{status(t.state)}</td>
                    <td>
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => {
                          setError(undefined);
                          setReview(t);
                        }}
                      >
                        Review
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Create payout</DialogTitle>
            <DialogDescription>
              Testnet USDC only. Creating a request does not sign or send it.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          {!p.connected.length ? (
            <EmptyState
              title="Connect a wallet first"
              description="Your customer-controlled wallet signs the exact transfer."
              action={<a href="/app/wallets">Open wallets</a>}
            />
          ) : (
            <form onSubmit={(e) => void create(e)} className="grid gap-3">
              <Field label="Source wallet">
                <select name="wallet" required>
                  {p.connected.map((w) => (
                    <option key={w.id} value={w.id}>
                      {w.customer_reference} · {w.network}
                    </option>
                  ))}
                </select>
              </Field>
              <Field label="Reference">
                <input name="reference" required maxLength={80} />
              </Field>
              <Field label="Recipient wallet address">
                <input name="recipient" required autoComplete="off" />
              </Field>
              <Field label="Amount (USDC)">
                <input name="amount" required inputMode="decimal" />
              </Field>
              <Field label="Maximum network fee (lamports for Solana, wei for Base)">
                <input
                  name="fee"
                  required
                  inputMode="numeric"
                  pattern="[1-9][0-9]*"
                />
              </Field>
              <Field label="Existing source USDC token account (Solana only)">
                <input name="source" />
              </Field>
              <Field label="Existing recipient USDC token account (Solana only)">
                <input name="destination" />
              </Field>
              <Button type="submit" disabled={busy}>
                Prepare for review
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
      <Dialog open={policyOpen} onOpenChange={setPolicyOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Transfer policy</DialogTitle>
            <DialogDescription>
              Restrict customer-authorized testnet transfers. A policy never
              grants Azums signing permission. Valid for one hour.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          <form onSubmit={(e) => void changePolicy(e)} className="grid gap-3">
            <Field label="Allowed source wallets">
              {p.connected.map((w) => (
                <label key={w.id} className="flex gap-2">
                  <input
                    name="wallet"
                    type="checkbox"
                    value={w.id}
                    defaultChecked={policy.data?.policy?.wallet_ids.includes(
                      w.id,
                    )}
                  />
                  {w.customer_reference} · {w.network}
                </label>
              ))}
            </Field>
            <Field label="Allowed recipient addresses (one per line)">
              <textarea
                name="recipients"
                required
                defaultValue={policy.data?.policy?.recipients.join("\n")}
              />
            </Field>
            <Field label="Maximum per transfer (USDC)">
              <input
                name="max"
                required
                defaultValue={
                  policy.data?.policy
                    ? formatUnits(policy.data.policy.max_operation_raw, 6)
                    : "10"
                }
              />
            </Field>
            <Field label="Maximum per UTC day (USDC)">
              <input
                name="daily"
                required
                defaultValue={
                  policy.data?.policy
                    ? formatUnits(policy.data.policy.max_daily_raw, 6)
                    : "100"
                }
              />
            </Field>
            <label className="flex gap-2">
              <input
                name="enabled"
                type="checkbox"
                defaultChecked={policy.data?.policy?.enabled}
              />
              Allow new transfers under this policy
            </label>
            <label className="flex gap-2">
              <input name="acknowledge" type="checkbox" required />I understand
              this is testnet testing without external compliance clearance.
            </label>
            <Button type="submit" disabled={busy || !p.connected.length}>
              Save reviewed policy
            </Button>
          </form>
        </DialogContent>
      </Dialog>
      <Dialog
        open={!!review}
        onOpenChange={(value) => {
          if (!value) setReview(undefined);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Review transfer</DialogTitle>
            <DialogDescription>
              Verify the recipient, amount and fee ceiling before authorizing.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          {review && (
            <>
              <dl className="record-details">
                <div>
                  <dt>Recipient</dt>
                  <dd className="break-all">{review.recipient}</dd>
                </div>
                <div>
                  <dt>Amount</dt>
                  <dd>{formatUnits(review.amount_raw, 6)} USDC</dd>
                </div>
                <div>
                  <dt>Network</dt>
                  <dd>{status(review.network)}</dd>
                </div>
                <div>
                  <dt>Maximum fee</dt>
                  <dd>
                    {review.max_fee_raw} {review.fee_unit}
                  </dd>
                </div>
                <div>
                  <dt>Status</dt>
                  <dd>{status(review.state)}</dd>
                </div>
                <div>
                  <dt>Signing expires</dt>
                  <dd>{new Date(review.expires_at).toLocaleString()}</dd>
                </div>
                {review.transaction_id && (
                  <div>
                    <dt>Original transaction</dt>
                    <dd className="break-all">{review.transaction_id}</dd>
                  </div>
                )}
              </dl>
              {review.signing_status && (
                <p>
                  Signing request:{" "}
                  {review.signing_status
                    .replace("ACTIVITY_STATUS_", "")
                    .toLowerCase()
                    .replaceAll("_", " ")}
                  . This does not authorize another attempt.
                </p>
              )}
              {review.signing_activity_id &&
                review.state === "signing_unknown" && (
                  <Button
                    variant="outline"
                    disabled={busy}
                    onClick={() => void action(review, "signing")}
                  >
                    Check original signing request
                  </Button>
                )}
              {review.state === "awaiting_signature" && (
                <>
                  <p>
                    Your passkey approves only this original transfer. Azums
                    cannot sign on your behalf.
                  </p>
                  {can("payouts:approve") && (
                    <Button
                      disabled={busy}
                      onClick={() => void action(review, "sign")}
                    >
                      Approve with wallet passkey
                    </Button>
                  )}
                  <Button
                    variant="outline"
                    disabled={busy}
                    onClick={() => void action(review, "cancel")}
                  >
                    Cancel unsigned request
                  </Button>
                </>
              )}
              {review.state === "signed" &&
                transfers.data?.dispatch_enabled &&
                can("payouts:approve") && (
                  <Button
                    disabled={busy}
                    onClick={() => void action(review, "dispatch")}
                  >
                    Submit original signed transfer
                  </Button>
                )}
              {["signed", "unknown_outcome", "finalized"].includes(
                review.state,
              ) && (
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={() => void action(review, "reconcile")}
                >
                  Check original transaction
                </Button>
              )}
              {["signing_unknown", "unknown_outcome"].includes(
                review.state,
              ) && (
                <p>
                  Keep this original request. An uncertain result does not
                  permit a replacement transfer.
                </p>
              )}
            </>
          )}
        </DialogContent>
      </Dialog>
      <NativeBatches />
      <ServiceGuide service="payouts" />
    </>
  );
}
