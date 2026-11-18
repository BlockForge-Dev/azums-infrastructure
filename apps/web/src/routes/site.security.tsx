import { createFileRoute } from "@tanstack/react-router";
import {
  KeyRound,
  Layers,
  ShieldCheck,
  Eye,
  Scale,
  Server,
  Activity,
  Lock,
} from "lucide-react";
import { PageHero, Reveal, CtaBand } from "@/components/site/ui";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/security")({
  head: () =>
    meta(
      "Trust & security",
      "How Azums approaches customer-controlled signing, authorization, evidence integrity and platform isolation.",
      "/site/security",
    ),
  component: Security,
});

const items = [
  [
    KeyRound,
    "Customer-controlled signing",
    "Signing authority stays with your business, your customers or a supported non-custodial provider. Azums is designed never to collect private keys.",
  ],
  [
    Layers,
    "Separation of funds and revenue",
    "Customer funds remain in customer-controlled wallets. Azums platform charges are billed separately and never drawn from customer balances.",
  ],
  [
    ShieldCheck,
    "Transaction authorization",
    "Requests pass balance checks, policy limits and explicit approvals before a signer is asked to authorize.",
  ],
  [
    Eye,
    "Evidence integrity",
    "Outcomes are recorded alongside the evidence that supports them. Disagreeing evidence goes to human review.",
  ],
  [
    Scale,
    "Risk & screening integrations",
    "Supported screening providers and risk rules run inline with authorization, with a reviewed alert queue.",
  ],
  [
    Server,
    "Platform isolation",
    "Tenant data and permissions are scoped per organization across the API.",
  ],
  [
    Activity,
    "Lifecycle transparency",
    "Every request carries its original identity through attempts, evidence and outcome.",
  ],
  [
    Lock,
    "Operational reliability",
    "Idempotent writes and evidence-based recovery are intended to prevent double-sends on retries and timeouts.",
  ],
] as const;

function Security() {
  return (
    <>
      <PageHero
        eyebrow="Trust & security"
        title={
          <>
            Designed so <em>you</em> hold the keys.
          </>
        }
        body="These are the controls the platform is designed around. Azums does not currently claim any certifications, audits or regulatory licenses."
      />
      <section className="mx-auto grid max-w-7xl gap-4 px-5 py-20 sm:grid-cols-2">
        {items.map(([Icon, t, d], i) => (
          <Reveal key={t} delay={(i % 2) * 100}>
            <div className="h-full rounded-2xl border border-border bg-card p-7 transition hover:border-primary/50">
              <Icon className="h-6 w-6 text-primary" />
              <h2 className="mt-4 text-lg font-semibold">{t}</h2>
              <p className="mt-2 text-sm text-muted-foreground">{d}</p>
            </div>
          </Reveal>
        ))}
      </section>
      <CtaBand />
    </>
  );
}
