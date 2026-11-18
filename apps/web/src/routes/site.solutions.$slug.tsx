import { Link } from "@/components/site/router";
import { createFileRoute, notFound } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { ArrowRight, Check } from "lucide-react";
import { PageHero, Reveal, CtaBand, SectionTitle } from "@/components/site/ui";
import { solutions, products } from "@/components/site/content";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/solutions/$slug")({
  loader: ({ params }) => {
    const s = solutions.find((x) => x.slug === params.slug);
    if (!s) throw notFound();
    return { slug: s.slug };
  },
  head: ({ loaderData }) => {
    const s = solutions.find((x) => x.slug === loaderData?.slug);
    return s
      ? meta(s.name, s.body, `/site/solutions/${s.slug}`)
      : {
          meta: [
            { title: "Solution · AZUMS" },
            { name: "robots", content: "noindex" },
          ],
        };
  },
  notFoundComponent: () => (
    <div className="mx-auto max-w-xl px-5 py-24 text-center">
      <h1 className="site-display text-4xl">Solution not found</h1>
      <Link to="/site/solutions" className="mt-6 inline-block text-primary">
        See all solutions
      </Link>
    </div>
  ),
  component: SolutionPage,
});

function SolutionPage() {
  const { slug } = Route.useLoaderData();
  const s = solutions.find((x) => x.slug === slug)!;
  const [step, setStep] = useState(0);
  useEffect(() => {
    setStep(0);
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setStep(s.flow.length - 1);
      return;
    }
    const t = window.setInterval(
      () => setStep((v) => (v + 1) % s.flow.length),
      1800,
    );
    return () => window.clearInterval(t);
  }, [s]);
  return (
    <>
      <PageHero eyebrow={s.name} title={s.headline} body={s.body}>
        <div className="mt-6 flex flex-wrap gap-3">
          <Link
            to="/site/contact"
            className="rounded-lg bg-primary px-4 py-2.5 text-sm font-medium text-primary-foreground"
          >
            Talk to us
          </Link>
          <Link
            to="/"
            className="rounded-lg border border-border px-4 py-2.5 text-sm font-medium hover:border-primary/60"
          >
            Request beta access
          </Link>
        </div>
      </PageHero>
      <section className="mx-auto max-w-7xl px-5 py-20">
        <SectionTitle
          eyebrow="The flow"
          title={
            <>
              How it <em>works</em>
            </>
          }
          body="Illustrative simulation."
        />
        <div className="relative mt-12 grid gap-4 md:grid-cols-4">
          <div className="absolute left-0 right-0 top-6 hidden h-px bg-border md:block">
            <div
              className="h-px bg-primary transition-all duration-700"
              style={{ width: `${(step / (s.flow.length - 1)) * 100}%` }}
            />
          </div>
          {s.flow.map((f, k) => (
            <button
              key={f}
              onClick={() => setStep(k)}
              className="relative text-left"
            >
              <span
                className={`relative z-10 flex h-12 w-12 items-center justify-center rounded-full border transition ${k <= step ? "border-primary bg-primary text-primary-foreground shadow-lg shadow-primary/30" : "border-border bg-background text-muted-foreground"}`}
              >
                {k < step ? <Check className="h-5 w-5" /> : k + 1}
              </span>
              <div
                className={`mt-4 font-semibold transition ${k === step ? "text-primary" : ""}`}
              >
                {f}
              </div>
            </button>
          ))}
        </div>
      </section>
      <section className="border-y border-border bg-card/40">
        <div className="mx-auto max-w-7xl px-5 py-20">
          <SectionTitle eyebrow="Products used" title="The building blocks" />
          <div className="mt-10 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {s.products.map((ps, i) => {
              const p = products.find((x) => x.slug === ps)!;
              return (
                <Reveal key={ps} delay={i * 70}>
                  <Link
                    to="/site/products/$slug"
                    params={{ slug: p.slug }}
                    className="group block h-full rounded-2xl border border-border bg-background p-6 hover:border-primary/50"
                  >
                    <p.icon className="h-5 w-5 text-primary" />
                    <div className="mt-4 font-semibold">{p.name}</div>
                    <div className="mt-1 text-sm text-muted-foreground">
                      {p.tagline}
                    </div>
                    <ArrowRight className="mt-4 h-4 w-4 text-primary transition group-hover:translate-x-1" />
                  </Link>
                </Reveal>
              );
            })}
          </div>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
