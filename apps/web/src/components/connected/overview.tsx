import { useState } from "react";
import { Link, useNavigate } from "@tanstack/react-router";
import { useQuery } from "@tanstack/react-query";
import {
  Wallet,
  ArrowDownLeft,
  ArrowUpRight,
  ArrowRightLeft,
  Plus,
  Download,
  ShieldCheck,
  ArrowRight,
  CalendarDays,
  ChevronRight,
  ChartNoAxesCombined,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { nativeWalletApi, walletList } from "@/api/native-wallets";
import { formatUnits } from "@/api/amounts";
import { ErrorNotice, useSession } from "./session";
import { WorkspaceConnections } from "./connections";
import {
  PageHeader,
  MetricCard,
  PanelHeading,
  TokenIcon,
  NetworkIcon,
  EmptyState,
  EmptyTable,
} from "./design-primitives";

export function Overview() {
  const { session, org } = useSession();
  const navigate = useNavigate();
  const [period, setPeriod] = useState<"7D" | "30D" | "90D">("30D");
  const canReadWallets = org.permissions.includes("wallets:read");
  const wallets = useQuery({
    queryKey: [
      session.user.id,
      org.environment,
      org.id,
      "native-wallets",
      "wallets",
    ],
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        "wallets",
        walletList,
        undefined,
        undefined,
        signal,
      ),
    enabled: canReadWallets,
    retry: false,
  });
  const records = wallets.data?.wallets;
  const allObserved =
    !!records?.length &&
    records.length < (wallets.data?.limit ?? 0) &&
    records.every(
      (w) =>
        w.state === "connected" &&
        w.observation?.assets.some(
          (a) => a.symbol === "USDC" && a.decimals === 6,
        ),
    );
  const usdc = allObserved
    ? formatUnits(
        records!
          .reduce(
            (sum, w) =>
              sum +
              BigInt(
                w.observation!.assets.find((a) => a.symbol === "USDC")!.raw,
              ),
            0n,
          )
          .toString(),
        6,
      )
    : null;
  return (
    <>
      <PageHeader
        eyebrow="YOUR WORKSPACE AT A GLANCE"
        title="Overview"
        description="A clear picture of your stablecoin operations."
        actions={
          <>
            <Button
              variant="outline"
              disabled
              title="Activity export becomes available with a connected financial activity feed"
            >
              <Download />
              Export
            </Button>
            <Button
              onClick={() =>
                void navigate({
                  to: "/app/$module",
                  params: { module: "wallets" },
                })
              }
            >
              <Plus />
              Create wallet
            </Button>
          </>
        }
      />
      <div className="mock-notice workspace-notice">
        <ShieldCheck size={14} />
        <div>
          <span>
            {org.environment === "staging"
              ? "Staging workspace"
              : "Your workspace"}
          </span>
          <span className="notice-separator">·</span>Customer-controlled
          wallets. Only verified records appear in your workspace.
        </div>
      </div>
      <div className="metrics-grid">
        <MetricCard
          label="Total wallet balance"
          icon={<Wallet />}
          footnote="USD valuation not connected"
        />
        <MetricCard
          label="Collections this month"
          icon={<ArrowDownLeft />}
          footnote="Collections activity not connected"
        />
        <MetricCard
          label="Payouts this month"
          icon={<ArrowUpRight />}
          footnote="Payout activity not connected"
        />
        <MetricCard
          label="Total transactions"
          icon={<ArrowRightLeft />}
          footnote="Transaction history not connected"
        />
      </div>
      <div className="analytics-grid">
        <section className="panel volume-panel">
          <PanelHeading
            title="Transaction volume"
            description="Total stablecoin volume · USD equivalent"
            action={
              <div className="period-tabs" aria-label="Chart period">
                {(["7D", "30D", "90D"] as const).map((p) => (
                  <Button
                    variant="ghost"
                    className={period === p ? "selected" : ""}
                    aria-pressed={period === p}
                    key={p}
                    onClick={() => setPeriod(p)}
                  >
                    {p}
                  </Button>
                ))}
              </div>
            }
          />
          <div className="chart-amount">
            <strong>—</strong>
            <small>
              {period === "7D"
                ? "Last 7 days"
                : period === "30D"
                  ? "Last 30 days"
                  : "Last 90 days"}
            </small>
          </div>
          <div
            className="volume-chart chart-awaiting"
            role="img"
            aria-label="Transaction volume unavailable until verified activity is connected"
          >
            <div className="chart-empty-grid" aria-hidden="true">
              {[1, 2, 3, 4].map((i) => (
                <span key={i} />
              ))}
            </div>
            <div className="chart-empty-label">
              <ChartNoAxesCombined size={25} />
              <strong>Your activity, in focus</strong>
              <span>Verified transaction volume will appear here.</span>
            </div>
          </div>
          <div className="chart-legend">
            <span>
              <i className="legend-dot" />
              Current period
            </span>
            <span>
              <i className="legend-dot muted" />
              Previous period
            </span>
          </div>
        </section>
        <section className="panel asset-panel">
          <PanelHeading
            title="Asset breakdown"
            description="Across your connected wallets"
            action={
              <Button
                variant="ghost"
                size="icon"
                asChild
                aria-label="View asset wallet balances"
              >
                <Link to="/app/$module" params={{ module: "wallets" }}>
                  <ArrowRight size={16} />
                </Link>
              </Button>
            }
          />
          <div className="asset-row">
            <TokenIcon asset="USDC" />
            <div className="asset-name">
              <strong>USDC</strong>
              <small>USD Coin</small>
            </div>
            <div className="asset-amount">
              {usdc ? `${usdc} USDC` : "—"}
              <small>Solana · Base</small>
            </div>
          </div>
          <div className="asset-row">
            <TokenIcon asset="USDT" />
            <div className="asset-name">
              <strong>USDT</strong>
              <small>Tether</small>
            </div>
            <div className="asset-amount">
              —<small>Connection pending</small>
            </div>
          </div>
          <div
            className="allocation-bar allocation-unavailable"
            aria-hidden="true"
          />
          <div className="allocation-caption">
            <span>Allocation awaits verified balances</span>
          </div>
          <div className="asset-footer">
            <ShieldCheck size={12} />
            Your keys. Your control.
          </div>
        </section>
      </div>
      <section>
        <div className="section-heading">
          <div>
            <h2>Recent activity</h2>
          </div>
          <Button
            variant="outline"
            disabled
            title="Date filtering becomes available with connected activity"
          >
            <CalendarDays size={12} />
            Last 7 days
          </Button>
        </div>
        <div className="panel">
          <EmptyTable
            columns={["Transaction", "Amount", "Network", "Status", "Time", ""]}
            title="Your activity starts here"
            description="Collections, payouts and transfers will appear once their verified activity is connected."
          />
          <div className="table-footer">
            <span>Financial activity is not connected yet</span>
            <Button variant="ghost" disabled>
              Export activity
              <ArrowRight size={12} />
            </Button>
          </div>
        </div>
      </section>
      <section className="wallets-section">
        <div className="section-heading">
          <div>
            <h2>Your wallets</h2>
            {records && <span className="section-count">{records.length}</span>}
          </div>
          <Button variant="link" asChild>
            <Link to="/app/$module" params={{ module: "wallets" }}>
              View all wallets
              <ArrowRight size={12} />
            </Link>
          </Button>
        </div>
        <ErrorNotice error={wallets.error} />
        {!canReadWallets ? (
          <div className="panel">
            <EmptyState
              title="Wallet access restricted"
              description="Your current role cannot view wallet records."
            />
          </div>
        ) : wallets.isPending ? (
          <div className="panel">
            <EmptyState
              title="Loading your wallets"
              description="Retrieving your organization's wallet records."
            />
          </div>
        ) : records?.length ? (
          <div className="wallet-shortcuts">
            {records.slice(0, 3).map((w) => (
              <Button
                variant="ghost"
                asChild
                className="wallet-shortcut"
                key={w.id}
              >
                <Link to="/app/$module" params={{ module: "wallets" }}>
                  <NetworkIcon network={w.network} />
                  <div>
                    <strong>{w.customer_reference}</strong>
                    <small>
                      {w.network === "base_sepolia"
                        ? "Base Sepolia"
                        : "Solana Devnet"}{" "}
                      · USDC
                    </small>
                  </div>
                  <span className="shortcut-balance">
                    {w.observation?.assets.find((a) => a.symbol === "USDC")
                      ?.decimal ?? "Not observed"}
                  </span>
                  <ChevronRight size={12} />
                </Link>
              </Button>
            ))}
          </div>
        ) : (
          records && (
            <div className="wallet-shortcuts">
              <Button variant="ghost" asChild className="wallet-shortcut">
                <Link to="/app/$module" params={{ module: "wallets" }}>
                  <Plus size={18} />
                  <div>
                    <strong>Create your first wallet</strong>
                    <small>Connect a customer-owned wallet</small>
                  </div>
                  <ChevronRight size={12} />
                </Link>
              </Button>
            </div>
          )
        )}
      </section>
      <WorkspaceConnections />
    </>
  );
}
