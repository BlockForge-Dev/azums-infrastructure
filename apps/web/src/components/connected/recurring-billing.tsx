import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  commercial,
  checkoutSchema,
  checkoutDestination,
  money,
} from "@/api/commercial";
import {
  subscriptionOffersSchema,
  fixedOfferSchema,
  subscriptionStatusSchema,
  type FixedOffer,
} from "@/api/subscriptions";
import { useSession, ErrorNotice } from "./session";

export function RecurringBilling({
  initialPlan,
  initialInterval = "monthly",
}: {
  initialPlan?: string | undefined;
  initialInterval?: "monthly" | "annually";
}) {
  const { org, session, expired } = useSession();
  const cache = useQueryClient();
  const root = [session.user.id, org.environment, org.id, "commercial"];
  const [interval, setInterval] = useState<"monthly" | "annually">(
    initialInterval,
  );
  const [offer, setOffer] = useState<FixedOffer>();
  const [currencyConsent, setCurrencyConsent] = useState(false);
  const [renewalConsent, setRenewalConsent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>();
  const offers = useQuery({
    queryKey: [...root, "subscription-offers"],
    queryFn: ({ signal }) =>
      commercial(
        org.id,
        "subscription-offers",
        subscriptionOffersSchema,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
  });
  const status = useQuery({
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
  const canWrite = org.permissions.includes("billing:write");
  const storagePrefix = `azums-fixed-billing:${session.user.id}:${org.environment}:${org.id}`;
  function originalKey(scope: string) {
    const name = `${storagePrefix}:${scope}`;
    let key = sessionStorage.getItem(name);
    if (!key) {
      key = crypto.randomUUID();
      sessionStorage.setItem(name, key);
    }
    return key;
  }
  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError(undefined);
    try {
      await action();
    } catch (e) {
      setError(e);
      if (e instanceof Error && "status" in e && e.status === 401) expired();
    } finally {
      await cache.invalidateQueries({ queryKey: root });
      setBusy(false);
    }
  }
  function quote(planId: string, currency: string) {
    void run(async () => {
      if (!offers.data?.configured) return;
      const scope = `quote:${offers.data.catalog_version}:${planId}:${currency}`;
      if (offer && !offer.unexpired)
        sessionStorage.removeItem(`${storagePrefix}:${scope}`);
      const next = await commercial(
        org.id,
        "subscription-quotes",
        fixedOfferSchema,
        {
          plan_id: planId,
          currency,
          catalog_version: offers.data.catalog_version,
        },
        originalKey(scope),
      );
      setOffer(next);
      setCurrencyConsent(false);
      setRenewalConsent(false);
    });
  }
  function purchase() {
    void run(async () => {
      if (!offer || !currencyConsent || !renewalConsent) return;
      const result = await commercial(
        org.id,
        "checkout",
        checkoutSchema,
        {
          offer_id: offer.id,
          terms_sha256: offer.terms_sha256,
          accept_currency: true,
          accept_fixed_renewal: true,
        },
        originalKey(`checkout:${offer.id}`),
      );
      if (result.state === "ready" && result.authorization_url)
        window.location.assign(checkoutDestination(result.authorization_url));
    });
  }
  function reconcile(id: string, cancel = false) {
    void run(async () => {
      await commercial(
        org.id,
        `subscriptions/${id}/${cancel ? "cancel" : "reconcile"}`,
        subscriptionStatusSchema,
        {},
        cancel ? originalKey(`cancel:${id}`) : undefined,
      );
    });
  }
  return (
    <>
      <ErrorNotice error={error ?? offers.error ?? status.error} />
      {offers.isPending && (
        <p role="status">Loading fixed subscription availability…</p>
      )}
      {offers.data && !offers.data.configured && (
        <section className="panel">
          <h2>Subscription checkout unavailable</h2>
          <p>{offers.data.reason}</p>
          <p>
            Production purchases remain closed. Your records and existing
            payment status remain available.
          </p>
        </section>
      )}
      {offers.data?.configured && (
        <section className="panel space-y-4">
          <h2>Choose a fixed subscription</h2>
          <p>
            Staging test payments only. The USD catalog remains the reference;
            the displayed charge currency and exact fixed renewal fee require
            your confirmation.
          </p>
          {!initialPlan && (
            <div
              className="flex gap-2"
              role="group"
              aria-label="Billing interval"
            >
              <Button
                aria-pressed={interval === "monthly"}
                onClick={() => setInterval("monthly")}
              >
                Monthly
              </Button>
              <Button
                aria-pressed={interval === "annually"}
                onClick={() => setInterval("annually")}
              >
                Yearly · charged upfront
              </Button>
            </div>
          )}
          <div className="grid gap-4 md:grid-cols-3">
            {offers.data.plans
              .filter(
                (p) =>
                  p.interval === interval &&
                  (!initialPlan || p.id === `${initialPlan}_${interval}`),
              )
              .map((p) => (
                <section className="rounded-xl border p-5" key={p.id}>
                  <h3>{p.name}</h3>
                  <p className="text-xl font-semibold">
                    {money(p.amount_minor, p.currency)}
                  </p>
                  <p>
                    {p.interval === "monthly"
                      ? "Every month"
                      : "Every year, upfront"}
                  </p>
                  <Button
                    disabled={busy || !canWrite}
                    onClick={() => quote(p.id, p.currency)}
                  >
                    Review exact fee and renewal
                  </Button>
                </section>
              ))}
          </div>
        </section>
      )}
      {offer && (
        <section
          className="panel space-y-4"
          aria-label="Fixed subscription consent"
        >
          <h2>Review your exact subscription</h2>
          <p className="text-xl font-semibold">
            {offer.plan.name}:{" "}
            {money(offer.plan.amount_minor, offer.plan.currency)} ·{" "}
            {offer.plan.interval}
          </p>
          <p>
            Catalog reference: {money(offer.terms.catalog_amount_minor, "USD")}.
            This charge uses the displayed fixed {offer.plan.currency} price; it
            does not automatically follow future exchange rates.
          </p>
          <p>{offer.terms.disclosure}</p>
          <p>
            Offer expires:{" "}
            {new Date(offer.expires_epoch * 1000).toLocaleString()}.{" "}
            {offer.unexpired
              ? "Review before continuing."
              : "Expired. Request and confirm a new offer."}
          </p>
          <label className="flex items-start gap-3">
            <input
              type="checkbox"
              checked={currencyConsent}
              onChange={(e) => setCurrencyConsent(e.target.checked)}
            />
            <span>
              I accept the exact{" "}
              {money(offer.plan.amount_minor, offer.plan.currency)} charge
              currency and amount shown above.
            </span>
          </label>
          <label className="flex items-start gap-3">
            <input
              type="checkbox"
              checked={renewalConsent}
              onChange={(e) => setRenewalConsent(e.target.checked)}
            />
            <span>
              I authorize the same fixed fee to renew{" "}
              {offer.plan.interval === "monthly" ? "monthly" : "annually"} after
              my first paid term, until cancellation. Variable usage and
              pass-through fees are excluded.
            </span>
          </label>
          <Button
            disabled={
              busy ||
              !canWrite ||
              !offer.unexpired ||
              !currencyConsent ||
              !renewalConsent
            }
            onClick={purchase}
          >
            Continue to Paystack test checkout
          </Button>
        </section>
      )}
      {status.isPending && <p role="status">Loading subscription records…</p>}
      {status.data?.dispatches
        .filter((d) => d.state !== "connected")
        .map((d) => (
          <section className="panel" key={d.checkout_id}>
            <h2>Renewal setup: {d.state}</h2>
            <p>
              The original setup is retained. An uncertain provider response
              does not authorize another subscription creation. Contact support
              with checkout {d.checkout_id}.
            </p>
          </section>
        ))}
      {status.data?.subscriptions.map((s) => (
        <section className="panel space-y-3" key={s.id}>
          <h2>{s.plan.name}</h2>
          <p>
            {money(s.plan.amount_minor, s.plan.currency)} · {s.plan.interval}
          </p>
          <p>
            Provider status:{" "}
            {s.provider_status ?? "Awaiting verified observation"}
          </p>
          <p>
            Paid access through:{" "}
            {s.paid_until
              ? new Date(s.paid_until).toLocaleString()
              : "No verified paid term"}
          </p>
          {s.grace_until && (
            <p>
              Unpaid period grace deadline:{" "}
              {new Date(s.grace_until).toLocaleString()}
            </p>
          )}
          <p>
            Renewal cancellation: {s.cancellation_state ?? "Not requested"}.
            Paid access continues through its verified term.
          </p>
          <div className="flex gap-2">
            <Button
              disabled={busy || !canWrite}
              onClick={() => reconcile(s.id)}
            >
              Refresh verified status
            </Button>
            <Button
              disabled={busy || !canWrite || s.cancellation_state !== null}
              onClick={() => reconcile(s.id, true)}
            >
              Cancel future renewal
            </Button>
          </div>
          {s.cancellation_state === "unknown" && (
            <p>
              Cancellation is unresolved. Refresh status to verify provider
              confirmation; no automatic retry is sent.
            </p>
          )}
        </section>
      ))}
      {status.data && (
        <section className="panel">
          <h2>Subscription invoices</h2>
          {status.data.invoices.length === 0 ? (
            <p>No verified subscription invoices.</p>
          ) : (
            <div className="overflow-x-auto">
              <table>
                <thead>
                  <tr>
                    <th>Invoice</th>
                    <th>Period</th>
                    <th>Fixed total</th>
                    <th>Status</th>
                  </tr>
                </thead>
                <tbody>
                  {status.data.invoices.map((i) => (
                    <tr key={i.id}>
                      <td>{i.provider_invoice_code}</td>
                      <td>
                        {new Date(i.period_start).toLocaleDateString()} –{" "}
                        {new Date(i.period_end).toLocaleDateString()}
                      </td>
                      <td>{money(i.amount_minor, i.currency)}</td>
                      <td>{i.outcome}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <p>Variable usage is not automatically collected.</p>
        </section>
      )}
    </>
  );
}
