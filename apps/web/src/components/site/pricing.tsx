import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Check, ShieldCheck } from "lucide-react";
import { loadPricing, usdCents } from "@/api/pricing";
import { loadPaymentCurrencies } from "@/api/payment-currencies";
import { PageHero, Reveal, CtaBand } from "./ui";
import { Link } from "./router";
export function Pricing() {
  const [annual, setAnnual] = useState(false);
  const pricing = useQuery({
    queryKey: ["proposed-pricing"],
    queryFn: ({ signal }) => loadPricing(signal),
    retry: false,
    staleTime: 60_000,
  });
  const currencies = useQuery({
    queryKey: ["public-payment-currencies"],
    queryFn: ({ signal }) => loadPaymentCurrencies(signal),
    retry: false,
  });
  return (
    <>
      <PageHero
        eyebrow="Pricing · Founder proposal"
        title={
          <>
            Simple plans that <em>scale with you.</em>
          </>
        }
        body="Catalog prices are in USD. Annual subscriptions are charged upfront; included allowances remain monthly. Production purchases are closed."
      >
        <div
          className="mt-8 inline-flex rounded-full border border-border bg-card p-1 text-sm"
          role="radiogroup"
          aria-label="Billing period"
        >
          {["Monthly", "Annual"].map((label) => {
            const selected = (label === "Annual") === annual;
            return (
              <button
                key={label}
                role="radio"
                aria-checked={selected}
                onClick={() => setAnnual(label === "Annual")}
                className={`rounded-full px-4 py-1.5 transition ${selected ? "bg-primary text-primary-foreground" : "text-muted-foreground"}`}
              >
                {label}
              </button>
            );
          })}
        </div>
      </PageHero>
      <section className="mx-auto max-w-7xl px-5 pt-10">
        <p className="flex items-start gap-3 rounded-xl border border-border bg-card p-4 text-sm text-muted-foreground">
          <ShieldCheck className="h-5 w-5 shrink-0 text-primary" />
          Founder proposal · Purchases closed. Prices and allowances require
          cost validation, founder approval and provider approval. No selection
          on this page authorizes a charge.
        </p>
        {pricing.isPending && (
          <p role="status" className="py-10">
            Loading the Rust pricing catalog…
          </p>
        )}
        {pricing.isError && (
          <div role="alert" className="py-10">
            <p>
              Pricing is unavailable. No prices or allowances have been
              substituted.
            </p>
            <button
              onClick={() => void pricing.refetch()}
              className="mt-3 rounded-lg border border-border px-4 py-2"
            >
              Try again
            </button>
          </div>
        )}
      </section>
      {pricing.data && (
        <>
          <section className="mx-auto grid max-w-7xl gap-4 px-5 py-12 sm:grid-cols-2 lg:grid-cols-5">
            {pricing.data.plans.map((plan, i) => {
              const amount = annual ? plan.annual_minor : plan.monthly_minor;
              const featured = plan.id === "growth";
              const saved =
                plan.monthly_minor !== null && plan.annual_minor !== null
                  ? BigInt(plan.monthly_minor) * 12n - BigInt(plan.annual_minor)
                  : 0n;
              return (
                <Reveal key={plan.id} delay={i * 70}>
                  <article
                    className={`flex h-full flex-col rounded-2xl border p-6 transition hover:-translate-y-1 ${featured ? "border-primary bg-primary/5 shadow-xl shadow-primary/10" : "border-border bg-card"}`}
                  >
                    {featured && (
                      <span className="mb-3 w-fit rounded-full bg-primary px-2.5 py-0.5 text-[11px] font-medium text-primary-foreground">
                        Growth
                      </span>
                    )}
                    <h2 className="site-display text-3xl">{plan.name}</h2>
                    <div className="mt-5 flex items-baseline gap-1">
                      <span className="site-display text-4xl">
                        {amount === null
                          ? "Custom"
                          : amount === "0"
                            ? "Free"
                            : usdCents(amount)}
                      </span>
                      {amount !== null && amount !== "0" && (
                        <span className="text-sm text-muted-foreground">
                          /{annual ? "year" : "month"}
                        </span>
                      )}
                    </div>
                    <p className="min-h-4 text-xs text-muted-foreground">
                      {amount === null
                        ? "Contractual billing"
                        : amount === "0"
                          ? "Testnet development only"
                          : annual && saved > 0n
                            ? `Save ${usdCents(saved.toString())} vs monthly`
                            : "Fixed subscription fee"}
                    </p>
                    <ul className="mt-5 flex-1 space-y-2 text-sm">
                      {[
                        `${plan.monthly_completed_operations?.toLocaleString("en-US") ?? (plan.testnet_only ? "Testnet" : "Custom")} completed operations / month`,
                        `${plan.monthly_active_wallets?.toLocaleString("en-US") ?? (plan.testnet_only ? "Test" : "Custom")} active wallets`,
                        `${plan.team_seats ?? "Custom"} team seats`,
                      ].map((text) => (
                        <li key={text} className="flex gap-2">
                          <Check className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                          {text}
                        </li>
                      ))}
                    </ul>
                    <div className="mt-5 space-y-1 text-xs text-muted-foreground">
                      {plan.operation_overage_minor !== null && (
                        <p>
                          {usdCents(plan.operation_overage_minor)} / extra
                          completed operation
                        </p>
                      )}
                      {plan.active_wallet_overage_minor !== null && (
                        <p>
                          {usdCents(plan.active_wallet_overage_minor)} / extra
                          active wallet
                        </p>
                      )}
                      {plan.cctp_surcharge_minor !== null && (
                        <p>
                          {usdCents(plan.cctp_surcharge_minor)} / completed CCTP
                          workflow
                        </p>
                      )}
                    </div>
                    <Link
                      to={
                        plan.id === "enterprise" ? "/site/contact" : "/billing"
                      }
                      className={`mt-6 rounded-lg px-4 py-2.5 text-center text-sm font-medium ${featured ? "bg-primary text-primary-foreground" : "border border-border hover:border-primary/60"}`}
                    >
                      {plan.id === "enterprise"
                        ? "Discuss your needs"
                        : "Request beta access"}
                    </Link>
                  </article>
                </Reveal>
              );
            })}
          </section>
          <section className="mx-auto max-w-7xl px-5 pb-16">
            <h2 className="site-display text-3xl">
              Clear usage and renewal terms
            </h2>
            <div className="mt-6 grid gap-4 md:grid-cols-3">
              {[
                [
                  "Completed operations",
                  "A completed cross-chain workflow counts as one included operation plus its explicit surcharge. Internal legs are not separate successful payments.",
                ],
                [
                  "Authorization",
                  "Fixed subscription renewals require explicit customer authorization. Variable usage is invoiced separately and needs separate collection authorization.",
                ],
                [
                  "Cancellation and failed renewal",
                  `Cancellation stops future renewal and preserves access through the paid term. A failed renewal has a ${pricing.data.terms.failed_renewal_grace_days}-day grace period; records, recovery and monitoring remain accessible.`,
                ],
              ].map(([title, body]) => (
                <div
                  key={title}
                  className="rounded-2xl border border-border bg-card p-5"
                >
                  <h3 className="font-semibold">{title}</h3>
                  <p className="mt-2 text-sm text-muted-foreground">{body}</p>
                </div>
              ))}
            </div>
            <p className="mt-4 text-xs text-muted-foreground">
              Gas, screening and sponsorship pass-through fees require
              separately disclosed, customer-approved terms. Proposed terms do
              not establish that automatic renewal is already available.
            </p>
          </section>
        </>
      )}
      <section
        className="pricing-currencies mx-auto max-w-7xl px-5 pb-16"
        aria-label="Payment currencies"
      >
        <h2 className="site-display text-3xl">
          Local payment currencies, clear conversion
        </h2>
        {currencies.isPending && (
          <p role="status">Loading payment currencies…</p>
        )}
        {currencies.isError && (
          <p role="alert">Currency availability is temporarily unavailable.</p>
        )}
        {currencies.data && (
          <div className="mt-6 rounded-2xl border border-border bg-card p-6">
            <p>{currencies.data.currencies.map((c) => c.code).join(" · ")}</p>
            <p className="mt-3 text-sm text-muted-foreground">
              Available payment currencies depend on merchant country and
              provider approval. A listed currency is not proof of eligibility.
              The catalog stays in USD; any conversion requires an explicit
              backend-issued quote and customer confirmation. Production
              checkout remains closed.
            </p>
            <p className="mt-3 text-sm text-muted-foreground">
              {currencies.data.international_cards}
            </p>
          </div>
        )}
      </section>
      <CtaBand />
    </>
  );
}
