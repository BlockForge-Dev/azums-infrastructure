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
import { modules, type ModuleName } from "./modules";
import { useSession, ErrorNotice } from "./session";
import { DataView } from "./module-screen";
import { call } from "@/api/client";
import { ProposedPlans } from "../marketing/pricing-page";
import { NativeWallets } from "./native-wallets";
import { CurrencyQuotes } from "./currency-quotes";

export function RealScreen({ name }: { name: ModuleName }) {
  const { org, session } = useSession();
  if (name === "wallets") return <NativeWallets key={org.id} />;
  if (name === "billing") return <RealBilling />;
  if (name === "team" || name === "developers")
    return <RealIdentity name={name} />;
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
  if (name === "overview")
    return (
      <>
        <h1>{org.name}</h1>
        <p>
          Your {org.environment} workspace. All displayed records come from
          Azums.
        </p>
        <section className="panel">
          <h2>Account</h2>
          <p>{session.user.email} · Email verified · MFA verified</p>
          <p>Organization: {org.id}</p>
          <p>Role: {org.role}</p>
        </section>
        <section className="panel">
          <h2>Financial services: Not connected</h2>
          <p>
            Wallets, balances, collections, payouts and other financial products
            become available when their genuine providers are connected. No
            balances or payment destinations are supplied before then.
          </p>
        </section>
      </>
    );
  return (
    <>
      <h1>{modules[name].title}</h1>
      <section className="panel">
        <h2>Not connected</h2>
        <p>
          This service does not yet have a connected production provider. No
          financial records or actions are available.
        </p>
        <a href="mailto:support@getazums.com">Contact support</a>
      </section>
    </>
  );
}
function RealIdentity({ name }: { name: "team" | "developers" }) {
  const { org, session } = useSession();
  const resource = name === "team" ? "members" : "keys";
  const allowed = org.permissions.includes(
    resource === "members" ? "members:read" : "keys:read",
  );
  const query = useQuery({
    queryKey: [session.user.id, org.environment, org.id, resource],
    queryFn: ({ signal }) =>
      resource === "members"
        ? call("get_v1_organizations_org_members", {
            params: { org: org.id },
            signal,
          })
        : call("get_v1_organizations_org_keys", {
            params: { org: org.id },
            signal,
          }),
    enabled: allowed,
    retry: false,
  });
  return (
    <>
      <h1>{modules[name].title}</h1>
      {!allowed ? (
        <p>Your role cannot view this resource.</p>
      ) : (
        <>
          <ErrorNotice error={query.error} />
          {query.isPending ? (
            <p role="status">Loading your organization's records…</p>
          ) : (
            query.data && <DataView data={query.data} />
          )}
        </>
      )}
      {name === "developers" && (
        <p>
          Production and staging API keys are separate. Issuing or using API
          keys requires an active plan that includes API access. Financial APIs
          remain unavailable until their providers are connected.
        </p>
      )}
    </>
  );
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
    <>
      <h1>Plans and billing</h1>
      <CurrencyQuotes key={org.id} />
      <section className="panel">
        <h2>Current account</h2>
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
          Next renewal: No automatic renewal is authorized until a verified
          subscription and explicit consent are recorded.
        </p>
        <button
          disabled
          title="Pricing, proration and provider capability approval required"
        >
          Upgrade plan
        </button>{" "}
        <button
          disabled
          title="No active recurring subscription is currently connected"
        >
          Schedule downgrade
        </button>
      </section>
      <p>
        Paystack securely processes payments for Azums plans. A successful
        redirect does not activate access; Azums verifies the original payment
        with Paystack.
      </p>
      <ErrorNotice
        error={
          error ?? plans.error ?? status.error ?? orders.error ?? receipts.error
        }
      />
      {plans.isPending && <p role="status">Loading current plans…</p>}
      {plans.data && !plans.data.configured && (
        <section className="panel">
          <h2>Payments not connected</h2>
          <p>
            Checkout is closed while pricing approval, supported settlement
            currencies and recurring-lifecycle verification are outstanding.
          </p>
        </section>
      )}
      {plans.data?.plans.map((plan) => (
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
      {status.data && <DataView data={status.data} />}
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
    </>
  );
}
