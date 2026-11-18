import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ArrowUpRight, Check, ShieldCheck } from "lucide-react";
import { PublicHeader, PublicFooter } from "../azums/public-chrome";
import { loadPricing, usdCents } from "@/api/pricing";
import { loadPaymentCurrencies } from "@/api/payment-currencies";
import { sandboxHref, websiteOnly, pilotMailto } from "@/lib/public-site";

export function ProposedPlans({ compact = false }: { compact?: boolean }) {
  const [yearly, setYearly] = useState(false);
  const query = useQuery({
    queryKey: ["proposed-pricing"],
    queryFn: ({ signal }) => loadPricing(signal),
    retry: false,
    staleTime: 60_000,
  });
  const catalog = query.data;
  return (
    <section
      className={`pricing-section ${compact ? "pricing-compact" : ""}`}
      aria-label="Proposed subscription pricing"
    >
      <div className="pricing-disclosure">
        <ShieldCheck size={19} />
        <span>
          <strong>Founder proposal · Purchases closed</strong> Prices and
          allowances require cost validation, founder approval and provider
          approval. This page does not authorize a charge.
        </span>
      </div>
      {query.isPending && <p role="status">Loading the pricing catalog…</p>}
      {query.isError && (
        <div role="alert">
          <p>Pricing is unavailable. No financial values are substituted.</p>
          <button onClick={() => void query.refetch()}>Try again</button>
        </div>
      )}
      {catalog && (
        <>
          <div
            className="pricing-toggle"
            role="group"
            aria-label="Billing interval"
          >
            <button aria-pressed={!yearly} onClick={() => setYearly(false)}>
              Monthly
            </button>
            <button aria-pressed={yearly} onClick={() => setYearly(true)}>
              Yearly <span>2 months saved</span>
            </button>
          </div>
          <div className="pricing-grid">
            {catalog.plans.map((plan) => {
              const price = yearly ? plan.annual_minor : plan.monthly_minor;
              return (
                <article
                  key={plan.id}
                  className={`pricing-card ${plan.id === "growth" ? "pricing-featured" : ""}`}
                >
                  <p className="pricing-plan-name">{plan.name}</p>
                  <div className="pricing-price">
                    {price === null
                      ? "Let’s talk"
                      : price === "0"
                        ? "Free"
                        : usdCents(price)}
                    {price !== null && price !== "0" && (
                      <small>/{yearly ? "year" : "month"}</small>
                    )}
                  </div>
                  <p className="pricing-cadence">
                    {price === null
                      ? "Contractual terms"
                      : price === "0"
                        ? "Testnet development only"
                        : yearly
                          ? "Charged upfront · Monthly allowances"
                          : "Monthly fixed subscription"}
                  </p>
                  <ul>
                    <li>
                      <Check size={15} />
                      {plan.monthly_completed_operations?.toLocaleString(
                        "en-US",
                      ) ?? (plan.testnet_only ? "Testnet" : "Custom")}{" "}
                      completed operations / month
                    </li>
                    <li>
                      <Check size={15} />
                      {plan.monthly_active_wallets?.toLocaleString("en-US") ??
                        (plan.testnet_only ? "Test" : "Custom")}{" "}
                      active wallets
                    </li>
                    <li>
                      <Check size={15} />
                      {plan.team_seats ?? "Custom"} team seats
                    </li>
                  </ul>
                  {plan.operation_overage_minor !== null ? (
                    <div className="pricing-overages">
                      <p>
                        <strong>
                          {usdCents(plan.operation_overage_minor)}
                        </strong>{" "}
                        / extra completed operation
                      </p>
                      <p>
                        <strong>
                          {usdCents(plan.active_wallet_overage_minor!)}
                        </strong>{" "}
                        / extra active wallet
                      </p>
                      <p>
                        <strong>{usdCents(plan.cctp_surcharge_minor!)}</strong>{" "}
                        / completed CCTP workflow
                      </p>
                    </div>
                  ) : (
                    <div className="pricing-overages">
                      <p>
                        {plan.testnet_only
                          ? "No payment or renewal charge. Testnet limits remain subject to provider capacity."
                          : "Volume, support and billing agreed by contract."}
                      </p>
                    </div>
                  )}
                  <a
                    className="pricing-cta"
                    href={
                      plan.id === "enterprise"
                        ? `${pilotMailto}?subject=Azums%20Enterprise%20enquiry`
                        : websiteOnly
                          ? `${sandboxHref || "https://app.getazums.com/app"}/billing`
                          : "/app/billing"
                    }
                  >
                    {plan.id === "enterprise"
                      ? "Discuss your needs"
                      : "Review in console"}
                    <ArrowUpRight size={15} />
                  </a>
                </article>
              );
            })}
          </div>
          <div className="pricing-terms">
            <div>
              <h3>One workflow, one operation</h3>
              <p>
                A completed cross-chain workflow consumes one included operation
                plus its explicit CCTP surcharge. Internal legs are never
                separate successful payments. Failed or uncertain work is not a
                completed operation.
              </p>
            </div>
            <div>
              <h3>Your authorization comes first</h3>
              <p>
                Monthly or yearly fixed fees renew automatically only after
                explicit consent, where supported. Variable usage is invoiced
                separately and needs separate authorization to collect. Cancel
                renewal and keep access through the paid term.
              </p>
            </div>
            <div>
              <h3>Clear costs and continuity</h3>
              <p>
                Gas, screening and sponsorship need separately disclosed,
                approved terms. Failed renewal gives{" "}
                {catalog.terms.failed_renewal_grace_days} days of grace, then
                pauses new chargeable operations while preserving monitoring,
                recovery, records and exports.
              </p>
            </div>
            <div>
              <h3>USD catalog, explicit settlement</h3>
              <p>
                No automatic USD-to-NGN conversion. Any settlement quote
                requires your confirmation. Active-wallet measurement,
                upgrade/downgrade timing and proration remain pending approval;
                controls stay disabled until those terms are defined.
              </p>
            </div>
          </div>
          <p className="pricing-version">
            Catalog {catalog.version} · Proposed, unapproved tariffs · Monthly
            allowances do not become annual pools.
          </p>
        </>
      )}
    </section>
  );
}
export function PricingPage() {
  const currencies = useQuery({
    queryKey: ["public-payment-currencies"],
    queryFn: ({ signal }) => loadPaymentCurrencies(signal),
    retry: false,
  });
  return (
    <div className="marketing-page">
      <PublicHeader />
      <main className="marketing-container">
        <header className="pricing-heading">
          <span className="marketing-kicker">Built for your next stage</span>
          <h1>
            Infrastructure with
            <br />
            <em>transparent economics.</em>
          </h1>
          <p>
            Explore the proposed Azums plans. Exact pricing, clear allowances,
            and customer-controlled authorization.
          </p>
        </header>
        <ProposedPlans />
        <section className="pricing-currencies" aria-label="Payment currencies">
          <h2>Local payment currencies, clear conversion</h2>
          {currencies.isPending && (
            <p role="status">Loading payment currencies…</p>
          )}
          {currencies.error && (
            <p role="alert">
              Currency availability is temporarily unavailable.
            </p>
          )}
          {currencies.data && (
            <>
              <p>{currencies.data.currencies.map((c) => c.code).join(" · ")}</p>
              <p>
                Charge currencies depend on the merchant’s country. NGN and USD
                require Nigerian merchant enablement; GHS, ZAR, KES and XOF
                require their respective regional merchant integrations.
                Production checkout is closed.
              </p>
              <p>{currencies.data.international_cards}</p>
              <p>
                The catalog stays in USD. Review an explicit currency quote in
                your billing dashboard; a reference conversion does not
                authorize payment or renewal.
              </p>
            </>
          )}
        </section>
      </main>
      <PublicFooter />
    </div>
  );
}
