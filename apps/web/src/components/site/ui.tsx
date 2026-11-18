import { Link } from "./router";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Menu, Moon, Sun, X, Copy, Check, ArrowRight } from "lucide-react";
import { BrandMark } from "@/components/brand";
import { useTheme } from "./theme";

export function Reveal({
  children,
  delay = 0,
  className = "",
}: {
  children: ReactNode;
  delay?: number;
  className?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [inView, setInView] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(
      ([e]) => {
        if (e?.isIntersecting) {
          setInView(true);
          io.disconnect();
        }
      },
      { threshold: 0.12 },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return (
    <div
      ref={ref}
      style={{ transitionDelay: `${delay}ms` }}
      className={`lp-reveal ${inView ? "is-in" : ""} ${className}`}
    >
      {children}
    </div>
  );
}

export function Eyebrow({ children }: { children: ReactNode }) {
  return (
    <p className="font-mono text-xs uppercase tracking-[0.2em] text-primary">
      {children}
    </p>
  );
}

export function SectionTitle({
  eyebrow,
  title,
  body,
  center,
}: {
  eyebrow: string;
  title: ReactNode;
  body?: ReactNode;
  center?: boolean;
}) {
  return (
    <Reveal className={center ? "mx-auto max-w-3xl text-center" : "max-w-3xl"}>
      <Eyebrow>{eyebrow}</Eyebrow>
      <h2 className="site-display mt-3 text-3xl leading-[1.1] sm:text-5xl">
        {title}
      </h2>
      {body && (
        <p className="mt-4 text-base text-muted-foreground sm:text-lg">
          {body}
        </p>
      )}
    </Reveal>
  );
}

export function StatusPill({ status }: { status: string }) {
  return (
    <span className="inline-flex items-center gap-1.5 rounded-full border border-border bg-card px-2.5 py-0.5 text-[11px] font-medium text-muted-foreground">
      <span
        className={`h-1.5 w-1.5 rounded-full ${status === "Sandbox" ? "bg-primary" : "bg-muted-foreground"}`}
      />
      {status}
    </span>
  );
}

function ThemeToggle() {
  const { dark, toggleTheme } = useTheme();
  return (
    <button
      onClick={toggleTheme}
      aria-label={dark ? "Switch to light mode" : "Switch to dark mode"}
      className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-md border border-border bg-card text-muted-foreground transition hover:text-foreground"
    >
      {dark ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
    </button>
  );
}

const nav = [
  { to: "/site/products", label: "Products" },
  { to: "/site/solutions", label: "Solutions" },
  { to: "/site/developers", label: "Developers" },
  { to: "/site/pricing", label: "Pricing" },
  { to: "/site/security", label: "Security" },
  { to: "/site/faq", label: "FAQ" },
] as const;

export function SiteHeader() {
  const [open, setOpen] = useState(false);
  return (
    <header className="sticky top-0 z-40 border-b border-border bg-card">
      <div className="mx-auto flex max-w-7xl items-center justify-between gap-3 px-5 py-3">
        <Link
          to="/site"
          className="flex items-center gap-2 font-semibold tracking-tight"
          onClick={() => setOpen(false)}
        >
          <span className="text-primary">
            <BrandMark />
          </span>{" "}
          AZUMS
        </Link>
        <nav
          className="hidden items-center gap-1 text-sm lg:flex"
          aria-label="Main"
        >
          {nav.map((n) => (
            <Link
              key={n.to}
              to={n.to}
              className="rounded-md px-3 py-2 text-muted-foreground transition hover:text-foreground"
              activeProps={{ className: "text-foreground" }}
            >
              {n.label}
            </Link>
          ))}
        </nav>
        <div className="flex items-center gap-2">
          <ThemeToggle />
          <Link
            to="/site/contact"
            className="hidden rounded-md border border-border px-3 py-2 text-sm font-medium hover:border-primary/60 sm:inline-flex"
          >
            Talk to us
          </Link>
          <Link
            to="/"
            className="hidden rounded-md bg-primary px-3 py-2 text-sm font-medium text-primary-foreground hover:bg-primary/90 sm:inline-flex"
          >
            Start building
          </Link>
          <button
            className="inline-flex h-9 w-9 items-center justify-center rounded-md border border-border lg:hidden"
            aria-label={open ? "Close menu" : "Open menu"}
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            {open ? <X className="h-4 w-4" /> : <Menu className="h-4 w-4" />}
          </button>
        </div>
      </div>
      {open && (
        <nav
          className="border-t border-border bg-background px-5 py-3 lg:hidden"
          aria-label="Mobile"
        >
          {nav.map((n) => (
            <Link
              key={n.to}
              to={n.to}
              onClick={() => setOpen(false)}
              className="block rounded-md px-2 py-2.5 text-base"
            >
              {n.label}
            </Link>
          ))}
          <div className="mt-2 flex gap-2">
            <Link
              to="/site/contact"
              onClick={() => setOpen(false)}
              className="flex-1 rounded-md border border-border px-3 py-2.5 text-center text-sm font-medium"
            >
              Talk to us
            </Link>
            <Link
              to="/"
              className="flex-1 rounded-md bg-primary px-3 py-2.5 text-center text-sm font-medium text-primary-foreground"
            >
              Start building
            </Link>
          </div>
        </nav>
      )}
    </header>
  );
}

export function SiteFooter() {
  const cols: {
    h: string;
    links: { to: string; label: string; hash?: string }[];
  }[] = [
    {
      h: "Products",
      links: [
        { to: "/site/products", label: "All products" },
        { to: "/site/products/wallets", label: "Wallets" },
        { to: "/site/products/payouts", label: "Payouts" },
        { to: "/site/products/verified-outcomes", label: "Verified Outcomes" },
      ],
    },
    {
      h: "Solutions",
      links: [
        { to: "/site/solutions/fintech", label: "Fintech" },
        { to: "/site/solutions/cross-border", label: "Cross-border" },
        { to: "/site/solutions/marketplaces", label: "Marketplaces" },
        { to: "/site/solutions/treasury", label: "Treasury" },
      ],
    },
    {
      h: "Developers",
      links: [
        { to: "/site/developers", label: "Overview" },
        { to: "/docs", label: "API docs" },
        { to: "/developers", label: "Developer console" },
        { to: "/site/faq", label: "FAQ" },
      ],
    },
    {
      h: "Company",
      links: [
        { to: "/site/pricing", label: "Pricing" },
        { to: "/site/security", label: "Security" },
        { to: "/site/contact", label: "Contact" },
        { to: "/site/legal", label: "Terms & Privacy" },
      ],
    },
  ];
  return (
    <footer className="border-t border-border bg-card/40">
      <div className="mx-auto grid max-w-7xl gap-10 px-5 py-14 sm:grid-cols-2 lg:grid-cols-[1.4fr_repeat(4,1fr)]">
        <div>
          <Link to="/site" className="flex items-center gap-2 font-semibold">
            <span className="text-primary">
              <BrandMark />
            </span>{" "}
            AZUMS
          </Link>
          <p className="mt-3 max-w-xs text-sm text-muted-foreground">
            Non-custodial stablecoin infrastructure. Private beta targeted for
            May 2027.
          </p>
          <p className="mt-4 inline-flex items-center gap-2 rounded-full border border-border px-3 py-1 text-xs text-muted-foreground">
            <span className="h-1.5 w-1.5 rounded-full bg-primary" /> Private
            development · Production payments closed
          </p>
        </div>
        {cols.map((c) => (
          <div key={c.h}>
            <h3 className="text-sm font-semibold">{c.h}</h3>
            <ul className="mt-3 space-y-2 text-sm text-muted-foreground">
              {c.links.map((l) => (
                <li key={l.label}>
                  <Link to={l.to} className="hover:text-foreground">
                    {l.label}
                  </Link>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
      <div className="border-t border-border/70">
        <div className="mx-auto flex max-w-7xl flex-wrap justify-between gap-2 px-5 py-5 text-xs text-muted-foreground">
          <span>© 2026 AZUMS</span>
          <a
            href="mailto:support@getazums.com"
            className="hover:text-foreground"
          >
            support@getazums.com
          </a>
        </div>
      </div>
    </footer>
  );
}

export function CodeTabs({
  tabs,
}: {
  tabs: { label: string; code: string; response?: string }[];
}) {
  const [i, setI] = useState(0);
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState(false);
  const t = tabs[i]!;
  return (
    <div className="overflow-hidden rounded-2xl border border-border bg-[var(--site-code)] shadow-2xl">
      <div className="flex items-center justify-between gap-2 border-b border-border/70 px-3">
        <div className="flex min-w-0 gap-1 overflow-x-auto" role="tablist">
          {tabs.map((tb, k) => (
            <button
              key={tb.label}
              role="tab"
              aria-selected={k === i}
              onClick={() => {
                setI(k);
                setCopied(false);
                setCopyError(false);
              }}
              className={`whitespace-nowrap border-b-2 px-3 py-3 text-xs font-medium transition ${k === i ? "border-primary text-foreground" : "border-transparent text-muted-foreground hover:text-foreground"}`}
            >
              {tb.label}
            </button>
          ))}
        </div>
        <button
          onClick={async () => {
            setCopied(false);
            setCopyError(false);
            try {
              if (!navigator.clipboard) throw Error("Clipboard unavailable");
              await navigator.clipboard.writeText(t.code);
              setCopied(true);
            } catch {
              setCopyError(true);
            }
          }}
          aria-label="Copy code"
          className="inline-flex shrink-0 items-center gap-1 rounded-md px-2 py-1 text-xs text-muted-foreground hover:text-foreground"
        >
          {copied ? (
            <Check className="h-3.5 w-3.5 text-primary" />
          ) : (
            <Copy className="h-3.5 w-3.5" />
          )}
          {copied ? "Copied" : "Copy"}
        </button>
      </div>
      {copyError && (
        <p role="status" className="px-5 pt-3 text-xs text-muted-foreground">
          Copy failed. Select the code to copy it manually.
        </p>
      )}
      <pre className="overflow-x-auto p-5 font-mono text-[12.5px] leading-relaxed">
        <Highlight code={t.code} />
      </pre>
      {t.response && (
        <div className="border-t border-border/70 bg-background/40">
          <div className="px-5 pt-3 text-[11px] uppercase tracking-wider text-muted-foreground">
            Example response · illustrative
          </div>
          <pre className="overflow-x-auto px-5 pb-4 pt-2 font-mono text-[12px] leading-relaxed text-muted-foreground">
            {t.response}
          </pre>
        </div>
      )}
    </div>
  );
}

function Highlight({ code }: { code: string }) {
  const parts = code.split(
    /("[^"]*"|\/\/.*|\b(?:const|await|import|from|new|return|GET|POST)\b)/g,
  );
  return (
    <>
      {parts.map((p, k) => {
        if (!p) return null;
        if (p.startsWith('"'))
          return (
            <span key={k} className="text-primary">
              {p}
            </span>
          );
        if (p.startsWith("//"))
          return (
            <span key={k} className="text-muted-foreground italic">
              {p}
            </span>
          );
        if (/^(const|await|import|from|new|return|GET|POST)$/.test(p))
          return (
            <span key={k} className="site-kw">
              {p}
            </span>
          );
        return <span key={k}>{p}</span>;
      })}
    </>
  );
}

export function CtaBand() {
  return (
    <section className="relative overflow-hidden border-t border-border">
      <div className="lp-orb left-1/2 top-0 h-80 w-80 -translate-x-1/2 bg-primary/25" />
      <Reveal className="relative mx-auto max-w-4xl px-5 py-24 text-center">
        <h2 className="site-display text-4xl sm:text-6xl">
          Bring us your payment workflow.
        </h2>
        <p className="mx-auto mt-4 max-w-xl text-muted-foreground">
          Tell us what you're building and which routes you need. We're
          onboarding private pilot partners ahead of the May 2027 beta.
        </p>
        <div className="mt-8 flex flex-wrap justify-center gap-3">
          <Link
            to="/site/contact"
            className="group inline-flex items-center gap-2 rounded-lg bg-primary px-5 py-3 font-medium text-primary-foreground shadow-lg shadow-primary/25"
          >
            Talk to us{" "}
            <ArrowRight className="h-4 w-4 transition group-hover:translate-x-1" />
          </Link>
          <Link
            to="/"
            className="rounded-lg border border-border bg-card px-5 py-3 font-medium hover:border-primary/60"
          >
            Open the console
          </Link>
        </div>
      </Reveal>
    </section>
  );
}

export function PageHero({
  eyebrow,
  title,
  body,
  children,
}: {
  eyebrow: string;
  title: ReactNode;
  body: ReactNode;
  children?: ReactNode;
}) {
  return (
    <section className="relative overflow-hidden border-b border-border">
      <div className="lp-grid pointer-events-none absolute inset-0" />
      <div className="lp-orb right-[-10%] top-[-20%] h-80 w-80 bg-primary/20" />
      <div className="relative mx-auto max-w-7xl px-5 pb-16 pt-16 sm:pt-24">
        <Reveal>
          <Eyebrow>{eyebrow}</Eyebrow>
          <h1 className="site-display mt-4 max-w-4xl text-4xl leading-[1.05] sm:text-6xl">
            {title}
          </h1>
          <p className="mt-5 max-w-2xl text-lg text-muted-foreground">{body}</p>
          {children}
        </Reveal>
      </div>
    </section>
  );
}
