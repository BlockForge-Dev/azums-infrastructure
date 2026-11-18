import { createFileRoute } from "@tanstack/react-router";
import { Link } from "@/components/site/router";
import { ArrowRight } from "lucide-react";
import { PageHero, Reveal, StatusPill, CtaBand } from "@/components/site/ui";
import { HeroNetwork } from "@/components/site/visuals";
import { products } from "@/components/site/content";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/products/")({
  head: () =>
    meta(
      "Products",
      "Wallets, Collections, Checkout, Payouts, Gas, Treasury, Cross-Chain, Risk, Verified Outcomes, Recovery and a Developer Platform.",
      "/site/products",
    ),
  component: Products,
});

function Products() {
  return (
    <>
      <PageHero
        eyebrow="Products"
        title={
          <>
            The complete stablecoin <em>infrastructure stack.</em>
          </>
        }
        body="Eleven products that share one API, one authorization model and one source of evidence. Use one, or all of them."
      />
      <section className="mx-auto grid max-w-7xl gap-12 px-5 py-20 lg:grid-cols-[1fr_1.1fr]">
        <div className="grid content-start gap-3">
          {products.map((p, i) => (
            <Reveal key={p.slug} delay={i * 40}>
              <Link
                to="/site/products/$slug"
                params={{ slug: p.slug }}
                className="group flex items-center gap-4 rounded-xl border border-border bg-card p-4 transition hover:border-primary/50 hover:shadow-lg"
              >
                <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-primary/12 text-primary">
                  <p.icon className="h-5 w-5" />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2 font-semibold">
                    {p.name}
                    <StatusPill status={p.status} />
                  </div>
                  <div className="text-sm text-muted-foreground">
                    {p.tagline}
                  </div>
                </div>
                <ArrowRight className="h-4 w-4 shrink-0 text-primary transition group-hover:translate-x-1" />
              </Link>
            </Reveal>
          ))}
        </div>
        <div className="lg:sticky lg:top-24 lg:self-start">
          <HeroNetwork />
        </div>
      </section>
      <CtaBand />
    </>
  );
}
