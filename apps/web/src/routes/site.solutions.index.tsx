import { createFileRoute } from "@tanstack/react-router";
import { Link } from "@/components/site/router";
import { ArrowRight } from "lucide-react";
import { PageHero, Reveal, CtaBand } from "@/components/site/ui";
import { solutions } from "@/components/site/content";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/solutions/")({
  head: () =>
    meta(
      "Solutions",
      "Stablecoin infrastructure for fintechs, cross-border payments, marketplaces, enterprise treasury and developers.",
      "/site/solutions",
    ),
  component: Solutions,
});

function Solutions() {
  return (
    <>
      <PageHero
        eyebrow="Solutions"
        title={
          <>
            Built for teams that <em>move money.</em>
          </>
        }
        body="Five ways businesses use Azums. Each scenario is illustrative."
      />
      <section className="mx-auto grid max-w-7xl gap-5 px-5 py-20 md:grid-cols-2">
        {solutions.map((s, i) => (
          <Reveal
            key={s.slug}
            delay={i * 80}
            className={i === 0 ? "md:col-span-2" : ""}
          >
            <Link
              to="/site/solutions/$slug"
              params={{ slug: s.slug }}
              className="group relative flex h-full flex-col overflow-hidden rounded-3xl border border-border bg-card p-8 transition hover:border-primary/50 hover:shadow-2xl"
            >
              <div className="lp-orb right-[-10%] top-[-30%] h-56 w-56 bg-primary/10 opacity-0 transition group-hover:opacity-100" />
              <s.icon className="relative h-7 w-7 text-primary" />
              <h2 className="site-display relative mt-6 text-3xl sm:text-4xl">
                {s.name}
              </h2>
              <p className="relative mt-2 max-w-xl text-muted-foreground">
                {s.body}
              </p>
              <div className="relative mt-6 flex flex-wrap gap-2">
                {s.flow.map((f, k) => (
                  <span
                    key={f}
                    className="rounded-full border border-border bg-background px-3 py-1 text-xs"
                  >
                    {k + 1}. {f}
                  </span>
                ))}
              </div>
              <span className="relative mt-6 inline-flex items-center gap-1 text-sm font-medium text-primary">
                Explore{" "}
                <ArrowRight className="h-4 w-4 transition group-hover:translate-x-1" />
              </span>
            </Link>
          </Reveal>
        ))}
      </section>
      <CtaBand />
    </>
  );
}
