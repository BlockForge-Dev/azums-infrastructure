import type { ReactNode } from "react";
import { Wallet, CircleDashed, ArrowRight } from "lucide-react";
import { Button } from "@/components/ui/button";

// Pure presentation is shared with the original Lovable export; no preview client.
export { PageHeader, MetricCard, TokenIcon } from "../ui/azums-presentation";
import { NetworkIcon as OriginalNetworkIcon } from "../ui/azums-presentation";
export function NetworkIcon({
  network,
  small = false,
}: {
  network: "solana_devnet" | "base_sepolia";
  small?: boolean;
}) {
  return (
    <OriginalNetworkIcon
      network={network === "base_sepolia" ? "Base" : "Solana"}
      small={small}
    />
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
