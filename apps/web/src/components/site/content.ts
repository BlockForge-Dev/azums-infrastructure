import {
  Wallet,
  Inbox,
  ShoppingBag,
  Send,
  Fuel,
  Landmark,
  ArrowRightLeft,
  ShieldCheck,
  BadgeCheck,
  LifeBuoy,
  Code2,
  Building2,
  Globe2,
  Store,
  Briefcase,
  Blocks,
  type LucideIcon,
} from "lucide-react";

export type Product = {
  slug: string;
  name: string;
  icon: LucideIcon;
  tagline: string;
  problem: string;
  solution: string;
  points: string[];
  useCase: string;
  code: string;
  status: "Development" | "Sandbox";
};

export const products: Product[] = [
  {
    slug: "wallets",
    name: "Azums Wallets",
    icon: Wallet,
    tagline: "Programmable wallets your customers control.",
    problem:
      "Building wallet provisioning, key management integrations and address monitoring takes months — and handing keys to a custodian changes your risk model.",
    solution:
      "Provision Solana and Base wallets through supported signing providers, or connect existing customer-controlled wallets. Azums coordinates, never custodies.",
    points: [
      "Provider-agnostic signing integrations",
      "Per-customer wallet identity",
      "Address and balance observation",
    ],
    useCase:
      "A neobank gives every customer a USDC wallet at sign-up without running its own key infrastructure.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "collections",
    name: "Azums Collections",
    icon: Inbox,
    tagline: "Dedicated deposit destinations, attributed automatically.",
    problem:
      "Shared deposit addresses make it hard to know which customer paid, how much, and whether the right asset arrived.",
    solution:
      "Issue dedicated destinations per customer or invoice. Deposits are matched to the expected asset, network and amount.",
    points: [
      "Per-payer deposit destinations",
      "Exact-amount matching",
      "Under/over-payment flags",
    ],
    useCase:
      "A B2B platform issues invoices payable in USDC and sees each one reconcile without spreadsheet work.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "checkout",
    name: "Azums Checkout",
    icon: ShoppingBag,
    tagline: "Merchant-branded checkout and payment links.",
    problem:
      "Payers need a simple page; merchants need expiry, exact amounts and a status they can trust.",
    solution:
      "Create payment orders and shareable links with a hosted, merchant-branded checkout that keeps asset identity and expiry explicit.",
    points: [
      "Hosted checkout pages",
      "Payment links with expiry",
      "Order status webhooks",
    ],
    useCase:
      "An online store adds a 'Pay with USDC' option that redirects to a branded checkout.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "payouts",
    name: "Azums Payouts",
    icon: Send,
    tagline: "Authorized single and batch stablecoin payments.",
    problem:
      "Payouts fail quietly, retries double-send, and one person can often move all the money.",
    solution:
      "Every payout passes balance checks, policy limits and explicit approval before the customer's signer authorizes it.",
    points: ["Two-person approval", "Batch payouts", "Idempotent requests"],
    useCase:
      "A marketplace pays 400 sellers weekly with a single approved batch.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "gas",
    name: "Azums Gas",
    icon: Fuel,
    tagline: "Network fees, abstracted and budgeted.",
    problem:
      "End users get stuck when they hold stablecoins but no native token to pay fees.",
    solution:
      "Sponsor network fees under monthly budgets and per-transaction caps you configure.",
    points: [
      "Sponsorship policies",
      "Per-transaction caps",
      "Spend visibility",
    ],
    useCase: "A consumer wallet lets users send USDC without ever buying SOL.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "treasury",
    name: "Azums Treasury",
    icon: Landmark,
    tagline: "Customer-controlled treasury operations.",
    problem:
      "Funds scatter across hundreds of deposit wallets with no clear operating picture.",
    solution:
      "Connect treasury wallets you control, define sweeping rules, and see allocation by network and asset.",
    points: [
      "Automated sweeping rules",
      "Allocation by network",
      "Approved movements only",
    ],
    useCase:
      "A payments company sweeps daily collections into one operating wallet per network.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "cross-chain",
    name: "Azums Cross-Chain",
    icon: ArrowRightLeft,
    tagline: "Native USDC between Solana and Base.",
    problem:
      "Bridges add wrapped-token risk and leave transfers in unclear intermediate states.",
    solution:
      "Orchestrate native USDC transfers via Circle's CCTP, tracking each burn and mint step with evidence. Subject to certification.",
    points: [
      "Native USDC, no wrapped tokens",
      "Step-by-step tracking",
      "Evidence for each leg",
    ],
    useCase:
      "A cross-border business rebalances liquidity from Solana to Base before a payout run.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "risk",
    name: "Azums Risk",
    icon: ShieldCheck,
    tagline: "Screening integrations and financial authorization.",
    problem:
      "Compliance checks live in a separate tool, disconnected from the moment money moves.",
    solution:
      "Run supported screening integrations, velocity and geographic rules inline with authorization, with a reviewed alert queue.",
    points: [
      "Screening provider integrations",
      "Velocity and limit rules",
      "Reviewed alert queue",
    ],
    useCase:
      "A fintech holds any payout to a newly flagged address for analyst review.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "verified-outcomes",
    name: "Azums Verified Outcomes",
    icon: BadgeCheck,
    tagline: "Know what a transaction was meant to do — and prove it.",
    problem:
      "'Transaction succeeded' doesn't tell finance which obligation was fulfilled, or whether the evidence agrees.",
    solution:
      "Link each operation to its business obligation and the on-chain evidence. Mismatches go to human review.",
    points: [
      "Obligation-linked status",
      "Evidence checklist",
      "Mismatch review",
    ],
    useCase:
      "Finance closes the month knowing every invoice payment has supporting evidence.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "recovery",
    name: "Azums Recovery",
    icon: LifeBuoy,
    tagline: "Safe handling of uncertain outcomes.",
    problem:
      "When a result is unknown, the instinct to retry is exactly what causes double payments.",
    solution:
      "Preserve uncertain outcomes, investigate the original transaction, and reconcile from evidence — never by re-dispatching.",
    points: [
      "Unknown-outcome cases",
      "Evidence reconciliation",
      "No blind retries",
    ],
    useCase:
      "An RPC timeout during a payout becomes a tracked case, resolved from chain evidence.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
  {
    slug: "developer-platform",
    name: "Azums Developer Platform",
    icon: Code2,
    tagline: "One API, SDKs, webhooks and controlled beta access.",
    problem:
      "Stitching five vendors means five auth models, five webhook formats and five bills.",
    solution:
      "One authenticated API with idempotent requests, typed SDKs, signed webhooks and transparent usage billing.",
    points: [
      "REST API + TypeScript SDK",
      "Signed webhooks",
      "Private beta access",
    ],
    useCase:
      "An engineering team ships wallets, checkout and payouts from one integration.",
    status: "Development",
    code: `GET /openapi.json

// Consult the actual Rust OpenAPI contract for this product.
// Native execution availability is separate from API documentation.`,
  },
];

export type Solution = {
  slug: string;
  name: string;
  icon: LucideIcon;
  headline: string;
  body: string;
  flow: string[];
  products: string[];
};
export const solutions: Solution[] = [
  {
    slug: "fintech",
    name: "Fintech Platforms",
    icon: Building2,
    headline: "Stablecoin accounts inside your app.",
    body: "Build customer wallets, accept stablecoin deposits, create checkout experiences, and provide payouts — under your brand.",
    flow: [
      "Customer signs up",
      "Wallet provisioned",
      "USDC deposit verified",
      "Payout approved",
    ],
    products: ["wallets", "collections", "checkout", "payouts"],
  },
  {
    slug: "cross-border",
    name: "Cross-Border Payments",
    icon: Globe2,
    headline: "Move value across borders on stablecoin rails.",
    body: "Use supported stablecoin infrastructure for payments, treasury coordination, settlement tracking and approved cross-chain workflows.",
    flow: [
      "Sender funds in USDC",
      "Policy & screening",
      "Cross-chain to Base",
      "Outcome verified",
    ],
    products: ["payouts", "treasury", "cross-chain", "verified-outcomes"],
  },
  {
    slug: "marketplaces",
    name: "Marketplaces",
    icon: Store,
    headline: "Collect from buyers. Pay sellers. Prove it.",
    body: "Collect payments, attribute customer transactions, coordinate supported merchant payouts, and verify outcomes.",
    flow: [
      "Buyer checks out",
      "Payment attributed",
      "Seller batch approved",
      "Outcomes reconciled",
    ],
    products: ["checkout", "collections", "payouts", "verified-outcomes"],
  },
  {
    slug: "treasury",
    name: "Enterprise Treasury",
    icon: Briefcase,
    headline: "Treasury operations you stay in control of.",
    body: "Connect customer-controlled wallets, coordinate approved treasury movements, and monitor financial operations.",
    flow: [
      "Wallets connected",
      "Sweep rule runs",
      "Movement approved",
      "Allocation updated",
    ],
    products: ["treasury", "wallets", "risk", "recovery"],
  },
  {
    slug: "developers",
    name: "Platforms & Developers",
    icon: Blocks,
    headline: "Financial primitives through one API.",
    body: "Integrate wallets, payments and payouts without rebuilding the underlying blockchain infrastructure.",
    flow: [
      "API key issued",
      "Beta requests",
      "Webhooks received",
      "Go-live review",
    ],
    products: ["developer-platform", "wallets", "checkout", "gas"],
  },
];

export const faqGroups: { name: string; items: [string, string][] }[] = [
  {
    name: "General",
    items: [
      [
        "What is Azums?",
        "Azums is a B2B non-custodial stablecoin infrastructure platform. It gives fintechs, payment businesses, marketplaces and enterprises one integration for wallets, collections, checkout, payouts, treasury and financial operations.",
      ],
      [
        "Who is Azums built for?",
        "Fintech platforms, cross-border payment businesses, marketplaces, enterprise treasury teams and developers building financial products.",
      ],
      [
        "What financial infrastructure does Azums provide?",
        "Wallets, Collections, Checkout, Payouts, Gas, Treasury, Cross-Chain, Risk, Verified Outcomes, Recovery and a Developer Platform — eleven products behind one API.",
      ],
      [
        "How is Azums different from a cryptocurrency exchange?",
        "Azums does not trade assets, hold customer funds or operate an order book. It is infrastructure your business integrates to run its own stablecoin workflows.",
      ],
    ],
  },
  {
    name: "Wallets and Payments",
    items: [
      [
        "Is Azums custodial?",
        "No. Azums is designed to be non-custodial: signing authority stays with your business, your customers or a supported non-custodial signing provider. Azums does not collect private keys.",
      ],
      [
        "Can businesses create wallets using Azums?",
        "Customer-controlled testnet setup is available when the required provider permission is connected. Production provisioning is not enabled.",
      ],
      [
        "Can customers connect existing wallets?",
        "Azums preserves customer signing authority. Supported enrollment and connection capabilities are reported by the backend; other signer integrations remain under development.",
      ],
      [
        "How do stablecoin collections work?",
        "You issue a dedicated deposit destination per payer or invoice. Incoming deposits are matched against the expected asset, network and exact amount.",
      ],
      [
        "How do payment links and checkout work?",
        "You create a payment order with an amount, asset, network and expiry. Payers open a hosted, merchant-branded page; you receive status updates by webhook.",
      ],
      [
        "Which assets and networks are supported?",
        "Current observations cover USDC on Solana Devnet and native USDC on Base Sepolia. Solana USDT is not connected. CCTP workflows and production transfers remain under development.",
      ],
      [
        "Does Azums support gas sponsorship?",
        "Gas sponsorship is in development, with budget and per-transaction cap controls.",
      ],
      [
        "Can businesses manage treasury wallets?",
        "Treasury is under development. Its design preserves customer-controlled signing and requires approved movements; native treasury execution is not connected.",
      ],
      [
        "How do cross-chain transfers work?",
        "Native USDC moves between Solana and Base using Circle's CCTP. Each step is tracked with evidence. This route is subject to certification.",
      ],
    ],
  },
  {
    name: "Financial Controls",
    items: [
      [
        "What are Verified Outcomes?",
        "A status that links each operation to the business obligation it was meant to fulfil and the evidence available for it. Operations are marked complete only when evidence supports it.",
      ],
      [
        "How does Azums handle failed transactions?",
        "Known failures are reported clearly. Unknown outcomes become recovery cases that are reconciled from evidence — never blindly retried — to avoid double payments.",
      ],
      [
        "Can businesses configure approval policies?",
        "Yes: two-person approval, role permissions, recipient restrictions and spending limits are part of the authorization model.",
      ],
      [
        "How does Azums approach compliance?",
        "Screening and compliance workflows are under development. No KYT provider is currently connected. Your business remains responsible for its own regulatory obligations.",
      ],
    ],
  },
  {
    name: "Developers",
    items: [
      [
        "How do I integrate the Azums API?",
        "Authenticate with an API key, call REST endpoints with idempotency keys, and subscribe to signed webhooks. See the developer docs.",
      ],
      [
        "Is there an SDK?",
        "The existing TypeScript SDK can be downloaded from the API documentation. Use the actual Rust contracts to determine current endpoint support.",
      ],
      [
        "How do I request beta access?",
        "Use the Request beta access form to tell us about your business and workflow. We review requests and follow up by email. Access is not automatic.",
      ],
      [
        "Can I access webhooks?",
        "Production webhook delivery is not connected. Inspect the actual API documentation and current environment capabilities before relying on webhook delivery.",
      ],
      [
        "When can my business go live?",
        "Production access follows a go-live review. Private beta is targeted for May 2027.",
      ],
    ],
  },
  {
    name: "Pricing",
    items: [
      [
        "How does billing work?",
        "Plans combine a subscription with included usage. Final pricing will be published from the approved pricing catalog before private beta.",
      ],
      [
        "Are there transaction fees?",
        "The proposed pricing page reads included allowances and exact overage rates from the Rust catalog. Proposed prices still require cost validation and founder approval.",
      ],
      [
        "Who pays network gas?",
        "By default the sending party pays network fees. With Azums Gas, your business can sponsor fees within budgets you set.",
      ],
      [
        "How are subscriptions renewed?",
        "The proposed policy allows automatic fixed-fee renewals only after explicit customer authorization and where supported. Variable usage requires separate collection authorization. Production purchases remain closed.",
      ],
      [
        "What is included in Enterprise?",
        "Custom volumes, contract terms and dedicated support. Contact us to discuss requirements.",
      ],
    ],
  },
];
