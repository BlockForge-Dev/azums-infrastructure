import { Link } from "@/components/site/router";
import { createFileRoute, notFound } from "@tanstack/react-router";
import { ArrowRight, Check, X } from "lucide-react";
import {
  PageHero,
  Reveal,
  StatusPill,
  CodeTabs,
  CtaBand,
  Eyebrow,
} from "@/components/site/ui";
import { products } from "@/components/site/content";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/products/$slug")({
  loader: ({ params }) => {
    const p = products.find((x) => x.slug === params.slug);
    if (!p) throw notFound();
    return { slug: p.slug };
  },
  head: ({ loaderData }) => {
    const p = products.find((x) => x.slug === loaderData?.slug);
    return p
      ? meta(p.name, `${p.tagline} ${p.solution}`, `/site/products/${p.slug}`)
      : {
          meta: [
            { title: "Product · AZUMS" },
            { name: "robots", content: "noindex" },
          ],
        };
  },
  notFoundComponent: () => (
    <div className="mx-auto max-w-xl px-5 py-24 text-center">
      <h1 className="site-display text-4xl">Product not found</h1>
      <Link to="/site/products" className="mt-6 inline-block text-primary">
        See all products
      </Link>
    </div>
  ),
  component: ProductPage,
});

function ProductPage() {
  const { slug } = Route.useLoaderData();
  const p = products.find((x) => x.slug === slug)!;
  const idx = products.indexOf(p);
  const next = products[(idx + 1) % products.length]!;
  return (
    <>
      <PageHero eyebrow={p.name} title={p.tagline} body={p.solution}>
        <div className="mt-6 flex flex-wrap items-center gap-3">
          <StatusPill status={p.status} />
          <Link
            to="/site/contact"
            className="rounded-lg bg-primary px-4 py-2.5 text-sm font-medium text-primary-foreground"
          >
            Talk to us
          </Link>
          <Link
            to="/docs"
            className="rounded-lg border border-border px-4 py-2.5 text-sm font-medium hover:border-primary/60"
          >
            Read the docs
          </Link>
        </div>
      </PageHero>
      <section className="mx-auto grid max-w-7xl gap-6 px-5 py-20 md:grid-cols-2">
        <Reveal>
          <div className="h-full rounded-2xl border border-border bg-card p-7">
            <Eyebrow>The problem</Eyebrow>
            <p className="mt-4 flex gap-3 text-lg">
              <X className="mt-1 h-5 w-5 shrink-0 text-destructive" />
              {p.problem}
            </p>
          </div>
        </Reveal>
        <Reveal delay={120}>
          <div className="h-full rounded-2xl border border-primary/40 bg-primary/5 p-7">
            <Eyebrow>How Azums solves it</Eyebrow>
            <ul className="mt-4 space-y-3">
              {p.points.map((pt) => (
                <li key={pt} className="flex gap-3">
                  <Check className="mt-0.5 h-5 w-5 shrink-0 text-primary" />
                  {pt}
                </li>
              ))}
            </ul>
          </div>
        </Reveal>
      </section>
      <section className="border-y border-border bg-card/40">
        <div className="mx-auto grid max-w-7xl gap-10 px-5 py-20 lg:grid-cols-2 lg:items-center">
          <Reveal>
            <Eyebrow>Example use case</Eyebrow>
            <p className="site-display mt-4 text-3xl leading-snug sm:text-4xl">
              “{p.useCase}”
            </p>
            <p className="mt-3 text-sm text-muted-foreground">
              Illustrative scenario.
            </p>
          </Reveal>
          <Reveal delay={150}>
            <CodeTabs
              tabs={[{ label: "Actual contract reference", code: p.code }]}
            />
          </Reveal>
        </div>
      </section>
      <section className="mx-auto max-w-7xl px-5 py-16">
        <Link
          to="/site/products/$slug"
          params={{ slug: next.slug }}
          className="group flex items-center justify-between gap-4 rounded-2xl border border-border bg-card p-6 hover:border-primary/50"
        >
          <div>
            <div className="text-sm text-muted-foreground">Next product</div>
            <div className="site-display mt-1 text-3xl">{next.name}</div>
          </div>
          <ArrowRight className="h-6 w-6 text-primary transition group-hover:translate-x-1" />
        </Link>
      </section>
      <CtaBand />
    </>
  );
}
