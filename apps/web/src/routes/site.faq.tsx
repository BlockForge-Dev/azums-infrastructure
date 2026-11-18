import { createFileRoute } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { ChevronDown, Search } from "lucide-react";
import { PageHero, CtaBand } from "@/components/site/ui";
import { faqGroups } from "@/components/site/content";
import { meta } from "@/components/site/meta";

export const Route = createFileRoute("/site/faq")({
  head: () => ({
    ...meta(
      "FAQ",
      "Answers about Azums wallets, payments, financial controls, developers and pricing.",
      "/site/faq",
    ),
    scripts: [
      {
        type: "application/ld+json",
        children: JSON.stringify({
          "@context": "https://schema.org",
          "@type": "FAQPage",
          mainEntity: faqGroups.flatMap((g) =>
            g.items.map(([q, a]) => ({
              "@type": "Question",
              name: q,
              acceptedAnswer: { "@type": "Answer", text: a },
            })),
          ),
        }),
      },
    ],
  }),
  component: Faq,
});

function Faq() {
  const [q, setQ] = useState("");
  const [cat, setCat] = useState("All");
  const [open, setOpen] = useState<string | null>(null);
  const groups = useMemo(
    () =>
      faqGroups
        .filter((g) => cat === "All" || g.name === cat)
        .map((g) => ({
          ...g,
          items: g.items.filter(([a, b]) =>
            (a + b).toLowerCase().includes(q.toLowerCase()),
          ),
        }))
        .filter((g) => g.items.length),
    [q, cat],
  );
  return (
    <>
      <PageHero
        eyebrow="FAQ"
        title={
          <>
            Clarity <em>before</em> the first integration.
          </>
        }
        body="Search or browse by category."
      >
        <div className="mt-8 flex max-w-xl items-center gap-2 rounded-xl border border-border bg-card px-4 focus-within:border-primary">
          <Search className="h-4 w-4 shrink-0 text-muted-foreground" />
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Search questions"
            aria-label="Search questions"
            className="w-full bg-transparent py-3 outline-hidden"
          />
        </div>
        <div className="mt-4 flex flex-wrap gap-2">
          {["All", ...faqGroups.map((g) => g.name)].map((c) => (
            <button
              key={c}
              onClick={() => setCat(c)}
              aria-pressed={cat === c}
              className={`rounded-full border px-3 py-1 text-sm ${cat === c ? "border-primary bg-primary text-primary-foreground" : "border-border text-muted-foreground hover:text-foreground"}`}
            >
              {c}
            </button>
          ))}
        </div>
      </PageHero>
      <section className="mx-auto max-w-3xl px-5 py-16">
        {groups.length === 0 && (
          <p className="text-center text-muted-foreground">
            No questions match “{q}”.
          </p>
        )}
        {groups.map((g) => (
          <div key={g.name} className="mb-10">
            <h2 className="font-mono text-xs uppercase tracking-[0.2em] text-primary">
              {g.name}
            </h2>
            <div className="mt-4 space-y-2">
              {g.items.map(([question, answer]) => {
                const isOpen = open === question;
                return (
                  <div
                    key={question}
                    className="rounded-xl border border-border bg-card"
                  >
                    <button
                      aria-expanded={isOpen}
                      onClick={() => setOpen(isOpen ? null : question)}
                      className="flex w-full items-center justify-between gap-4 px-5 py-4 text-left font-medium"
                    >
                      {question}
                      <ChevronDown
                        className={`h-4 w-4 shrink-0 transition ${isOpen ? "rotate-180" : ""}`}
                      />
                    </button>
                    <div
                      className={`grid transition-all duration-300 ${isOpen ? "grid-rows-[1fr]" : "grid-rows-[0fr]"}`}
                    >
                      <div className="overflow-hidden">
                        <p className="px-5 pb-4 text-sm text-muted-foreground">
                          {answer}
                        </p>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        ))}
      </section>
      <CtaBand />
    </>
  );
}
