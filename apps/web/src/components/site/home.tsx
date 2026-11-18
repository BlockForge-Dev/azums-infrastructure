import { Link } from "@/components/site/router";
import {
  ArrowRight,
  Lock,
  KeyRound,
  Layers,
  ShieldCheck,
  Eye,
  Server,
  Scale,
  Activity,
} from "lucide-react";
import {
  Reveal,
  SectionTitle,
  CodeTabs,
  CtaBand,
  StatusPill,
  Eyebrow,
} from "@/components/site/ui";
import {
  HeroNetwork,
  WorkflowJourney,
  Differentiators,
  NetworkCards,
} from "@/components/site/visuals";
import { products, solutions } from "@/components/site/content";
import { devTabs } from "@/components/site/dev-tabs";

function Words({ text, start = 0 }: { text: string; start?: number }) {
  return (
    <>
      {text.split(" ").map((w, i) => (
        <span
          key={i}
          className="site-word"
          style={{ animationDelay: `${start + i * 70}ms` }}
        >
          {w}&nbsp;
        </span>
      ))}
    </>
  );
}

const showcase = [
  { to: "/wallets", t: "Wallet infrastructure" },
  { to: "/checkout", t: "Merchant checkout" },
  { to: "/collections", t: "Stablecoin collections" },
  { to: "/treasury", t: "Treasury" },
  { to: "/outcomes", t: "Verified Outcomes" },
  { to: "/recovery", t: "Recovery" },
  { to: "/developers", t: "Developer console" },
] as const;

export function Home() {
  return (
    <>
      <section className="relative overflow-hidden">
        <div className="lp-grid pointer-events-none absolute inset-0" />
        <div className="lp-orb left-[-10%] top-[-10%] h-96 w-96 bg-primary/25" />
        <div
          className="lp-orb right-[-8%] top-[35%] h-80 w-80 bg-primary/15"
          style={{ animationDelay: "-7s" }}
        />
        <div className="relative mx-auto grid max-w-7xl items-center gap-12 px-5 pb-20 pt-14 sm:pt-20 lg:grid-cols-[1.05fr_1fr]">
          <div>
            <span className="inline-flex items-center gap-2 rounded-full border border-border bg-card/80 px-3 py-1 text-xs text-muted-foreground">
              <Lock className="h-3.5 w-3.5 text-primary" /> Non-custodial ·
              Private beta access
            </span>
            <h1 className="site-display mt-6 text-5xl leading-[1.02] sm:text-7xl">
              <Words text="Build the future of money." />
              <br />
              <em>
                <Words text="On infrastructure you can trust." start={350} />
              </em>
            </h1>
            <Reveal delay={400}>
              <p className="mt-6 max-w-xl text-lg text-muted-foreground">
                One unified platform for wallets, stablecoin payments, checkout,
                payouts, treasury and financial operations — built with
                programmable controls and verifiable outcomes.
              </p>
              <div className="mt-8 flex flex-wrap gap-3">
                <Link
                  to="/"
                  className="group inline-flex items-center gap-2 rounded-lg bg-primary px-5 py-3 font-medium text-primary-foreground shadow-lg shadow-primary/25"
                >
                  Request beta access{" "}
                  <ArrowRight className="h-4 w-4 transition group-hover:translate-x-1" />
                </Link>
                <Link
                  to="/site/products"
                  className="rounded-lg border border-border bg-card px-5 py-3 font-medium hover:border-primary/60"
                >
                  Explore the platform
                </Link>
                <Link
                  to="/site/contact"
                  className="rounded-lg px-5 py-3 font-medium text-muted-foreground hover:text-foreground"
                >
                  Request beta access →
                </Link>
              </div>
            </Reveal>
          </div>
          <Reveal delay={200}>
            <HeroNetwork />
          </Reveal>
        </div>
        <div className="relative border-y border-border/60 bg-card/40 py-4">
          <div className="lp-marquee flex w-max gap-10 whitespace-nowrap text-sm text-muted-foreground">
            {[0, 1].map((k) => (
              <div key={k} className="flex gap-10">
                {products.map((p) => (
                  <span key={p.slug} className="flex items-center gap-2">
                    <p.icon className="h-4 w-4 text-primary" />
                    {p.name}
                  </span>
                ))}
              </div>
            ))}
          </div>
        </div>
      </section>

      <section className="mx-auto max-w-7xl px-5 py-24">
        <SectionTitle
          eyebrow="The platform"
          title={
            <>
              Eleven products. <em>One integration.</em>
            </>
          }
          body="Every primitive a stablecoin business needs, designed to work together under one authorization model."
        />
        <div className="mt-12 grid gap-px overflow-hidden rounded-2xl border border-border bg-border sm:grid-cols-2 lg:grid-cols-4">
          {products.map((p, i) => (
            <Reveal key={p.slug} delay={(i % 4) * 60} className="bg-card">
              <Link
                to="/site/products/$slug"
                params={{ slug: p.slug }}
                className="group flex h-full flex-col p-6 transition hover:bg-primary/5"
              >
                <div className="flex items-center justify-between">
                  <p.icon className="h-5 w-5 text-primary transition group-hover:-translate-y-0.5" />
                  <StatusPill status={p.status} />
                </div>
                <h3 className="mt-5 font-semibold">
                  {p.name.replace("Azums ", "")}
                </h3>
                <p className="mt-1.5 flex-1 text-sm text-muted-foreground">
                  {p.tagline}
                </p>
                <span className="mt-4 inline-flex items-center gap-1 text-sm text-primary opacity-0 transition group-hover:opacity-100">
                  Learn more <ArrowRight className="h-3.5 w-3.5" />
                </span>
              </Link>
            </Reveal>
          ))}
          <div className="flex flex-col justify-center bg-primary p-6 text-primary-foreground">
            <div className="site-display text-2xl">See how they connect</div>
            <Link
              to="/site/products"
              className="mt-3 inline-flex items-center gap-1 text-sm font-medium"
            >
              All products <ArrowRight className="h-4 w-4" />
            </Link>
          </div>
        </div>
      </section>

      <section className="site-dark-band relative overflow-hidden">
        <div className="lp-orb left-[60%] top-[10%] h-96 w-96 bg-primary/20" />
        <div className="relative mx-auto max-w-7xl px-5 py-24">
          <SectionTitle
            eyebrow="End-to-end"
            title={
              <>
                One platform. <em>Every step</em> of your stablecoin workflow.
              </>
            }
            body="Click any step, or watch the journey play. Signing stays with your customer at every stage."
          />
          <div className="mt-12 text-foreground">
            <WorkflowJourney />
          </div>
        </div>
      </section>

      <section className="mx-auto max-w-7xl px-5 py-24">
        <SectionTitle
          eyebrow="Why Azums"
          title={
            <>
              Infrastructure that goes <em>beyond moving money.</em>
            </>
          }
        />
        <div className="mt-12">
          <Differentiators />
        </div>
      </section>

      <section className="border-y border-border bg-card/40">
        <div className="mx-auto max-w-7xl px-5 py-24">
          <SectionTitle
            eyebrow="Solutions"
            title={
              <>
                What businesses can <em>build</em> with Azums
              </>
            }
            body="Illustrative scenarios — not customer case studies."
          />
          <div className="mt-12 grid gap-4 md:grid-cols-2 lg:grid-cols-5">
            {solutions.map((s, i) => (
              <Reveal key={s.slug} delay={i * 80}>
                <Link
                  to="/site/solutions/$slug"
                  params={{ slug: s.slug }}
                  className="site-tilt group flex h-full flex-col rounded-2xl border border-border bg-background p-6 hover:-translate-y-1.5 hover:border-primary/50 hover:shadow-2xl"
                >
                  <s.icon className="h-6 w-6 text-primary" />
                  <h3 className="mt-5 font-semibold">{s.name}</h3>
                  <p className="mt-2 flex-1 text-sm text-muted-foreground">
                    {s.headline}
                  </p>
                  <ArrowRight className="mt-4 h-4 w-4 text-primary transition group-hover:translate-x-1" />
                </Link>
              </Reveal>
            ))}
          </div>
        </div>
      </section>

      <section className="mx-auto grid max-w-7xl gap-12 px-5 py-24 lg:grid-cols-[0.9fr_1.1fr] lg:items-center">
        <div>
          <SectionTitle
            eyebrow="Developers"
            title={
              <>
                Powerful infrastructure.{" "}
                <em>A developer experience that makes sense.</em>
              </>
            }
            body="Idempotent requests, exact integer amounts, signed webhooks and one auth model across every product."
          />
          <Reveal className="mt-8 flex flex-wrap gap-2 text-sm">
            {(
              [
                ["/docs", "API docs"],
                ["/site/developers", "SDKs & guides"],
                ["/site/contact", "Beta access"],
                ["/docs", "Webhooks"],
              ] as const
            ).map(([to, l]) => (
              <Link
                key={l}
                to={to}
                className="rounded-full border border-border px-3.5 py-1.5 hover:border-primary/60"
              >
                {l}
              </Link>
            ))}
          </Reveal>
        </div>
        <Reveal delay={150}>
          <CodeTabs tabs={devTabs} />
        </Reveal>
      </section>

      <section className="border-y border-border bg-card/40">
        <div className="mx-auto max-w-7xl px-5 py-24">
          <SectionTitle
            eyebrow="Networks & assets"
            title={
              <>
                Two networks. <em>Clear asset boundaries.</em>
              </>
            }
            body="Status labels reflect the current state: nothing is marked production-verified yet."
          />
          <div className="mt-12">
            <NetworkCards />
          </div>
        </div>
      </section>

      <section className="mx-auto max-w-7xl px-5 py-24">
        <SectionTitle
          eyebrow="Product"
          title={
            <>
              A console built for <em>financial operators.</em>
            </>
          }
          body="Open your authenticated Azums console. Displays available records from your selected workspace."
        />
        <div className="mt-10 flex flex-wrap gap-3">
          {showcase.map((s, i) => (
            <Reveal key={s.t} delay={i * 50}>
              <Link
                to={s.to}
                className="inline-flex items-center gap-2 rounded-xl border border-border bg-card px-4 py-3 text-sm font-medium transition hover:-translate-y-0.5 hover:border-primary/60"
              >
                {s.t}
                <ArrowRight className="h-3.5 w-3.5 text-primary" />
              </Link>
            </Reveal>
          ))}
        </div>
      </section>

      <section className="site-dark-band">
        <div className="mx-auto max-w-7xl px-5 py-24">
          <Eyebrow>Trust & security</Eyebrow>
          <h2 className="site-display mt-3 max-w-3xl text-4xl sm:text-5xl">
            Designed so <em>you</em> hold the keys.
          </h2>
          <div className="mt-12 grid gap-6 sm:grid-cols-2 lg:grid-cols-4">
            {[
              [KeyRound, "Customer-controlled signing"],
              [Layers, "Funds separated from revenue"],
              [ShieldCheck, "Explicit authorization"],
              [Eye, "Evidence integrity"],
              [Scale, "Risk & screening integrations"],
              [Server, "Tenant isolation"],
              [Activity, "Lifecycle transparency"],
              [Lock, "Operational reliability"],
            ].map(([I, t], i) => {
              const Icon = I as typeof KeyRound;
              return (
                <Reveal key={t as string} delay={i * 50}>
                  <div className="flex items-center gap-3">
                    <Icon className="h-5 w-5 shrink-0 text-primary" />
                    <span className="text-sm font-medium">{t as string}</span>
                  </div>
                </Reveal>
              );
            })}
          </div>
          <Link
            to="/site/security"
            className="mt-10 inline-flex items-center gap-2 text-sm font-medium text-primary"
          >
            Read our security approach <ArrowRight className="h-4 w-4" />
          </Link>
        </div>
      </section>

      <CtaBand />
    </>
  );
}
