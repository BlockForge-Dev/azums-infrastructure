// Presentation copied from azums-source.zip. Data is supplied by the Rust-backed screens.
import type { ReactNode } from "react";
import { ArrowUpRight, CircleDashed, Wallet as WalletIcon } from "lucide-react";
type Network = "Solana" | "Base";

export function PageHeader({
  eyebrow,
  title,
  description,
  actions,
}: {
  eyebrow: string;
  title: string;
  description: string;
  actions?: ReactNode;
}) {
  return (
    <div className="page-heading">
      <div>
        <div className="eyebrow">{eyebrow}</div>
        <h1>{title}</h1>
        <p>{description}</p>
      </div>
      <div className="page-actions">{actions}</div>
    </div>
  );
}

export function MetricCard({
  label,
  value = "\u2014",
  change,
  footnote = "Not connected",
  icon,
  className = "",
}: {
  label: string;
  value?: string;
  change?: string;
  footnote?: string;
  icon: ReactNode;
  className?: string;
}) {
  return (
    <article className={`metric-card ${className}`}>
      <div className="metric-label">
        {label}
        <span>{icon}</span>
      </div>
      <div className="metric-value">{value}</div>
      <div className="metric-bottom">
        {(change || value === "\u2014" || value === "?") && (
          <span
            className={
              change ? "metric-change" : "metric-change metric-unavailable"
            }
          >
            {change ? <ArrowUpRight size={12} /> : <CircleDashed size={12} />}
            {change ?? "Unavailable"}
          </span>
        )}
        <span>{footnote}</span>
      </div>
    </article>
  );
}

export function NetworkIcon({
  network,
  small = false,
}: {
  network: Network;
  small?: boolean;
}) {
  return (
    <span
      className={`network-icon ${network === "Base" ? "network-base" : "network-solana"} ${small ? "network-small" : ""}`}
      aria-label={network}
    >
      {network === "Base" ? (
        <span className="base-glyph" />
      ) : (
        <svg viewBox="0 0 22 22" aria-hidden="true">
          <path
            d="m5 5 13 0-2 3H3l2-3Zm-2 5h13l2 3H5l-2-3Zm2 5h13l-2 3H3l2-3Z"
            fill="currentColor"
          />
        </svg>
      )}
    </span>
  );
}

export function TokenIcon({ asset }: { asset: "USDC" | "USDT" }) {
  return (
    <span
      className={`token-icon ${asset === "USDT" ? "token-usdt" : "token-usdc"}`}
      aria-label={asset}
    >
      {asset === "USDT" ? "₮" : "$"}
    </span>
  );
}

export function EmptyState({
  children,
  title = "No wallets found",
}: {
  children: ReactNode;
  title?: string;
}) {
  return (
    <div className="empty-state">
      <WalletIcon size={28} />
      <h3>{title}</h3>
      <p>{children}</p>
    </div>
  );
}
