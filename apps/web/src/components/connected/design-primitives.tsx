import type { ReactNode } from "react";
import { Wallet, CircleDashed, ArrowRight } from "lucide-react";
import { Button } from "@/components/ui/button";

// Lovable's original presentation classes, independent of its preview provider.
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
  value = "—",
  footnote = "Awaiting connected activity",
  icon,
}: {
  label: string;
  value?: string;
  footnote?: string;
  icon: ReactNode;
}) {
  return (
    <article className="metric-card">
      <div className="metric-label">
        {label}
        <span>{icon}</span>
      </div>
      <div className="metric-value">{value}</div>
      <div className="metric-bottom">
        <span>{footnote}</span>
      </div>
    </article>
  );
}
export function NetworkIcon({
  network,
  small = false,
}: {
  network: "solana_devnet" | "base_sepolia";
  small?: boolean;
}) {
  return (
    <span
      className={`network-icon ${network === "base_sepolia" ? "network-base" : "network-solana"} ${small ? "network-small" : ""}`}
      aria-label={network === "base_sepolia" ? "Base Sepolia" : "Solana Devnet"}
    >
      {network === "base_sepolia" ? (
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
  title,
  description,
  icon = <Wallet size={26} />,
  action,
}: {
  title: string;
  description: string;
  icon?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="empty-state design-empty">
      <span className="design-empty-icon">{icon}</span>
      <h3>{title}</h3>
      <p>{description}</p>
      {action}
    </div>
  );
}
export function EmptyTable({
  columns,
  title,
  description,
}: {
  columns: string[];
  title: string;
  description: string;
}) {
  return (
    <div className="table-scroll">
      <table className="data-table">
        <thead>
          <tr>
            {columns.map((c) => (
              <th key={c}>{c}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          <tr>
            <td colSpan={columns.length}>
              <EmptyState
                title={title}
                description={description}
                icon={<CircleDashed size={26} />}
              />
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  );
}
export function PanelHeading({
  title,
  description,
  action,
}: {
  title: string;
  description?: string;
  action?: ReactNode;
}) {
  return (
    <div className="panel-heading">
      <div>
        <h2>{title}</h2>
        {description && <p>{description}</p>}
      </div>
      {action}
    </div>
  );
}
export function UnavailableAction({
  children,
  reason,
}: {
  children: ReactNode;
  reason: string;
}) {
  return (
    <Button disabled title={reason}>
      {children}
      <ArrowRight size={14} />
    </Button>
  );
}
