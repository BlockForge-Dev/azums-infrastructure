import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useSession, ErrorNotice } from "./session";
import { customerIntegrations } from "@/api/integrations";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import {
  ArrowUpRight,
  ArrowDownLeft,
  ArrowRightLeft,
  Plus,
  ShieldCheck,
  Wallet,
  Fuel,
  CircleDashed,
  Link2,
  LockKeyhole,
  FileCheck2,
  Layers3,
  Clock3,
  Search,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import type { ModuleName } from "./modules";
import {
  PageHeader,
  MetricCard,
  PanelHeading,
  EmptyState,
  EmptyTable,
  NetworkIcon,
} from "./design-primitives";

type Product = Exclude<
  ModuleName,
  "overview" | "wallets" | "billing" | "developers" | "team" | "support"
>;
const designs: Record<
  Product,
  {
    eyebrow: string;
    title: string;
    description: string;
    metrics: string[];
    action: string;
    section: string;
    columns: string[];
    empty: string;
    detail: string;
  }
> = {
  collections: {
    eyebrow: "INCOMING PAYMENTS",
    title: "Collections",
    description: "Invoices, what has arrived, and what still needs attention.",
    metrics: ["Collected", "Outstanding", "Past due", "Collection rate"],
    action: "Create invoice",
    section: "All invoices",
    columns: ["Invoice", "Amount", "Network", "Status", "Due"],
    empty: "Your collections, all in one place",
    detail:
      "Your verified invoices and incoming payments will appear here when collections is connected.",
  },
  checkout: {
    eyebrow: "MERCHANT CHECKOUT",
    title: "Checkout",
    description: "Payment links and the checkout sessions they generated.",
    metrics: [
      "Received via checkout",
      "Awaiting payment",
      "Expired value",
      "Conversion rate",
    ],
    action: "Create payment link",
    section: "Checkout sessions",
    columns: ["Session", "Amount", "Network", "Status", "Expires"],
    empty: "Every checkout, clearly tracked",
    detail:
      "Verified checkout sessions will appear here once merchant checkout is connected.",
  },
  payouts: {
    eyebrow: "OUTBOUND PAYMENTS",
    title: "Payouts",
    description:
      "Request, approve and track stablecoin payouts to vendors, contractors and partners.",
    metrics: [
      "Settled payouts",
      "Awaiting approval",
      "In flight",
      "Success rate",
    ],
    action: "New payout",
    section: "All payouts",
    columns: ["Recipient", "Amount", "From", "Status", "Requested"],
    empty: "Your outgoing payments, organized",
    detail:
      "Verified payout records will appear here when the payout service is connected.",
  },
  treasury: {
    eyebrow: "BALANCES AND ALLOCATIONS",
    title: "Treasury",
    description:
      "Where your stablecoins sit, and how they move between wallets.",
    metrics: [
      "Treasury balance",
      "Funded wallets",
      "Rails in use",
      "Open movements",
    ],
    action: "Move funds",
    section: "Treasury movements",
    columns: ["Movement", "Amount", "From", "To", "Status"],
    empty: "A clear view of every movement",
    detail:
      "Treasury account bindings and verified movements are not connected yet.",
  },
  "cross-chain": {
    eyebrow: "CCTP · NATIVE USDC",
    title: "Cross-chain",
    description:
      "Move USDC between Solana and Base and follow each transfer from burn to mint.",
    metrics: ["Bridged volume", "In transit", "Average time", "Needs review"],
    action: "Transfer USDC",
    section: "Transfers",
    columns: ["Transfer", "Amount", "Route", "Status", "Started"],
    empty: "From one network to the next",
    detail:
      "CCTP transfers will appear here once the cross-chain service is connected.",
  },
  gas: {
    eyebrow: "CONTROLS",
    title: "Gas sponsorship",
    description:
      "Pay network fees for your users so they can move stablecoins without holding SOL or ETH.",
    metrics: [
      "Sponsored this month",
      "Budget remaining",
      "Sponsored transactions",
      "Declined",
    ],
    action: "Edit budget",
    section: "Recent sponsored activity",
    columns: ["Activity", "Fee", "Network", "Status", "Time"],
    empty: "A smoother experience for your users",
    detail:
      "Verified sponsored transactions will appear here when sponsorship is connected.",
  },
  compliance: {
    eyebrow: "CONTROLS",
    title: "Compliance",
    description:
      "Screening alerts, travel rule checks and the controls that protect every transfer.",
    metrics: [
      "Open alerts",
      "High risk unresolved",
      "Value under review",
      "Addresses screened",
    ],
    action: "Screen address",
    section: "Alerts",
    columns: ["Alert", "Amount", "Risk", "Status", "Raised"],
    empty: "A focused view of risk",
    detail:
      "Screening alerts are unavailable until a compliance provider is connected.",
  },
  outcomes: {
    eyebrow: "CONTROLS",
    title: "Verified outcomes",
    description:
      "A status is only trusted when on-chain, provider and ledger evidence agree.",
    metrics: [
      "Verified",
      "Partial evidence",
      "Needs attention",
      "Verification rate",
    ],
    action: "Verify operation",
    section: "Operations",
    columns: ["Operation", "Amount", "Claimed", "Evidence", "Verification"],
    empty: "Evidence behind every outcome",
    detail:
      "Financial outcome verification is not connected yet. No successful outcomes are asserted.",
  },
  recovery: {
    eyebrow: "CONTROLS",
    title: "Recovery",
    description:
      "Resolve operations whose outcome is unknown, and keep wallet recovery ready before you need it.",
    metrics: [
      "Needs reconciliation",
      "Manual review",
      "Value affected",
      "Recovery guardians",
    ],
    action: "Recovery settings",
    section: "Recovery cases",
    columns: ["Case", "Amount", "Cause", "Status", "Opened"],
    empty: "Keep every unresolved outcome in sight",
    detail:
      "Financial recovery cases are not connected yet. Wallet enrollment recovery remains available in Wallets.",
  },
};
export function ProductScreen({ name }: { name: Product }) {
  const d = designs[name];
  const { org, session } = useSession();
  const [setup, setSetup] = useState(false);
  const connections = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "integrations"],
    queryFn: ({ signal }) => customerIntegrations(org.id, signal),
    retry: false,
  });
  const moduleId =
    name === "checkout"
      ? "collections"
      : ["treasury", "gas"].includes(name)
        ? "payouts"
        : ["outcomes", "recovery"].includes(name)
          ? "compliance"
          : name;
  const connection = connections.data?.modules.find(
    (module) => module.id === moduleId,
  );
  const Icon =
    name === "collections"
      ? ArrowDownLeft
      : name === "payouts"
        ? ArrowUpRight
        : name === "gas"
          ? Fuel
          : name === "compliance"
            ? ShieldCheck
            : ArrowRightLeft;
  return (
    <>
      <Dialog open={setup} onOpenChange={setSetup}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{d.title} setup</DialogTitle>
            <DialogDescription>
              {connection?.detail ??
                "Checking this workspace's current connection status."}
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={connections.error} />
          <p className="text-sm text-muted-foreground">
            This workflow's payment execution is still being integrated. You can
            set up customer-controlled wallets, API credentials and your test
            billing plan now.
          </p>
          <div className="grid gap-3">
            <Button asChild>
              <a href="/app/wallets">Open wallet setup</a>
            </Button>
            <Button variant="outline" asChild>
              <a href="/app/developers">Manage API credentials</a>
            </Button>
            <Button variant="outline" asChild>
              <a href="/app/billing">Review test billing</a>
            </Button>
          </div>
        </DialogContent>
      </Dialog>
      <PageHeader
        eyebrow={d.eyebrow}
        title={d.title}
        description={d.description}
        actions={
          <>
            <Button variant="outline" asChild>
              <a href="/app/wallets">
                <Wallet />
                Set up wallets
              </a>
            </Button>
            <Button onClick={() => setSetup(true)}>
              <Plus />
              View setup
            </Button>
          </>
        }
      />
      <div className="metrics-grid">
        {d.metrics.map((label, i) => (
          <MetricCard
            label={label}
            key={label}
            icon={
              i === 0 ? (
                <Icon />
              ) : i === 1 ? (
                <Clock3 />
              ) : i === 2 ? (
                <Wallet />
              ) : (
                <Layers3 />
              )
            }
            footnote="Not connected yet"
          />
        ))}
      </div>
      {name === "payouts" && (
        <section className="panel product-secondary">
          <PanelHeading
            title="Approval queue"
            description="Review requests before customer authorization"
          />
          <EmptyState
            icon={<ShieldCheck size={24} />}
            title="Approvals will appear here"
            description="Payout approval requests are unavailable until payouts is connected."
          />
        </section>
      )}
      {name === "checkout" && (
        <section className="panel product-secondary">
          <PanelHeading
            title="Payment links"
            description="Give every payment a destination and a clear status"
          />
          <EmptyState
            icon={<Link2 size={24} />}
            title="Your first payment link starts here"
            description="Payment links require a backend-issued destination and verified checkout status. Merchant checkout is not connected yet."
          />
        </section>
      )}
      {name === "treasury" && (
        <div className="analytics-grid product-secondary">
          <section className="panel">
            <PanelHeading
              title="Allocation by rail"
              description="A network-level view of your treasury"
            />
            {(["solana_devnet", "base_sepolia"] as const).map((network) => (
              <div className="asset-row" key={network}>
                <NetworkIcon network={network} />
                <div className="asset-name">
                  <strong>
                    {network === "solana_devnet" ? "Solana" : "Base"}
                  </strong>
                  <small>USDC</small>
                </div>
                <div className="asset-amount">
                  —<small>Not connected</small>
                </div>
              </div>
            ))}
          </section>
          <section className="panel">
            <PanelHeading
              title="Largest balances"
              description="Your treasury wallets at a glance"
            />
            <EmptyState
              title="Treasury balances are unavailable"
              description="Connect treasury account bindings to view verified balances."
            />
          </section>
        </div>
      )}
      {name === "cross-chain" && (
        <section className="panel product-secondary">
          <PanelHeading
            title="Routes"
            description="Native USDC across your supported networks"
          />
          <div className="design-route">
            <NetworkIcon network="solana_devnet" />
            <strong>Solana</strong>
            <ArrowRightLeft size={18} />
            <NetworkIcon network="base_sepolia" />
            <strong>Base</strong>
            <span className="design-muted-tag">Connection pending</span>
          </div>
        </section>
      )}
      {name === "gas" && (
        <section className="panel product-secondary">
          <PanelHeading
            title="Sponsorship policies"
            description="Customer-approved limits for network fees"
          />
          <div className="design-control-list">
            {["Solana · SOL fees", "Base · ETH fees"].map((label) => (
              <div key={label}>
                <span className="design-control-icon">
                  <Fuel size={19} />
                </span>
                <div>
                  <strong>{label}</strong>
                  <p>Budget and sponsorship policy not connected</p>
                </div>
                <span className="design-muted-tag">Not configured</span>
              </div>
            ))}
          </div>
        </section>
      )}
      {name === "compliance" && (
        <section className="panel product-secondary">
          <PanelHeading
            title="Controls"
            description="Visibility into your compliance connections"
          />
          <div className="design-control-list">
            {["Address screening", "Travel rule checks"].map((label) => (
              <div key={label}>
                <span className="design-control-icon">
                  <ShieldCheck size={19} />
                </span>
                <div>
                  <strong>{label}</strong>
                  <p>Provider integration required</p>
                </div>
                <span className="design-muted-tag">Not connected</span>
              </div>
            ))}
          </div>
        </section>
      )}
      {name === "outcomes" && (
        <div className="design-evidence product-secondary">
          {["On-chain evidence", "Provider evidence", "Ledger evidence"].map(
            (label) => (
              <section className="panel" key={label}>
                <FileCheck2 size={21} />
                <h3>{label}</h3>
                <p>Awaiting verified financial records</p>
              </section>
            ),
          )}
        </div>
      )}
      <section>
        <div className="section-heading">
          <div>
            <h2>{d.section}</h2>
          </div>
          <div className="search-field">
            <Search size={14} />
            <input
              aria-label={`Search ${d.section.toLowerCase()}`}
              disabled
              placeholder={`Search ${d.section.toLowerCase()}…`}
              title="Search is available when records are connected"
            />
          </div>
        </div>
        <div className="panel">
          <div className="filter-bar design-filter">
            <Button variant="ghost" aria-pressed className="selected">
              All{" "}
              {name === "collections"
                ? "invoices"
                : name === "payouts"
                  ? "payouts"
                  : name === "outcomes"
                    ? "operations"
                    : "activity"}
            </Button>
            <span>
              <CircleDashed size={12} />
              Awaiting connection
            </span>
          </div>
          <EmptyTable
            columns={d.columns}
            title={d.empty}
            description={d.detail}
          />
        </div>
      </section>
      {name === "collections" && (
        <div className="analytics-grid product-secondary">
          <section className="panel">
            <PanelHeading
              title="Age of unpaid invoices"
              description="Spot overdue invoices at a glance"
            />
            <div className="design-aging">
              {["Not yet due", "1–30 days", "31–60 days", "Over 60 days"].map(
                (label) => (
                  <div key={label}>
                    <span>{label}</span>
                    <i />
                    <strong>—</strong>
                  </div>
                ),
              )}
            </div>
          </section>
          <section className="panel">
            <PanelHeading
              title="Top payers"
              description="Your most active customers"
            />
            <EmptyState
              title="Payer activity is unavailable"
              description="Verified payer records will appear after collections is connected."
            />
          </section>
        </div>
      )}
      {name === "recovery" && (
        <section className="panel product-secondary">
          <PanelHeading
            title="Wallet recovery guardians"
            description="Customer control, preserved through recovery"
          />
          <EmptyState
            icon={<LockKeyhole size={25} />}
            title="Recovery governance is not connected"
            description="No guardian quorum or recovery authority is configured by this screen."
          />
        </section>
      )}
    </>
  );
}
