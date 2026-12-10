import { useState, type ReactNode } from "react";
import { X } from "lucide-react";
import { stateLabel, useRecords } from "./data";

import { Status, EmptyState } from "./kit";
import { EnforcementForm } from "./enforcement-form";

const TABS = [
  "Business",
  "Team",
  "Wallets",
  "Payments",
  "Credentials",
  "Products",
  "Subscription",
  "Compliance",
  "Security",
  "Support",
  "Admin history",
  "Enforce",
] as const;

export function OrgProfile({
  orgId,
  onClose,
}: {
  orgId: string;
  onClose: () => void;
}) {
  const { organizations } = useRecords();
  const [tab, setTab] = useState<(typeof TABS)[number]>("Business");
  const o = organizations.find((x) => x.id === orgId);
  const row = (k: string, v: ReactNode) => (
    <div className="grid grid-cols-[130px_minmax(0,1fr)] gap-2 border-b border-border py-2 text-sm last:border-0">
      <span className="text-muted-foreground">{k}</span>
      <span className="min-w-0 break-words">{v}</span>
    </div>
  );
  return (
    <div
      className="fixed inset-0 z-50"
      role="dialog"
      aria-modal
      aria-label="Organization profile"
    >
      <button
        aria-label="Close profile"
        className="absolute inset-0 bg-overlay"
        onClick={onClose}
      />
      <aside className="cc-fade absolute inset-y-0 right-0 flex w-full max-w-2xl flex-col border-l border-border bg-background">
        <header className="flex items-start justify-between gap-3 border-b border-border p-5">
          <div className="min-w-0">
            <p className="text-xs text-muted-foreground">
              <code>{orgId}</code>
            </p>
            <h2 className="truncate text-lg font-semibold">
              {o?.name ?? "Organization"}
            </h2>
            {o && (
              <div className="mt-1.5 flex flex-wrap gap-1.5">
                <Status v={stateLabel(o.state)} />
              </div>
            )}
          </div>
          <button
            aria-label="Close"
            onClick={onClose}
            className="rounded-md p-1.5 hover:bg-secondary"
          >
            <X size={16} />
          </button>
        </header>
        <div className="flex gap-1 overflow-x-auto border-b border-border px-3 py-2">
          {TABS.map((t) => (
            <button
              key={t}
              onClick={() => setTab(t)}
              className={`whitespace-nowrap rounded-md px-2.5 py-1 text-xs ${tab === t ? "bg-secondary font-medium" : "text-muted-foreground hover:text-foreground"}`}
            >
              {t}
            </button>
          ))}
        </div>
        <div className="flex-1 space-y-3 overflow-y-auto p-5">
          {!o ? (
            <EmptyState text="This organization is unavailable." />
          ) : (
            <>
              {tab === "Business" && (
                <div>
                  {row("Name", o.name)}
                  {row("Created", o.created)}
                  {row("Active members", o.members)}
                  {row("Country", o.country)}
                  {row("Account manager", o.manager)}
                  {row("Networks", o.networks)}
                  {row("Last activity", o.lastActive)}
                </div>
              )}
              {tab !== "Business" && tab !== "Enforce" && (
                <EmptyState text="No records are available for this organization in this view." />
              )}
              {tab === "Enforce" && (
                <EnforcementForm orgId={o.id} orgOptions={organizations} />
              )}
            </>
          )}
        </div>
      </aside>
    </div>
  );
}
