import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commercial,
  plansSchema,
  statusSchema,
  checkoutsSchema,
  checkoutSchema,
  receiptsSchema,
  checkoutDestination,
  money,
} from "@/api/commercial";
import { type ModuleName } from "./modules";
import { useSession, ErrorNotice } from "./session";
import { IdentityScreen } from "./identity-screen";
import { PageHeader, MetricCard, PanelHeading } from "./design-primitives";
import { Button } from "@/components/ui/button";
import { ReceiptText, Wallet, Users, CircleGauge } from "lucide-react";
import { ProposedPlans } from "../marketing/pricing-page";
import { NativeWallets } from "./native-wallets";
import { CurrencyQuotes } from "./currency-quotes";
import { RecurringBilling } from "./recurring-billing";
import { identity } from "@/api/identity";
import { subscriptionStatusSchema } from "@/api/subscriptions";
import { Overview } from "./overview";
import { ProductScreen } from "./product-screen";

export function RealScreen({ name }: { name: ModuleName }) {
  const { org } = useSession();
  if (name === "wallets") return <NativeWallets key={org.id} />;
  if (name === "billing") return <RealBilling key={org.id} />;
  if (name === "team" || name === "developers")
    return <IdentityScreen key={`${org.id}:${name}`} name={name} />;
  if (name === "support")
    return (
      <>
        <h1>Support</h1>
        <section className="panel">
          <h2>Contact Azums</h2>
          <p>
            <a href="mailto:support@getazums.com">support@getazums.com</a>
          </p>
          <p>
            Report security issues to{" "}
            <a href="mailto:security@getazums.com">security@getazums.com</a>.
            Never send signing keys, passwords or recovery codes.
          </p>
        </section>
      </>
    );
  if (name === "overview") return <Overview key={org.id} />;
  return <ProductScreen name={name} />;
}
function RealBilling() {
  const { org, session, expired } = useSession();
  const cache = useQueryClient();
  const [error, setError] = useState<unknown>();
  const [busy, setBusy] = useState(false);
  const root = [session.user.id, org.environment, org.id, "commercial"];
  const plans = useQuery({
    queryKey: [...root, "plans"],
    queryFn: ({ signal }) =>
      commercial(org.id, "plans", plansSchema, undefined, undefined, signal),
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
  const access = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "identity", "access"],
    queryFn: ({ signal }) => identity.access(org.id, signal),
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
  const outstanding = new Map<string, bigint>();
  for (const invoice of subscriptions.data?.invoices ?? [])
    if (invoice.outcome === "pending" || invoice.outcome === "failed")
      outstanding.set(
        invoice.currency,
        (outstanding.get(invoice.currency) ?? 0n) +
          BigInt(invoice.amount_minor),
      );
  const canBuy = org.permissions.includes("billing:write");
  async function purchase(plan: string) {
    if (!plans.data?.catalog_version) return;
    setBusy(true);
    setError(undefined);
    // Keep the identity across lost responses/reloads. Only a terminal record
    // permits a new identity. No card details or provider secrets are stored.
    const storage = `azums-purchase:${org.environment}:${org.id}:${plan}:${plans.data.catalog_version}`;
    let key = sessionStorage.getItem(storage);
    if (!key) {
      key = crypto.randomUUID();
      sessionStorage.setItem(storage, key);
    }
    try {
      const order = await commercial(
        org.id,
        "checkout",
        checkoutSchema,
        { plan_id: plan, catalog_version: plans.data.catalog_version },
        key,
      );
      if (
        order.state === "failed" ||
        order.state === "reversed" ||
        order.state === "paid"
      )
        sessionStorage.removeItem(storage);
      await cache.invalidateQueries({ queryKey: root });
      if (order.authorization_url && order.state === "ready")
        window.location.assign(checkoutDestination(order.authorization_url));
    } catch (e) {
      setError(e);
      if (e instanceof Error && "status" in e && e.status === 401) expired();
    } finally {
      setBusy(false);
    }
  }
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
    <div className="billing-screen">
      <PageHeader
        eyebrow="ORGANIZATION"
        title="Billing"
        description="Your plan, this month's usage and workspace invoices."
        actions={
          <Button variant="outline" asChild>
            <a href="/pricing">Explore plans</a>
          </Button>
        }
      />
      <div className="metrics-grid">
        <MetricCard
          label="Current plan"
          value={
            status.data?.grants[0]?.plan.name ??
            (status.isPending
              ? "Loading..."
              : status.error
                ? "Unavailable"
                : access.data?.access_mode === "developer_free"
                  ? "Developer"
                  : "No paid plan")
          }
          icon={<ReceiptText />}
          footnote="Backend-authorized workspace access"
        />
        <MetricCard
          label="Outstanding fixed fees"
          value={
            subscriptions.data
              ? outstanding.size
                ? [...outstanding]
                    .map(([currency, amount]) =>
                      money(amount.toString(), currency),
                    )
                    .join(" ? ")
                : "None"
              : "?"
          }
          icon={<Wallet />}
          footnote="Pending or failed verified invoices"
        />
        <MetricCard
          label="Recurring subscriptions"
          value={
            subscriptions.data
              ? String(
                  subscriptions.data.subscriptions.filter(
                    (s) =>
                      s.provider_status === "active" ||
                      s.provider_status === "attention",
                  ).length,
                )
              : "?"
          }
          icon={<CircleGauge />}
          footnote="Verified provider subscription records"
        />
        <MetricCard
          label="Team seats"
          value={
            access.data?.team_seats == null
              ? "?"
              : String(access.data.team_seats)
          }
          icon={<Users />}
          footnote="Current backend plan allowance"
        />
      </div>
      <RecurringBilling key={org.id} />
      <details className="panel design-billing-details">
        <summary>Currency quotes and settlement reference</summary>
        <CurrencyQuotes key={org.id} />
      </details>
      <section className="panel">
        <PanelHeading
          title="This month's usage"
          description="Your verified access and usage at a glance"
        />
        <p>
          Paid plan:{" "}
          {status.isPending
            ? "Loading…"
            : status.data?.grants.length
              ? "See verified paid terms below"
              : status.error
                ? "Unavailable"
                : "No verified paid subscription"}
        </p>
        <p>
          Usage measurement is not connected yet. Additional charges are not
          calculated.
        </p>
        <p>
          Renewal and cancellation status appears with each verified
          subscription.
        </p>
        <p>
          Review monthly or annual options above. Cancellation stops future
          renewal and preserves your current paid term. A different subscription
          can begin after that term; no automatic proration or variable charge
          is applied.
        </p>
      </section>
      <p>
        Paystack securely processes payments for Azums plans. A successful
        redirect does not activate access; Azums verifies the original payment
        with Paystack.
      </p>
      <ErrorNotice
        error={
          error ??
          plans.error ??
          status.error ??
          orders.error ??
          receipts.error ??
          access.error ??
          subscriptions.error
        }
      />
      {plans.isPending && <p role="status">Loading current plans…</p>}
      {plans.data && !plans.data.configured && (
        <section className="panel">
          <PanelHeading
            title="Subscription checkout"
            description="Checkout is not connected yet"
          />
          <p>
            Checkout is closed while pricing approval, supported settlement
            currencies and recurring-lifecycle verification are outstanding.
          </p>
        </section>
      )}
      {plans.data?.plans
        .filter((plan) => plan.renewal === "manual")
        .map((plan) => (
          <section className="panel" key={plan.id}>
            <h2>{plan.name}</h2>
            <p>
              {money(plan.amount_minor, plan.currency)} · {plan.interval}
            </p>
            <p>
              Manual renewal. Access starts when payment is verified, or after
              your existing paid period. No automatic card charges.
            </p>
            <button
              disabled={busy || !canBuy}
              onClick={() => void purchase(plan.id)}
            >
              Continue to Paystack
            </button>
          </section>
        ))}
      <details className="panel">
        <summary>Explore proposed plans and renewal terms</summary>
        <ProposedPlans compact />
      </details>
      {status.data?.grants.map((g) => (
        <section className="panel product-secondary" key={g.id}>
          <PanelHeading title={g.plan.name} description="Verified paid term" />
          <p className="detail-note">
            {money(g.plan.amount_minor, g.plan.currency)} - Access through{" "}
            {new Date(g.valid_until).toLocaleDateString()}
          </p>
        </section>
      ))}
      {orders.data?.checkouts.map((order) => (
        <section className="panel" key={order.id}>
          <h2>{order.plan.name}</h2>
          <p>
            {money(order.amount_minor, order.currency)} · {order.state}
          </p>
          <small>{order.reference}</small>
          {["initializing", "initialization_unknown", "pending"].includes(
            order.state,
          ) && (
            <p>
              Payment remains unresolved. Check this original purchase before
              creating another.
            </p>
          )}
          {order.authorization_url && order.state === "ready" && canBuy && (
            <p>
              <a
                href={checkoutDestination(order.authorization_url)}
                rel="noreferrer"
              >
                Continue original checkout
              </a>
            </p>
          )}
          <button
            disabled={busy || !canBuy}
            onClick={() => void verify(order.id)}
          >
            Check payment status
          </button>
        </section>
      ))}
      {receipts.data && (
        <section className="panel">
          <h2>Verified payment receipts</h2>
          {receipts.data.receipts.length === 0 ? (
            <p>No verified payments.</p>
          ) : (
            receipts.data.receipts.map((r) => (
              <p key={r.id}>
                {money(r.amount_minor, r.currency)} ·{" "}
                {r.reversed ? "Reversed" : "Verified"} · {r.provider_reference}
              </p>
            ))
          )}
        </section>
      )}
    </div>
  );
}
