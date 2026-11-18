import { useEffect, useState } from "react";
import {
  Wallet,
  Inbox,
  ShoppingBag,
  Send,
  Landmark,
  BadgeCheck,
  KeyRound,
  ShieldCheck,
  Check,
  Smartphone,
  FileCheck2,
  Wand2,
  LifeBuoy,
  SlidersHorizontal,
  Receipt,
} from "lucide-react";

function useCycle(n: number, ms: number) {
  const [i, setI] = useState(0);
  const [paused, setPaused] = useState(false);
  useEffect(() => {
    if (
      paused ||
      typeof window === "undefined" ||
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    )
      return;
    const t = window.setInterval(() => setI((v) => (v + 1) % n), ms);
    return () => window.clearInterval(t);
  }, [n, ms, paused]);
  return [
    i,
    (k: number) => {
      setI(k);
      setPaused(true);
    },
  ] as const;
}

const modules = [
  {
    name: "Wallets",
    icon: Wallet,
    net: "Solana",
    detail: "Provisioning requires customer-controlled signing",
  },
  {
    name: "Collections",
    icon: Inbox,
    net: "Base",
    detail: "Match verified deposits to their business obligation",
  },
  {
    name: "Checkout",
    icon: ShoppingBag,
    net: "Solana",
    detail: "Verify asset, amount, expiry and payment evidence",
  },
  {
    name: "Payouts",
    icon: Send,
    net: "Solana",
    detail: "Apply backend approval policy before signing",
  },
  {
    name: "Treasury",
    icon: Landmark,
    net: "Base",
    detail: "Treasury movements require explicit authorization",
  },
];
const stages = [
  "Requested",
  "Policy checked",
  "Customer signed",
  "On-chain",
  "Verified outcome",
];

export function HeroNetwork() {
  const [active, select] = useCycle(modules.length, 3200);
  const m = modules[active]!;
  const [stage, setStage] = useState(0);
  useEffect(() => {
    setStage(0);
    if (
      typeof window === "undefined" ||
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    ) {
      setStage(stages.length - 1);
      return;
    }
    const t = window.setInterval(
      () => setStage((s) => Math.min(s + 1, stages.length - 1)),
      520,
    );
    return () => window.clearInterval(t);
  }, [active]);
  const ys = [40, 95, 150, 205, 260];
  return (
    <div className="relative mx-auto w-full max-w-xl">
      <div className="absolute -inset-8 rounded-[2rem] bg-primary/15 blur-3xl" />
      <div className="site-glass relative rounded-3xl p-4 sm:p-5">
        <div className="flex items-center justify-between text-[11px] text-muted-foreground">
          <span className="font-mono">azums · orchestration</span>
          <span className="flex items-center gap-1.5 text-primary">
            <span className="lp-dot h-1.5 w-1.5 rounded-full bg-primary" />
            workflow illustration
          </span>
        </div>
        <svg
          viewBox="0 0 400 300"
          className="mt-2 w-full"
          role="img"
          aria-label={`Your app connects to Azums, which routes ${m.name} to ${m.net}`}
        >
          {/* app → azums */}
          <path
            d="M58 150 C 90 150, 100 150, 140 150"
            className="lp-flow"
            stroke="var(--primary)"
            strokeWidth="1.5"
            fill="none"
          />
          {ys.map((y, k) => (
            <path
              key={k}
              d={`M175 150 C 200 150, 200 ${y}, 225 ${y}`}
              stroke={k === active ? "var(--primary)" : "var(--border)"}
              strokeWidth={k === active ? 1.8 : 1}
              fill="none"
              className={k === active ? "lp-flow" : ""}
            />
          ))}
          {ys.map((y, k) => (
            <path
              key={`o${k}`}
              d={`M305 ${y} C 325 ${y}, 330 ${modules[k]!.net === "Solana" ? 95 : 215}, 345 ${modules[k]!.net === "Solana" ? 95 : 215}`}
              stroke={k === active ? "var(--primary)" : "var(--border)"}
              strokeWidth={k === active ? 1.8 : 1}
              fill="none"
              className={k === active ? "lp-flow" : ""}
            />
          ))}
          {/* app node */}
          <g>
            <rect
              x="8"
              y="122"
              width="50"
              height="56"
              rx="12"
              fill="var(--card)"
              stroke="var(--border)"
            />
            <text
              x="33"
              y="155"
              textAnchor="middle"
              fontSize="9"
              fill="var(--muted-foreground)"
            >
              Your app
            </text>
          </g>
          {/* azums core */}
          <g>
            <circle
              cx="158"
              cy="150"
              r="26"
              fill="var(--primary)"
              opacity="0.12"
              className="lp-dot"
            />
            <circle cx="158" cy="150" r="18" fill="var(--primary)" />
            <text
              x="158"
              y="153"
              textAnchor="middle"
              fontSize="8"
              fontWeight="700"
              fill="var(--primary-foreground)"
            >
              AZUMS
            </text>
          </g>
          {/* modules */}
          {modules.map((mod, k) => (
            <g
              key={mod.name}
              onMouseEnter={() => select(k)}
              onClick={() => select(k)}
              style={{ cursor: "pointer" }}
            >
              <rect
                x="225"
                y={ys[k]! - 16}
                width="80"
                height="32"
                rx="9"
                fill={k === active ? "var(--primary)" : "var(--card)"}
                stroke={k === active ? "var(--primary)" : "var(--border)"}
                style={{ transition: "fill .3s" }}
              />
              <text
                x="265"
                y={ys[k]! + 3.5}
                textAnchor="middle"
                fontSize="10"
                fontWeight="600"
                fill={
                  k === active
                    ? "var(--primary-foreground)"
                    : "var(--foreground)"
                }
              >
                {mod.name}
              </text>
            </g>
          ))}
          {/* chains */}
          {[
            ["Solana", 95],
            ["Base", 215],
          ].map(([n, y]) => (
            <g key={n as string}>
              <rect
                x="345"
                y={(y as number) - 22}
                width="50"
                height="44"
                rx="22"
                fill="var(--card)"
                stroke={m.net === n ? "var(--primary)" : "var(--border)"}
                strokeWidth={m.net === n ? 2 : 1}
              />
              <text
                x="370"
                y={(y as number) + 3.5}
                textAnchor="middle"
                fontSize="9.5"
                fontWeight="600"
                fill="var(--foreground)"
              >
                {n}
              </text>
            </g>
          ))}
        </svg>
        <div className="mt-2 rounded-2xl border border-border bg-background/70 p-3.5">
          <div className="flex items-center justify-between gap-3">
            <div className="flex min-w-0 items-center gap-2.5">
              <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-primary/15 text-primary">
                <m.icon className="h-4 w-4" />
              </span>
              <div className="min-w-0">
                <div className="text-sm font-semibold">
                  {m.name} · {m.net}
                </div>
                <div className="truncate text-xs text-muted-foreground">
                  {m.detail}
                </div>
              </div>
            </div>
            {stage === stages.length - 1 && (
              <BadgeCheck className="h-5 w-5 shrink-0 text-primary" />
            )}
          </div>
          <ol className="mt-3 grid grid-cols-5 gap-1">
            {stages.map((s, k) => (
              <li key={s} className="min-w-0">
                <div
                  className={`h-1 rounded-full transition-colors duration-300 ${k <= stage ? "bg-primary" : "bg-border"}`}
                />
                <div
                  className={`mt-1.5 truncate text-[10px] ${k <= stage ? "text-foreground" : "text-muted-foreground"}`}
                >
                  {s}
                </div>
              </li>
            ))}
          </ol>
        </div>
      </div>
    </div>
  );
}

const journey = [
  {
    t: "Create wallet",
    net: "Solana",
    icon: Wallet,
    d: "Provisioning requires a customer-controlled signer. Azums does not collect private keys.",
    ev: "signer: customer_controlled",
  },
  {
    t: "Receive payment",
    net: "Base",
    icon: Inbox,
    d: "Use only a destination issued by the backend for the selected asset and network.",
    ev: "destination: backend-issued only",
  },
  {
    t: "Verify deposit",
    net: "Base",
    icon: FileCheck2,
    d: "Asset, network and exact amount are matched to the open invoice.",
    ev: "amount: exact asset units",
  },
  {
    t: "Execute payout",
    net: "Solana",
    icon: Send,
    d: "The backend applies the approval policy; the customer's signer authorizes any supported payment.",
    ev: "authorization: customer-controlled",
  },
  {
    t: "Manage treasury",
    net: "Solana",
    icon: Landmark,
    d: "A treasury movement requires an approved rule and explicit signing authorization.",
    ev: "rule: backend-approved only",
  },
  {
    t: "Verify outcome",
    net: "Solana",
    icon: BadgeCheck,
    d: "A business obligation may be fulfilled only when backend-verified evidence agrees.",
    ev: "outcome: determined from verified evidence",
  },
];

export function WorkflowJourney() {
  const [i, select] = useCycle(journey.length, 2800);
  const s = journey[i]!;
  return (
    <div className="grid gap-6 lg:grid-cols-[1fr_1.1fr]">
      <ol className="space-y-2">
        {journey.map((j, k) => (
          <li key={j.t}>
            <button
              onClick={() => select(k)}
              aria-current={k === i ? "step" : undefined}
              className={`flex w-full items-center gap-3 rounded-xl border px-4 py-3 text-left transition ${k === i ? "border-primary/60 bg-primary/10" : "border-border bg-card hover:border-primary/30"}`}
            >
              <span
                className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-semibold ${k < i ? "bg-primary text-primary-foreground" : k === i ? "bg-primary/20 text-primary" : "bg-muted text-muted-foreground"}`}
              >
                {k < i ? <Check className="h-3.5 w-3.5" /> : k + 1}
              </span>
              <span className="min-w-0 flex-1 font-medium">{j.t}</span>
              <span className="shrink-0 text-xs text-muted-foreground">
                {j.net}
              </span>
            </button>
          </li>
        ))}
      </ol>
      <div className="site-glass relative overflow-hidden rounded-3xl p-6">
        <div className="lp-grid pointer-events-none absolute inset-0 opacity-60" />
        <div key={i} className="site-swap relative">
          <div className="flex items-center justify-between">
            <span className="flex h-12 w-12 items-center justify-center rounded-2xl bg-primary text-primary-foreground shadow-lg shadow-primary/30">
              <s.icon className="h-6 w-6" />
            </span>
            <span
              className={`rounded-full px-3 py-1 text-xs font-medium ${s.net === "Base" ? "site-base" : "site-solana"}`}
            >
              {s.net}
            </span>
          </div>
          <h3 className="site-display mt-6 text-3xl">{s.t}</h3>
          <p className="mt-3 text-muted-foreground">{s.d}</p>
          <div className="mt-6 grid grid-cols-3 items-center gap-2 text-center text-[11px]">
            <div className="rounded-xl border border-border bg-background/70 p-3">
              <KeyRound className="mx-auto mb-1 h-4 w-4 text-primary" />
              Customer signer
            </div>
            <div className="relative h-px bg-border">
              <span className="site-packet absolute -top-1 h-2 w-2 rounded-full bg-primary" />
            </div>
            <div className="rounded-xl border border-border bg-background/70 p-3">
              <ShieldCheck className="mx-auto mb-1 h-4 w-4 text-primary" />
              {s.net} network
            </div>
          </div>
          <div className="mt-5 rounded-xl border border-border bg-background/80 px-4 py-3 font-mono text-xs">
            <span className="text-muted-foreground">evidence › </span>
            <span className="text-primary">{s.ev}</span>
          </div>
          <p className="mt-4 text-[11px] text-muted-foreground">
            Workflow illustration · not transaction activity
          </p>
        </div>
      </div>
    </div>
  );
}

const diffs = [
  {
    t: "Provider freedom",
    icon: Smartphone,
    d: "Integrate compatible existing signing infrastructure, or use supported wallet provisioning integrations. Switch providers without rewriting your product.",
    rows: [
      "Your existing signer",
      "Supported provisioning provider",
      "Customer device wallet",
    ],
  },
  {
    t: "Verified Outcomes",
    icon: BadgeCheck,
    d: "Know not only whether a transaction succeeded, but which business obligation it fulfilled and what evidence supports it.",
    rows: [
      "Link each business obligation",
      "Inspect original chain evidence",
      "Match exact asset amounts",
    ],
  },
  {
    t: "Financial recovery",
    icon: LifeBuoy,
    d: "Preserve uncertain outcomes, investigate the original transaction, and coordinate safe recovery — without blind retries.",
    rows: [
      "Outcome unknown · RPC timeout",
      "Inspect the original transaction",
      "Reconcile without a new dispatch",
    ],
  },
  {
    t: "Programmable controls",
    icon: SlidersHorizontal,
    d: "Authorization policies, recipient restrictions, spending limits and approval workflows on every payout.",
    rows: [
      "Limits: configured by the backend",
      "Recipients: allowlist only",
      "Approvals: policy-defined",
    ],
  },
  {
    t: "Transparent costs",
    icon: Receipt,
    d: "Understand contracted platform charges, network expenses and supported provider costs — separately.",
    rows: [
      "Platform fee · contracted",
      "Network gas · pass-through",
      "Provider cost · itemized",
    ],
  },
];

export function Differentiators() {
  const [i, select] = useCycle(diffs.length, 4200);
  const d = diffs[i]!;
  return (
    <div className="grid gap-6 lg:grid-cols-[1fr_1.2fr]">
      <div className="grid gap-2" role="tablist">
        {diffs.map((x, k) => (
          <button
            key={x.t}
            role="tab"
            aria-selected={k === i}
            onClick={() => select(k)}
            className={`group relative overflow-hidden rounded-xl border px-4 py-3.5 text-left transition ${k === i ? "border-primary/60 bg-card" : "border-transparent hover:bg-card/60"}`}
          >
            <span className="flex items-center gap-3">
              <x.icon
                className={`h-5 w-5 ${k === i ? "text-primary" : "text-muted-foreground"}`}
              />
              <span className="font-semibold">{x.t}</span>
            </span>
            {k === i && (
              <span className="site-progress absolute bottom-0 left-0 h-0.5 bg-primary" />
            )}
          </button>
        ))}
      </div>
      <div key={i} className="site-swap site-glass rounded-3xl p-6 sm:p-8">
        <d.icon className="h-8 w-8 text-primary" />
        <h3 className="site-display mt-4 text-3xl">{d.t}</h3>
        <p className="mt-3 text-muted-foreground">{d.d}</p>
        <ul className="mt-6 space-y-2">
          {d.rows.map((r, k) => (
            <li
              key={r}
              className="site-row flex items-center gap-3 rounded-lg border border-border bg-background/70 px-4 py-2.5 text-sm"
              style={{ animationDelay: `${k * 140}ms` }}
            >
              <Wand2 className="h-3.5 w-3.5 shrink-0 text-primary" />
              {r}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}

export function NetworkCards() {
  const nets = [
    {
      n: "Solana",
      cls: "site-solana",
      assets: [
        ["USDC", "Devnet observation"],
        ["USDT", "Not connected"],
      ],
      caps: [
        "Customer-controlled wallet setup",
        "Collections and payouts: not connected",
        "Gas sponsorship: not connected",
      ],
    },
    {
      n: "Base",
      cls: "site-base",
      assets: [["USDC (native)", "Sepolia observation"]],
      caps: [
        "Customer-controlled wallet setup",
        "Collections and payouts: not connected",
        "USDT not supported",
      ],
    },
    {
      n: "Solana ⇄ Base",
      cls: "site-solana",
      assets: [["USDC via CCTP", "Development"]],
      caps: ["Native burn & mint", "Step evidence", "Subject to certification"],
    },
  ];
  return (
    <div className="grid gap-4 md:grid-cols-3">
      {nets.map((x) => (
        <div
          key={x.n}
          className="group rounded-2xl border border-border bg-card p-6 transition hover:-translate-y-1 hover:border-primary/50 hover:shadow-xl"
        >
          <span
            className={`rounded-full px-3 py-1 text-xs font-semibold ${x.cls}`}
          >
            {x.n}
          </span>
          <ul className="mt-5 space-y-2">
            {x.assets.map(([a, s]) => (
              <li
                key={a}
                className="flex items-center justify-between gap-2 rounded-lg bg-background/70 px-3 py-2 text-sm"
              >
                <span className="font-medium">{a}</span>
                <span className="text-xs text-muted-foreground">{s}</span>
              </li>
            ))}
          </ul>
          <ul className="mt-4 space-y-1.5 text-sm text-muted-foreground">
            {x.caps.map((c) => (
              <li key={c} className="flex gap-2">
                <Check className="mt-0.5 h-3.5 w-3.5 shrink-0 text-primary" />
                {c}
              </li>
            ))}
          </ul>
        </div>
      ))}
    </div>
  );
}
