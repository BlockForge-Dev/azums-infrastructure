import { createFileRoute } from "@tanstack/react-router";
import { Link } from "@/components/site/router";
import {
  BookOpen,
  Package,
  FlaskConical,
  Map,
  Network,
  Webhook,
  ArrowRight,
} from "lucide-react";
import {
  PageHero,
  Reveal,
  CodeTabs,
  CtaBand,
  SectionTitle,
} from "@/components/site/ui";
import { NetworkCards } from "@/components/site/visuals";
import { devTabs } from "@/components/site/dev-tabs";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/developers")({
  head: () =>
    meta(
      "Developers",
      "One API for wallets, checkout, payouts and verified outcomes — idempotent requests, signed webhooks and controlled beta access.",
      "/site/developers",
    ),
  component: Developers,
});

const links = [
  {
    to: "/docs",
    icon: BookOpen,
    t: "API documentation",
    d: "Endpoints, auth and idempotency.",
  },
  {
    to: "/docs",
    icon: Package,
    t: "SDKs",
    d: "Download the existing TypeScript SDK and inspect the REST contract.",
  },
  {
    to: "/site/contact",
    icon: FlaskConical,
    t: "Request beta access",
    d: "Tell us about your integration and request access.",
  },
  {
    to: "/docs",
    icon: Map,
    t: "Integration guides",
    d: "From first wallet to first payout.",
  },
  {
    to: "/site/faq",
    icon: Network,
    t: "Supported networks",
    d: "Solana, Base and CCTP routes.",
  },
  {
    to: "/docs",
    icon: Webhook,
    t: "Webhooks",
    d: "Signed events for every lifecycle change.",
  },
] as const;

function Developers() {
  return (
    <>
      <PageHero
        eyebrow="Developers"
        title={
          <>
            Powerful infrastructure.{" "}
            <em>A developer experience that makes sense.</em>
          </>
        }
        body="One auth model, exact integer amounts, idempotency keys on every write, and evidence you can query."
      />
      <section className="mx-auto grid max-w-7xl gap-12 px-5 py-20 lg:grid-cols-2 lg:items-start">
        <div className="grid gap-3 sm:grid-cols-2">
          {links.map((l, i) => (
            <Reveal key={l.t} delay={i * 50}>
              <Link
                to={l.to}
                className="group block h-full rounded-2xl border border-border bg-card p-5 hover:border-primary/50"
              >
                <l.icon className="h-5 w-5 text-primary" />
                <div className="mt-3 font-semibold">{l.t}</div>
                <div className="mt-1 text-sm text-muted-foreground">{l.d}</div>
                <ArrowRight className="mt-3 h-4 w-4 text-primary transition group-hover:translate-x-1" />
              </Link>
            </Reveal>
          ))}
        </div>
        <Reveal delay={150} className="lg:sticky lg:top-24">
          <CodeTabs tabs={devTabs} />
          <p className="mt-3 text-xs text-muted-foreground">
            Read-only examples use the actual existing Rust contract. Financial
            products report their current availability in your workspace.
          </p>
        </Reveal>
      </section>
      <section className="border-t border-border bg-card/40">
        <div className="mx-auto max-w-7xl px-5 py-20">
          <SectionTitle
            eyebrow="Networks"
            title="Supported networks and assets"
          />
          <div className="mt-10">
            <NetworkCards />
          </div>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
