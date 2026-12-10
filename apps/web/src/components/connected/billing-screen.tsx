import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Check,
  ChevronRight,
  CreditCard,
  Download,
  Gauge,
  ReceiptText,
  Search,
  ShieldCheck,
  Users,
} from "lucide-react";
import {
  commercial,
  statusSchema,
  checkoutsSchema,
  checkoutSchema,
  receiptsSchema,
  checkoutDestination,
  money,
} from "@/api/commercial";
import { loadPricing, usdCents } from "@/api/pricing";
import { subscriptionStatusSchema } from "@/api/subscriptions";
import { identity } from "@/api/identity";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { MetricCard, PageHeader } from "./design-primitives";
import { EmptyState } from "../ui/azums-presentation";
import { useSession, ErrorNotice } from "./session";
import { RecurringBilling } from "./recurring-billing";
import { CurrencyQuotes } from "./currency-quotes";
import { nativeCall } from "@/api/native-financial";
import { NativeUsageStatements } from "./native-usage-statements";
import {
  billingRecords,
  catalogPlanId,
  downloadBilling,
  pendingRenewals,
  type BillingRecord,
} from "./billing-data";

function date(value: string) {
  return new Date(value).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}
export function BillingScreen() {
  const { org, session } = useSession(),
    cache = useQueryClient();
  const [query, setQuery] = useState(""),
    [filter, setFilter] = useState("All statuses");
  const [yearly, setYearly] = useState(false),
    [planId, setPlanId] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null),
    [manage, setManage] = useState(false),
    [currency, setCurrency] = useState(false);
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const root = [session.user.id, org.environment, org.id, "commercial"];
  const nativeUsage = useQuery({
    queryKey: [...root, "native-usage", [...org.permissions].sort().join(",")],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_billing",
        { org: org.id },
        { signal },
      ),
    retry: false,
  });
  const status = useQuery({
    queryKey: [...root, "status"],
    queryFn: ({ signal }) =>
      commercial(org.id, "status", statusSchema, undefined, undefined, signal),
    retry: false,
  });
  const orders = useQuery({
    queryKey: [...root, "checkouts"],
    queryFn: ({ signal }) =>
      commercial(
        org.id,
        "checkouts",
        checkoutsSchema,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
  });
  const receipts = useQuery({
    queryKey: [...root, "receipts"],
    queryFn: ({ signal }) =>
      commercial(
        org.id,
        "receipts",
        receiptsSchema,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
  });
  const subscriptions = useQuery({
    queryKey: [...root, "subscriptions"],
    queryFn: ({ signal }) =>
      commercial(
        org.id,
        "subscriptions",
        subscriptionStatusSchema,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
  });
  const access = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "identity", "access"],
    queryFn: ({ signal }) => identity.access(org.id, signal),
    retry: false,
  });
  const pricing = useQuery({
    queryKey: ["pricing", org.environment],
    queryFn: ({ signal }) => loadPricing(signal),
    retry: false,
  });
  const grant = status.data?.grants[0];
  const currentId = grant
    ? catalogPlanId(grant.plan.id)
    : access.data?.access_mode === "developer_free"
      ? "developer"
      : null;
  const current = pricing.data?.plans.find((p) => p.id === currentId);
  const plan = pricing.data?.plans.find((p) => p.id === planId);
  const outstanding = new Map<string, bigint>();
  for (const invoice of subscriptions.data?.invoices ?? [])
    if (["pending", "failed"].includes(invoice.outcome))
      outstanding.set(
        invoice.currency,
        (outstanding.get(invoice.currency) ?? 0n) +
          BigInt(invoice.amount_minor),
      );
  const records = billingRecords(
    subscriptions.data?.invoices ?? [],
    receipts.data?.receipts ?? [],
  );
  const selected =
    records.find((r) => `${r.kind}:${r.id}` === selectedId) ?? null;
  const setSelected = (row: BillingRecord | null) =>
    setSelectedId(row ? `${row.kind}:${row.id}` : null);
  const filtered = records.filter(
    (r) =>
      (filter === "All statuses" || r.status === filter) &&
      `${r.reference} ${r.kind} ${r.period ?? ""}`
        .toLowerCase()
        .includes(query.toLowerCase()),
  );
  const seats = access.data?.active_members ?? null,
    includedSeats = access.data?.team_seats ?? null;
  const seatBps =
    seats !== null && includedSeats !== null && includedSeats > 0
      ? Math.min(
          10000,
          Number((BigInt(seats) * 10000n) / BigInt(includedSeats)),
        )
      : null;
  const usageBps = (
    used: number | undefined,
    included: number | null | undefined,
  ) =>
    used !== undefined &&
    included !== null &&
    included !== undefined &&
    included > 0
      ? Math.min(10000, Number((BigInt(used) * 10000n) / BigInt(included)))
      : null;
  const operationBps = usageBps(
    nativeUsage.data?.usage.completed_operations,
    current?.monthly_completed_operations,
  );
  const walletBps = usageBps(
    nativeUsage.data?.usage.active_wallets,
    current?.monthly_active_wallets,
  );
  const measuredBps = [seatBps, operationBps, walletBps].filter(
    (n): n is number => n !== null,
  );
  const pending = pendingRenewals(subscriptions.data?.dispatches ?? []);
  const selectedOrder = selected?.checkoutId
    ? orders.data?.checkouts.find((o) => o.id === selected.checkoutId)
    : undefined;
  async function verify(id: string) {
    setBusy(true);
    setError(undefined);
    try {
      await commercial(org.id, `checkouts/${id}/verify`, checkoutSchema, {});
      await cache.invalidateQueries({ queryKey: root });
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="billing-screen lovable-billing">
      <PageHeader
        eyebrow="ORGANIZATION"
        title="Billing"
        description="Your plan, this month's usage and workspace invoices."
        actions={
          <Button variant="outline" onClick={() => downloadBilling(filtered)}>
            <Download />
            Export
          </Button>
        }
      />
      <ErrorNotice
        error={
          error ??
          status.error ??
          receipts.error ??
          orders.error ??
          access.error ??
          subscriptions.error ??
          pricing.error
        }
      />
      <div className="billing-notice">
        <ShieldCheck size={15} />
        <span>
          {org.environment === "staging" ? "Staging" : "Production"} workspace ·
          Plans, payments and access are verified by Azums.{" "}
          {pricing.data?.status === "proposed" &&
            "Catalog prices are proposed."}
        </span>
      </div>
      <div className="metrics-grid">
        <MetricCard
          label="Current plan"
          value={
            current?.name ??
            (status.isPending || access.isPending
              ? "Loading…"
              : (grant?.plan.name ?? "—"))
          }
          change={
            grant
              ? money(grant.plan.amount_minor, grant.plan.currency)
              : currentId === "developer"
                ? "Free"
                : ""
          }
          footnote={
            grant
              ? `Paid through ${date(grant.valid_until)}`
              : "Backend-authorized access"
          }
          icon={<CreditCard />}
        />
        <MetricCard
          label="Outstanding"
          value={
            subscriptions.data
              ? outstanding.size
                ? [...outstanding]
                    .map(([c, n]) => money(n.toString(), c))
                    .join(" · ")
                : "None"
              : "—"
          }
          change={
            subscriptions.data
              ? String(
                  subscriptions.data.invoices.filter((i) =>
                    ["pending", "failed"].includes(i.outcome),
                  ).length,
                )
              : ""
          }
          footnote="unpaid verified invoices"
          icon={<ReceiptText />}
        />
        <MetricCard
          label="Meters near limit"
          value={
            measuredBps.length
              ? String(measuredBps.filter((n) => n >= 8000).length)
              : "—"
          }
          change={measuredBps.length ? "80%+" : ""}
          footnote="of measured allowances"
          icon={<Gauge />}
        />
        <MetricCard
          label="Team seats"
          value={
            seats === null || includedSeats === null
              ? "—"
              : `${seats}/${includedSeats}`
          }
          change={seats === null ? "" : "Seats"}
          footnote="active members on this plan"
          icon={<Users />}
        />
      </div>
      <div className="section-heading">
        <div>
          <h2>This month's usage</h2>
          <span className="section-count">3</span>
        </div>
        <span className="table-time">Monthly allowances</span>
      </div>
      <div className="panel">
        <div className="rail-list">
          {[
            {
              label: "Completed operations",
              used: nativeUsage.data?.usage.completed_operations ?? null,
              included: current?.monthly_completed_operations ?? null,
              bps: operationBps,
            },
            {
              label: "Active wallets",
              used: nativeUsage.data?.usage.active_wallets ?? null,
              included: current?.monthly_active_wallets ?? null,
              bps: walletBps,
            },
            {
              label: "Team seats",
              used: seats,
              included: includedSeats,
              bps: seatBps,
            },
          ].map((meter) => (
            <div className="rail-row" key={meter.label}>
              <div className="rail-identity">
                <span className="rail-icon">
                  <Gauge size={14} />
                </span>
                <div>
                  <strong>{meter.label}</strong>
                  <small>
                    {meter.used === null
                      ? "Measurement not connected"
                      : meter.included === null
                        ? `${meter.used.toLocaleString("en-US")} measured`
                        : `${meter.used.toLocaleString("en-US")} of ${meter.included} included`}
                    {meter.used === null && meter.included !== null
                      ? ` · ${meter.included.toLocaleString("en-US")} included`
                      : ""}
                  </small>
                </div>
              </div>
              <div className="rail-meter-wrap">
                <div
                  className={`rail-meter ${meter.bps !== null && meter.bps >= 8000 ? "is-high" : ""}`}
                  aria-hidden="true"
                >
                  {meter.bps !== null && (
                    <span style={{ width: `${meter.bps / 100}%` }} />
                  )}
                </div>
                <small>
                  {meter.bps === null
                    ? "Not measured"
                    : `${Math.floor(meter.bps / 100)}% used`}
                </small>
              </div>
            </div>
          ))}
        </div>
        <p className="billing-panel-note">
          Only measured usage is shown.{" "}
          {access.data?.pending_invitations
            ? `${access.data.pending_invitations} pending invitation(s) also reserve team seats.`
            : "Variable fees are not inferred from wallet balances or payment totals."}
        </p>
      </div>
      <NativeUsageStatements
        key={`${session.user.id}:${org.id}:${org.environment}:${org.permissions.join(",")}`}
        value={nativeUsage.data}
        onRefresh={() => nativeUsage.refetch()}
      />
      <div className="section-heading">
        <div>
          <h2>Plans</h2>
          <span className="section-count">
            {pricing.data?.plans.length ?? "—"}
          </span>
        </div>
        <div
          className="billing-interval"
          role="group"
          aria-label="Billing interval"
        >
          <Button
            size="sm"
            variant={!yearly ? "default" : "ghost"}
            aria-pressed={!yearly}
            onClick={() => setYearly(false)}
          >
            Monthly
          </Button>
          <Button
            size="sm"
            variant={yearly ? "default" : "ghost"}
            aria-pressed={yearly}
            onClick={() => setYearly(true)}
          >
            Yearly
          </Button>
        </div>
      </div>
      {pricing.isPending && <p role="status">Loading the pricing catalog…</p>}
      <div className="policy-grid billing-plan-grid">
        {pricing.data?.plans.map((p) => (
          <section
            className={`panel policy-card ${p.id === currentId ? "billing-current-plan" : ""}`}
            key={p.id}
          >
            <header>
              <span className="network-label">{p.name}</span>
              <span
                className={`status-badge ${p.id === currentId ? "status-good" : "status-pending"}`}
              >
                {p.id === currentId ? (
                  <Check size={11} />
                ) : (
                  <CreditCard size={11} />
                )}
                {p.id === currentId ? "Current plan" : "Proposed plan"}
              </span>
            </header>
            <h3 className="billing-plan-price">
              {(yearly ? p.annual_minor : p.monthly_minor) === null
                ? "Custom"
                : (yearly ? p.annual_minor : p.monthly_minor) === "0"
                  ? "Free"
                  : usdCents((yearly ? p.annual_minor : p.monthly_minor)!)}
              <small className="table-subtitle">
                {p.monthly_minor !== null && p.monthly_minor !== "0"
                  ? ` / ${yearly ? "year" : "month"}`
                  : ""}
              </small>
            </h3>
            <p>
              {p.testnet_only
                ? "Development access"
                : yearly
                  ? "Charged upfront · Monthly allowances"
                  : "Fixed monthly subscription"}
            </p>
            <ul className="plan-features">
              {[
                `${p.monthly_completed_operations?.toLocaleString("en-US") ?? (p.testnet_only ? "Test" : "Custom")} completed operations`,
                `${p.monthly_active_wallets?.toLocaleString("en-US") ?? (p.testnet_only ? "Test" : "Custom")} active wallets`,
                `${p.team_seats ?? "Custom"} team seats`,
              ].map((text) => (
                <li key={text}>
                  <Check size={12} />
                  {text}
                </li>
              ))}
            </ul>
            <div className="policy-footer">
              <small>
                {p.id === currentId
                  ? "Your current allowance"
                  : "Review terms and availability"}
              </small>
              <Button
                size="sm"
                variant={p.id === currentId ? "outline" : "default"}
                onClick={() => setPlanId(p.id)}
              >
                {p.id === currentId ? "Manage plan" : `Review ${p.name}`}
              </Button>
            </div>
          </section>
        ))}
      </div>
      <div className="billing-section-actions">
        <Button variant="outline" onClick={() => setManage(true)}>
          Manage renewals and payments
        </Button>
        <Button variant="ghost" onClick={() => setCurrency(true)}>
          Currency and settlement details
        </Button>
      </div>
      {pending.length > 0 && (
        <div className="billing-notice billing-attention">
          <ShieldCheck size={15} />
          <span>
            {pending.length} renewal setup(s) require reconciliation. A verified
            initial payment does not confirm a recurring subscription.
          </span>
          <Button size="sm" variant="outline" onClick={() => setManage(true)}>
            View status
          </Button>
        </div>
      )}
      {orders.data?.checkouts.some(
        (o) => !["paid", "reversed"].includes(o.state),
      ) && (
        <>
          <div className="section-heading">
            <div>
              <h2>Payment activity</h2>
            </div>
            <span className="table-time">Original purchases</span>
          </div>
          <div className="panel rail-list">
            {orders.data.checkouts
              .filter((o) => !["paid", "reversed"].includes(o.state))
              .map((o) => (
                <div className="rail-row" key={o.id}>
                  <div className="rail-identity">
                    <span className="rail-icon">
                      <CreditCard size={14} />
                    </span>
                    <div>
                      <strong>
                        {o.plan.name} · {money(o.amount_minor, o.currency)}
                      </strong>
                      <small>
                        {o.state} · {o.reference}
                      </small>
                    </div>
                  </div>
                  <div className="billing-section-actions">
                    {o.state === "ready" &&
                      o.authorization_url &&
                      org.permissions.includes("billing:write") && (
                        <Button variant="outline" size="sm" asChild>
                          <a
                            href={checkoutDestination(o.authorization_url)}
                            rel="noreferrer"
                          >
                            Continue original checkout
                          </a>
                        </Button>
                      )}
                    {o.state !== "failed" &&
                      org.permissions.includes("billing:write") && (
                        <Button
                          variant="outline"
                          size="sm"
                          disabled={busy}
                          onClick={() => void verify(o.id)}
                        >
                          Check payment status
                        </Button>
                      )}
                  </div>
                </div>
              ))}
          </div>
        </>
      )}
      <div className="section-heading">
        <div>
          <h2>Invoices & payments</h2>
          <span className="section-count">{records.length}</span>
        </div>
        <span className="table-time">Verified backend records</span>
      </div>
      <div className="wallet-toolbar">
        <div className="wallet-filters">
          <div className="search-field">
            <Search />
            <input
              aria-label="Search invoices"
              placeholder="Search reference or period…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <select
            aria-label="Filter invoices by status"
            className="filter-select"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          >
            {["All statuses", "Paid", "Open", "Failed", "Reversed"].map((s) => (
              <option key={s}>{s}</option>
            ))}
          </select>
        </div>
      </div>
      <div className="panel">
        {receipts.isPending || subscriptions.isPending ? (
          <p className="billing-panel-note" role="status">
            Loading billing records…
          </p>
        ) : !filtered.length ? (
          <>
            <EmptyState title="No invoices found">
              {query || filter !== "All statuses"
                ? "Try another search or clear your filters."
                : "Your issued invoices and verified payments will appear here."}
            </EmptyState>
            {(query || filter !== "All statuses") && (
              <div className="form-actions px-5 pb-5">
                <Button
                  variant="outline"
                  onClick={() => {
                    setQuery("");
                    setFilter("All statuses");
                  }}
                >
                  Clear filters
                </Button>
              </div>
            )}
          </>
        ) : (
          <>
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Invoice / payment</th>
                    <th>Amount</th>
                    <th>Status</th>
                    <th>Recorded</th>
                    <th aria-label="Details" />
                  </tr>
                </thead>
                <tbody>
                  {filtered.map((r) => (
                    <tr key={`${r.kind}:${r.id}`}>
                      <td>
                        <div className="table-identity">
                          <span className="transaction-icon">
                            <ReceiptText size={16} />
                          </span>
                          <div>
                            <Button
                              variant="link"
                              className="table-name"
                              onClick={() => setSelected(r)}
                            >
                              {r.kind} · {date(r.recorded)}
                            </Button>
                            <span className="table-subtitle billing-reference">
                              {r.reference}
                            </span>
                          </div>
                        </div>
                      </td>
                      <td>
                        <span className="amount">
                          {money(r.amount, r.currency)}
                        </span>
                        <span className="table-subtitle">{r.currency}</span>
                      </td>
                      <td>
                        <span
                          className={`status-badge ${r.status === "Paid" ? "status-good" : r.status === "Open" ? "status-pending" : "status-error"}`}
                        >
                          {r.status}
                        </span>
                      </td>
                      <td className="table-time">{date(r.recorded)}</td>
                      <td>
                        <Button
                          size="icon"
                          variant="ghost"
                          aria-label={`Open ${r.reference}`}
                          onClick={() => setSelected(r)}
                        >
                          <ChevronRight size={14} />
                        </Button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <div className="table-footer">
              <span>
                Showing {filtered.length} of {records.length} records
              </span>
              <span>
                Invoices and payment receipts retain their original identity
              </span>
            </div>
          </>
        )}
      </div>
      <div className="wallet-boundary">
        <ShieldCheck size={16} />
        <p>
          Card details stay with Paystack. Azums verifies the original amount,
          currency and payment status before granting access. Plan reviews do
          not create a charge.
        </p>
      </div>
      <Dialog
        open={planId !== null || manage}
        onOpenChange={(open) => {
          if (!open) {
            setPlanId(null);
            setManage(false);
          }
        }}
      >
        <DialogContent className="billing-dialog">
          <DialogHeader>
            <DialogTitle>
              {plan ? `${plan.name} plan` : "Renewals and payments"}
            </DialogTitle>
            <DialogDescription>
              Review the backend's current terms and checkout availability.
            </DialogDescription>
          </DialogHeader>
          {plan && (
            <>
              <p className="detail-balance">
                {(yearly ? plan.annual_minor : plan.monthly_minor) === null
                  ? "Custom"
                  : usdCents(
                      (yearly ? plan.annual_minor : plan.monthly_minor)!,
                    )}{" "}
                <span className="table-subtitle">
                  USD catalog · {yearly ? "yearly" : "monthly"}
                </span>
              </p>
              <p className="detail-note">
                {plan.operation_overage_minor !== null
                  ? `${usdCents(plan.operation_overage_minor)} per extra completed operation; ${usdCents(plan.active_wallet_overage_minor!)} per extra active wallet; ${usdCents(plan.cctp_surcharge_minor!)} per completed CCTP workflow.`
                  : plan.testnet_only
                    ? "Development access has no payment or automatic renewal."
                    : "Enterprise fees and service terms are contractual."}
              </p>
            </>
          )}
          {plan?.testnet_only ? (
            <p>
              Account permissions and provider readiness determine the
              operations available in your workspace.
            </p>
          ) : plan?.id === "enterprise" ? (
            <Button asChild>
              <a href="mailto:support@getazums.com?subject=Azums%20Enterprise">
                Discuss Enterprise
              </a>
            </Button>
          ) : (
            <RecurringBilling
              key={`${planId ?? "manage"}:${yearly}`}
              initialPlan={planId ?? undefined}
              initialInterval={yearly ? "annually" : "monthly"}
            />
          )}
        </DialogContent>
      </Dialog>
      <Dialog open={currency} onOpenChange={setCurrency}>
        <DialogContent className="billing-dialog">
          <DialogHeader>
            <DialogTitle>Currency and settlement</DialogTitle>
            <DialogDescription>
              A catalog reference is separate from an accepted charge currency
              and amount.
            </DialogDescription>
          </DialogHeader>
          <CurrencyQuotes />
        </DialogContent>
      </Dialog>
      <Dialog
        open={selected !== null}
        onOpenChange={(open) => {
          if (!open) setSelected(null);
        }}
      >
        <DialogContent>
          {selected && (
            <>
              <DialogHeader>
                <DialogTitle>{selected.kind} details</DialogTitle>
                <DialogDescription>{selected.reference}</DialogDescription>
              </DialogHeader>
              <div className="detail-balance">
                {money(selected.amount, selected.currency)}
              </div>
              <dl className="detail-list">
                <div>
                  <dt>Status</dt>
                  <dd>{selected.status}</dd>
                </div>
                <div>
                  <dt>Recorded</dt>
                  <dd>{date(selected.recorded)}</dd>
                </div>
                {selected.period && (
                  <div>
                    <dt>Period</dt>
                    <dd>
                      {selected.period.split(" / ").map(date).join(" – ")}
                    </dd>
                  </div>
                )}
                <div>
                  <dt>Record type</dt>
                  <dd>
                    {selected.kind === "Payment"
                      ? "Verified payment receipt"
                      : "Subscription invoice"}
                  </dd>
                </div>
              </dl>
              {selectedOrder &&
                !["paid", "reversed", "failed"].includes(
                  selectedOrder.state,
                ) && (
                  <div className="form-actions">
                    {selectedOrder.state === "ready" &&
                      selectedOrder.authorization_url &&
                      org.permissions.includes("billing:write") && (
                        <Button asChild>
                          <a
                            href={checkoutDestination(
                              selectedOrder.authorization_url,
                            )}
                            rel="noreferrer"
                          >
                            Continue original checkout
                          </a>
                        </Button>
                      )}
                    {org.permissions.includes("billing:write") && (
                      <Button
                        disabled={busy}
                        onClick={() => void verify(selectedOrder.id)}
                      >
                        Check payment status
                      </Button>
                    )}
                  </div>
                )}
              <Button
                variant="outline"
                onClick={() => void cache.invalidateQueries({ queryKey: root })}
              >
                Refresh record
              </Button>
            </>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
