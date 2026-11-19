import type { ReactNode } from "react";
import { BookOpen, Lock, ShieldOff } from "lucide-react";
import {
  ACCOUNT_STATES,
  ACCOUNT_STATE_LABEL,
  CAPABILITIES,
  ENFORCEMENT_ACTIONS,
  SECTIONS,
  type SectionId,
} from "./catalog";
import { DataTable, EmptyState, Metric, Panel, Pill, Status } from "./kit";
import { useCC } from "./state";
import {
  useRecords,
  stateLabel,
  formatAmount,
  compareAmount,
  proposedPrice,
  unavailable,
} from "./data";
import { EnforcementForm } from "./enforcement-form";
function Header({ id, children }: { id: SectionId; children?: ReactNode }) {
  const s = SECTIONS.find((x) => x.id === id)!;
  const { env } = useCC();
  const data = useRecords();
  return (
    <div className="flex flex-wrap items-end justify-between gap-3">
      <div className="min-w-0">
        <h1 className="text-xl font-semibold tracking-tight">{s.label}</h1>
        <p className="text-sm text-muted-foreground">
          {s.blurb} ·{" "}
          <span
            className={env === "production" ? "text-destructive" : "text-info"}
          >
            {env === "production"
              ? "Production"
              : env === "staging"
                ? "Staging"
                : "Development"}{" "}
            figures only
          </span>
        </p>
      </div>
      {children}
      {data.loading && (
        <p role="status" className="w-full text-xs text-muted-foreground">
          Loading records...
        </p>
      )}
      {data.error && (
        <p role="alert" className="w-full text-xs text-destructive">
          {data.error}
        </p>
      )}
    </div>
  );
}
const grid4 = "grid gap-3 grid-cols-[repeat(auto-fit,minmax(170px,1fr))]";
const twoCol =
  "grid gap-4 grid-cols-[repeat(auto-fit,minmax(min(100%,380px),1fr))]";
const filterNet = <T extends { chain: string }>(rows: T[], n: string) =>
  n === "all" ? rows : rows.filter((r) => r.chain.toLowerCase().includes(n));
const Gated = ({ id, children }: { id: SectionId; children: ReactNode }) => (
  <>
    <Header id={id} />
    {children}
  </>
);

// ---------- A. Overview ----------
export function OverviewSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  const { network, range, openOrg, env } = useCC();
  const show = true;
  const pays = filterNet(payments, network);

  const payouts = pays.filter(
    (p) => p.type === "Payout" || p.type === "Batch payment",
  );
  const failed = payouts.filter((p) => p.status === "Failed").length;
  const days = { "24h": 2, "7d": 7, "30d": 30, "90d": 30 }[range];
  return (
    <>
      <Header id="overview" />
      <div className={grid4}>
        <Metric
          label="Registered orgs"
          value={overview?.organizations ?? unavailable}
          sub={
            raw.organizations
              ? `${organizations.filter((o) => o.state === "active").length} active`
              : undefined
          }
        />
        <Metric
          label="Suspended / restricted"
          value={
            raw.organizations
              ? organizations.filter(
                  (o) => o.state === "suspended" || o.state === "restricted",
                ).length
              : unavailable
          }
          tone="warn"
          sub="Blocks new activity only"
        />
        <Metric label="Pending compliance reviews" value={unavailable} />
        <Metric
          label="Verified payment volume"
          value={unavailable}
          sub="No stablecoin activity recorded"
          series={[]}
        />
        <Metric
          label="Checkout activity"
          value={unavailable}
          sub="orders & links"
          series={[]}
        />
        <Metric
          label="Payout success"
          value={
            payouts.length
              ? `${Math.round(((payouts.length - failed) / payouts.length) * 100)}%`
              : "—"
          }
          sub={undefined}
          tone={failed ? "warn" : undefined}
        />
        <Metric label="Treasury sweeps" value={unavailable} sub="initiated" />
        <Metric
          label="Unresolved outcomes"
          value={raw.outcomes?.total_count ?? unavailable}
          tone="bad"
        />
        <Metric label="Active risk alerts" value={unavailable} tone="bad" />
        <Metric
          label="API availability"
          value={unavailable}
          sub="No availability history"
          series={[]}
        />
        <Metric
          label="Revenue (MRR)"
          value={unavailable}
          sub="Recurring revenue not established"
        />
        <Metric label="Unpaid invoices" value={unavailable} tone="warn" />
      </div>
      <div className={twoCol}>
        <Panel
          title={`Verified volume · last ${range}`}
          action={<Pill tone="info">{env}</Pill>}
        >
          <div className="grid h-44 place-items-center">
            <EmptyState text="No verified payment history available." />
          </div>
        </Panel>
        <Panel title="Priority alerts">
          {!riskCases.length && (
            <EmptyState text="No screening alerts available." />
          )}
          <ul className="divide-y divide-border text-sm">
            {riskCases
              .filter((r) => r.severity === "Critical" || r.severity === "High")
              .slice(0, 5)
              .map((r) => (
                <li
                  key={r.id}
                  className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-2 py-2"
                >
                  <span className="min-w-0 truncate">
                    <span className="text-muted-foreground">{r.id}</span> ·{" "}
                    {r.signal} — {r.org}
                  </span>
                  <Status v={r.severity} />
                </li>
              ))}
          </ul>
        </Panel>
        <Panel title="Recent incidents">
          {!incidents.length && (
            <EmptyState text="No incident records available." />
          )}
          <ul className="divide-y divide-border text-sm">
            {incidents.map((i) => (
              <li
                key={i.id}
                className="grid grid-cols-[minmax(0,1fr)_auto] gap-2 py-2"
              >
                <span className="min-w-0 truncate">
                  {i.id} · {i.title}
                </span>
                <Status v={i.status} />
              </li>
            ))}
          </ul>
        </Panel>
        <Panel title="Infrastructure & providers">
          <ul className="divide-y divide-border text-sm">
            {[
              ["Rust API", raw.infrastructure ? "Connected" : "Unknown"],
              ["Solana RPC / indexer", "Unknown"],
              ["Base RPC", "Unknown"],
              ...providers.slice(0, 3).map((p) => [p.provider, p.state]),
            ].map(([k, v]) => (
              <li key={k} className="flex justify-between gap-2 py-2">
                <span>{k}</span>
                <Status v={v!} />
              </li>
            ))}
          </ul>
        </Panel>
      </div>
      <Panel title="Highest-risk organizations">
        {!organizations.some((o) => o.riskScore !== null) && (
          <EmptyState text="No organization risk assessments available." />
        )}
        <ul className="divide-y divide-border text-sm">
          {[...organizations]
            .filter((o) => o.riskScore !== null)
            .sort((a, b) => (b.riskScore ?? 0) - (a.riskScore ?? 0))
            .slice(0, 4)
            .map((o) => (
              <li key={o.id}>
                <button
                  onClick={() => openOrg(o.id)}
                  className="grid w-full grid-cols-[minmax(0,1fr)_auto] gap-2 py-2 text-left hover:text-primary"
                >
                  <span className="min-w-0 truncate">
                    {o.name} — {o.riskReasons[0] ?? "—"}
                  </span>
                  <span className="tabular-nums">
                    {o.riskScore ?? unavailable}
                  </span>
                </button>
              </li>
            ))}
        </ul>
      </Panel>
    </>
  );
}

// ---------- B. Organizations ----------
export function OrganizationsSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  const { openOrg } = useCC();
  return (
    <Gated id="organizations">
      <DataTable
        id="orgs"
        rows={organizations}
        onOpen={(o) => openOrg(o.id)}
        filters={[
          { key: "state", label: "Status", get: (o) => stateLabel(o.state) },
          { key: "plan", label: "Plan", get: (o) => o.plan },
          { key: "kyb", label: "Verification", get: (o) => o.verification },
        ]}
        columns={[
          {
            key: "name",
            label: "Organization",
            get: (o) => o.name,
            render: (o) => (
              <span>
                <span className="font-medium">{o.name}</span>
                <br />
                <code className="text-[11px] text-muted-foreground">
                  {o.id}
                </code>
              </span>
            ),
          },
          {
            key: "kyb",
            label: "Verification",
            get: (o) => o.verification,
            render: (o) => <Status v={o.verification} />,
          },
          { key: "plan", label: "Plan", get: (o) => o.plan },
          {
            key: "billing",
            label: "Billing",
            get: (o) => o.billing,
            render: (o) => <Status v={o.billing} />,
          },
          { key: "networks", label: "Networks", get: (o) => o.networks },
          {
            key: "volume",
            label: "Volume 30d",
            get: (o) => o.volume30d,
            render: (o) => <span className="tabular-nums">{o.volume30d}</span>,
          },
          {
            key: "risk",
            label: "Risk",
            get: (o) => o.riskScore ?? unavailable,
            render: (o) => (
              <span
                title={
                  o.riskReasons.join("; ") || "No risk assessment available"
                }
                className={`tabular-nums ${(o.riskScore ?? 0) > 70 ? "text-destructive" : (o.riskScore ?? 0) > 40 ? "text-warning" : ""}`}
              >
                {o.riskScore ?? unavailable}
              </span>
            ),
          },
          {
            key: "state",
            label: "Status",
            get: (o) => stateLabel(o.state),
            render: (o) => <Status v={stateLabel(o.state)} />,
          },
          { key: "created", label: "Created", get: (o) => o.created },
          { key: "last", label: "Last active", get: (o) => o.lastActive },
          { key: "mgr", label: "Manager", get: (o) => o.manager },
        ]}
      />
    </Gated>
  );
}

// ---------- C. Enforcement ----------
export function EnforcementSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  const show = true;
  return (
    <>
      <Header id="enforcement" />
      <div className={twoCol}>
        <Panel title="Request an enforcement action" className="lg:col-span-2">
          <EnforcementForm orgOptions={show ? organizations : []} />
        </Panel>
        <Panel title="Account states">
          <div className="flex flex-wrap gap-1.5">
            {ACCOUNT_STATES.map((s) => (
              <Status key={s} v={ACCOUNT_STATE_LABEL[s]} />
            ))}
          </div>
          <p className="mt-3 text-xs text-muted-foreground">
            Suspension, reinstatement and closure require dual approval. Every
            action needs a permission, reason, evidence, case reference, scope,
            dates, notification policy and appeal path, and produces an audit
            event.
          </p>
        </Panel>
        <Panel title="Financial safety rules">
          <ul className="space-y-2 text-xs text-muted-foreground">
            <li className="flex gap-2">
              <ShieldOff size={13} className="mt-0.5 shrink-0 text-primary" />
              Restrictions block newly initiated actions:{" "}
              {Object.values(CAPABILITIES).join(", ").toLowerCase()}.
            </li>
            <li className="flex gap-2">
              <ShieldOff size={13} className="mt-0.5 shrink-0 text-primary" />
              On-chain transactions already submitted are never cancelled;
              monitoring, reconciliation, evidence and recovery continue.
            </li>
            <li className="flex gap-2">
              <Lock size={13} className="mt-0.5 shrink-0 text-primary" />
              No staff action can move or confiscate funds, extract private keys
              or sign customer transactions.
            </li>
            <li className="flex gap-2">
              <Lock size={13} className="mt-0.5 shrink-0 text-primary" />
              Risk scores never trigger automatic suspension without a
              separately approved backend policy.
            </li>
          </ul>
        </Panel>
        <Panel title="Pending approvals">
          <p className="text-sm text-muted-foreground">
            Approval requests are not available yet.
          </p>
          <p className="mt-2 text-xs text-muted-foreground">
            Supported actions:{" "}
            {Object.values(ENFORCEMENT_ACTIONS)
              .map((a) => a.label)
              .join(" · ")}
          </p>
        </Panel>
      </div>
    </>
  );
}

// ---------- D. Risk ----------
export function RiskSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  return (
    <Gated id="risk">
      <div className={grid4}>
        {(["Critical", "High", "Medium", "Low"] as const).map((s) => (
          <Metric
            key={s}
            label={`${s} cases`}
            value={unavailable}
            tone={s === "Critical" ? "bad" : s === "High" ? "warn" : undefined}
          />
        ))}
      </div>
      <DataTable
        id="risk"
        rows={riskCases}
        filters={[
          { key: "sev", label: "Severity", get: (r) => r.severity },
          { key: "status", label: "Disposition", get: (r) => r.status },
          { key: "signal", label: "Signal", get: (r) => r.signal },
        ]}
        columns={[
          { key: "id", label: "Case", get: (r) => r.id },
          {
            key: "sev",
            label: "Severity",
            get: (r) => r.severity,
            render: (r) => <Status v={r.severity} />,
          },
          { key: "signal", label: "Triggering signal", get: (r) => r.signal },
          { key: "org", label: "Organization", get: (r) => r.org },
          {
            key: "ref",
            label: "Wallet / tx",
            get: (r) => r.ref,
            render: (r) => <code className="text-xs">{r.ref}</code>,
          },
          {
            key: "evidence",
            label: "Evidence",
            get: (r) => r.evidence.join(" | "),
            render: (r) => (
              <span className="text-xs text-muted-foreground">
                {r.evidence.length} records
              </span>
            ),
          },
          { key: "rev", label: "Reviewer", get: (r) => r.reviewer },
          { key: "opened", label: "Opened", get: (r) => r.opened },
          {
            key: "status",
            label: "Disposition",
            get: (r) => r.status,
            render: (r) => <Status v={r.status} />,
          },
        ]}
      />
      <p className="text-xs text-muted-foreground">
        Scores are explainable from recorded evidence. Crossing a threshold
        never suspends an organization automatically.
      </p>
    </Gated>
  );
}

// ---------- E. Compliance ----------
export function ComplianceSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  return (
    <Gated id="compliance">
      <DataTable
        id="kyb"
        rows={kybReviews}
        filters={[
          { key: "kyb", label: "KYB", get: (k) => k.kyb },
          { key: "scr", label: "Screening", get: (k) => k.screening },
          { key: "risk", label: "Risk", get: (k) => k.risk },
        ]}
        columns={[
          { key: "id", label: "Review", get: (k) => k.id },
          { key: "org", label: "Organization", get: (k) => k.org },
          { key: "stage", label: "Stage", get: (k) => k.stage },
          {
            key: "kyb",
            label: "KYB",
            get: (k) => k.kyb,
            render: (k) => <Status v={k.kyb} />,
          },
          {
            key: "scr",
            label: "Sanctions / KYT",
            get: (k) => k.screening,
            render: (k) => <Status v={k.screening} />,
          },
          { key: "jur", label: "Jurisdiction", get: (k) => k.jurisdiction },
          {
            key: "risk",
            label: "Risk class",
            get: (k) => k.risk,
            render: (k) => <Status v={k.risk} />,
          },
          { key: "sub", label: "Submitted", get: (k) => k.submitted },
        ]}
      />
      <p className="text-xs text-muted-foreground">
        No verification decisions are available.
      </p>
    </Gated>
  );
}

// ---------- F. Payments ----------
export function PaymentsSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  const { network } = useCC();
  return (
    <Gated id="payments">
      <DataTable
        id="payments"
        rows={filterNet(payments, network)}
        filters={[
          { key: "type", label: "Activity", get: (p) => p.type },
          { key: "asset", label: "Asset", get: (p) => p.asset },
          { key: "chain", label: "Chain", get: (p) => p.chain },
          { key: "status", label: "Status", get: (p) => p.status },
          { key: "exc", label: "Exception", get: (p) => p.exception },
        ]}
        columns={[
          {
            key: "id",
            label: "ID",
            get: (p) => p.id,
            render: (p) => <code className="text-xs">{p.id}</code>,
          },
          { key: "type", label: "Activity", get: (p) => p.type },
          { key: "org", label: "Organization", get: (p) => p.org },
          {
            key: "amt",
            label: "Amount",
            exportLabel: "Amount (original minor units and currency)",
            compare: compareAmount,
            get: (p) => `${p.amount} ${p.currency}`,
            render: (p) => (
              <span className="tabular-nums">
                {formatAmount(p.amount, p.currency)}
              </span>
            ),
          },
          { key: "chain", label: "Chain", get: (p) => p.chain },
          {
            key: "status",
            label: "Status",
            get: (p) => p.status,
            render: (p) => <Status v={p.status} />,
          },
          { key: "exc", label: "Exception", get: (p) => p.exception },
          { key: "at", label: "Time (UTC)", get: (p) => p.at },
        ]}
      />
      <p className="text-xs text-muted-foreground">
        Subscription purchases are shown separately from stablecoin activity.
        Amounts retain their original currency.
      </p>
    </Gated>
  );
}

// ---------- G. Outcomes ----------
export function OutcomesSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  return (
    <Gated id="outcomes">
      <DataTable
        id="outcomes"
        rows={outcomes}
        filters={[
          { key: "kind", label: "Type", get: (o) => o.kind },
          { key: "status", label: "Status", get: (o) => o.status },
        ]}
        columns={[
          { key: "id", label: "Case", get: (o) => o.id },
          { key: "kind", label: "Type", get: (o) => o.kind },
          { key: "org", label: "Organization", get: (o) => o.org },
          {
            key: "amt",
            label: "Amount",
            exportLabel: "Amount (original minor units and currency)",
            compare: compareAmount,
            get: (o) => `${o.amount} ${o.currency}`,
            render: (o) => (
              <span className="tabular-nums">
                {formatAmount(o.amount, o.currency)}
              </span>
            ),
          },
          { key: "owner", label: "Owner", get: (o) => o.owner },
          { key: "age", label: "Age", get: (o) => o.age },
          {
            key: "status",
            label: "Status",
            get: (o) => o.status,
            render: (o) => <Status v={o.status} />,
          },
        ]}
      />
      <Panel title="Approved safe-resolution actions">
        <p className="text-sm text-muted-foreground">
          Re-check chain evidence, attach a signed evidence receipt, escalate,
          or mark resolved with notes. There is deliberately no generic “Retry
          payment” — a retry could create a duplicate transfer.
        </p>
      </Panel>
    </Gated>
  );
}

// ---------- H. Wallets ----------
export function WalletsSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  return (
    <Gated id="wallets">
      <div className={grid4}>
        <Metric label="Provisioning success" value={unavailable} />
        <Metric label="Pending signing requests" value={unavailable} />
        <Metric
          label="Authorization failures (24h)"
          value={unavailable}
          tone="warn"
        />
        <Metric label="Expired signing requests" value={unavailable} />
        <Metric label="Policy rejection rate" value={unavailable} />
        <Metric label="Network split" value={unavailable} sub="Solana / Base" />
      </div>
      <Panel title="Key material">
        <p className="flex gap-2 text-sm text-muted-foreground">
          <Lock size={14} className="mt-0.5 shrink-0" />
          Private keys, seed phrases and signing secrets are never available
          here, and staff cannot sign on a customer's behalf.
        </p>
      </Panel>
    </Gated>
  );
}

// ---------- I. Infrastructure ----------
export function InfrastructureSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  const measured = raw.infrastructure?.rows ?? [];
  const db = measured.find((r) => r["id"] === "Database");
  const queue = measured.find((r) => r["id"] === "Email delivery queue");
  const workers = measured.filter((r) =>
    ["Payment worker", "Mail worker", "Native observer"].includes(
      r["id"] ?? "",
    ),
  );
  const workerState =
    workers.length !== 3
      ? "Unknown"
      : workers.some((r) => r["state"] === "Degraded")
        ? "Degraded"
        : workers.some((r) => r["state"] === "Stale")
          ? "Stale"
          : workers.every((r) => r["state"] === "Healthy")
            ? "Healthy"
            : "Not observed";
  const alchemy = providers.find((p) => p.provider === "Alchemy");
  const rows: [string, string, string][] = [
    [
      "Rust API",
      db ? "Connected" : "Unknown",
      db ? "Request completed" : unavailable,
    ],
    [
      "PostgreSQL",
      db ? "Connected" : "Unknown",
      db ? "Query completed" : unavailable,
    ],
    [
      "Workers",
      workerState,
      `${workers.filter((r) => r["state"] === "Healthy").length} of 3 recent successful polls`,
    ],
    [
      "Queue depth",
      queue ? "Measured" : "Unknown",
      queue ? `${queue["value"]} email requests` : unavailable,
    ],
    ["Failed jobs (24h)", "Unknown", unavailable],
    [
      "Solana RPC",
      alchemy?.state === "Connected" ? "Connected" : "Not verified",
      "Alchemy network identity check",
    ],
    [
      "Base RPC",
      alchemy?.state === "Connected" ? "Connected" : "Not verified",
      "Alchemy network identity check",
    ],
    ["Indexer lag", "Unknown", unavailable],
    ["CCTP attestations", "Unknown", unavailable],
    ["Webhook failures", "Unknown", unavailable],
    ["Backups", "Unknown", unavailable],
    ...[
      "Payment worker",
      "Mail worker",
      "Native observer",
      "Wallet approvals",
      "Approval watchdog",
      "Uncertain provider requests",
    ].map((id): [string, string, string] => {
      const row = measured.find((r) => r["id"] === id);
      return [id, row?.["state"] ?? "Unknown", row?.["value"] ?? unavailable];
    }),
  ];

  return (
    <Gated id="infrastructure">
      <div className="grid gap-3 grid-cols-[repeat(auto-fit,minmax(220px,1fr))]">
        {rows.map(([k, s, d], i) => (
          <Panel key={k} title={k} action={<Status v={s} />}>
            <p className="text-xs text-muted-foreground">{d}</p>
            <div className="mt-2 h-10" aria-label="No measured history" />
          </Panel>
        ))}
      </div>
      <p className="text-xs text-muted-foreground">
        In production every status here is reported by the server — nothing is
        generated as “healthy”.
      </p>
    </Gated>
  );
}

// ---------- J. Billing ----------
export function BillingSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  return (
    <Gated id="billing">
      <div className={grid4}>
        {(
          ["developer", "launch", "growth", "scale", "enterprise"] as const
        ).map((p) => (
          <Metric
            key={p}
            label={p}
            value={unavailable}
            sub={proposedPrice(p, pricing)}
          />
        ))}
      </div>
      <DataTable
        id="invoices"
        rows={invoices}
        filters={[
          { key: "status", label: "Status", get: (i) => i.status },
          { key: "ps", label: "Paystack", get: (i) => i.paystack },
        ]}
        columns={[
          { key: "id", label: "Invoice / payment", get: (i) => i.id },
          { key: "org", label: "Organization", get: (i) => i.org },
          { key: "plan", label: "Plan", get: (i) => i.plan },
          {
            key: "amt",
            label: "Amount",
            exportLabel: "Amount (original minor units and currency)",
            compare: compareAmount,
            get: (i) => `${i.amount} ${i.currency}`,
            render: (i) => (
              <span className="tabular-nums">
                {formatAmount(i.amount, i.currency)}
              </span>
            ),
          },
          {
            key: "status",
            label: "Status",
            get: (i) => i.status,
            render: (i) => <Status v={i.status} />,
          },
          {
            key: "ps",
            label: "Paystack (test)",
            get: (i) => i.paystack,
            render: (i) => <Status v={i.paystack} />,
          },
          { key: "due", label: "Recorded", get: (i) => i.due },
        ]}
      />
      <p className="text-xs text-muted-foreground">
        The backend billing ledger is authoritative; this screen never computes
        invoices or changes prices. Payment receipts retain their original
        currency and identity.
      </p>
    </Gated>
  );
}

// ---------- K. Providers ----------
export function ProvidersSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  const show = true;
  const rows = providers;
  return (
    <>
      <Header id="providers" />
      <div className="grid gap-3 grid-cols-[repeat(auto-fit,minmax(240px,1fr))]">
        {rows.map((p) => (
          <Panel
            key={p.provider}
            title={p.provider}
            action={p.state ? <Status v={p.state} /> : <Pill>Unknown</Pill>}
          >
            <p className="text-xs text-muted-foreground">{p.scope}</p>
            <p className="mt-2 text-xs">{p.detail}</p>
          </Panel>
        ))}
      </div>
      <p className="text-xs text-muted-foreground">
        “Connected” appears only after a recent successful server-side check —
        never because an account or key exists. Credentials are never displayed.
      </p>
    </>
  );
}

// ---------- L. Support ----------
export function SupportSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  return (
    <Gated id="support">
      <div className={twoCol}>
        {(raw.support?.rows ?? []).map((r) => (
          <Panel
            key={r["id"]}
            title={`Request ${r["id"]}`}
            action={<Status v={stateLabel(r["state"]!)} />}
          >
            <p className="text-xs text-muted-foreground">
              {r["result"]} ? {r["attempts"]} delivery attempts
            </p>
          </Panel>
        ))}
        {incidents.map((i) => (
          <Panel
            key={i.id}
            title={`${i.id} · ${i.title}`}
            action={
              <span className="flex gap-1.5">
                <Status v={i.severity} />
                <Status v={i.status} />
              </span>
            }
          >
            <p className="text-xs text-muted-foreground">
              Owner {i.owner} · started {i.started}
            </p>
            <ol className="mt-2 space-y-1 border-l border-border pl-3 text-xs">
              {i.timeline.map((t) => (
                <li key={t}>{t}</li>
              ))}
            </ol>
          </Panel>
        ))}
        <Panel title="Runbooks">
          <ul className="space-y-1.5 text-sm">
            {[
              "RPC failover",
              "Webhook backlog",
              "CCTP attestation delay",
              "Suspected key compromise",
              "Customer communication templates",
            ].map((r) => (
              <li key={r} className="flex items-center gap-2">
                <BookOpen size={13} className="text-muted-foreground" />
                {r}
              </li>
            ))}
          </ul>
        </Panel>
      </div>
      <DataTable
        id="tickets"
        rows={tickets}
        filters={[
          { key: "sev", label: "Severity", get: (t) => t.severity },
          { key: "status", label: "Status", get: (t) => t.status },
        ]}
        columns={[
          { key: "id", label: "Ticket", get: (t) => t.id },
          { key: "org", label: "Organization", get: (t) => t.org },
          { key: "sub", label: "Subject", get: (t) => t.subject },
          {
            key: "sev",
            label: "Severity",
            get: (t) => t.severity,
            render: (t) => <Status v={t.severity} />,
          },
          { key: "owner", label: "Owner", get: (t) => t.owner },
          {
            key: "status",
            label: "Status",
            get: (t) => t.status,
            render: (t) => <Status v={t.status} />,
          },
          { key: "upd", label: "Updated", get: (t) => t.updated },
        ]}
      />
    </Gated>
  );
}

// ---------- M. Audit ----------
export function AuditSection() {
  const {
    organizations,
    payments,
    outcomes,
    riskCases,
    kybReviews,
    invoices,
    providers,
    incidents,
    tickets,
    auditEvents,
    raw,
    overview,
    pricing,
  } = useRecords();
  return (
    <Gated id="audit">
      <DataTable
        id="audit"
        rows={auditEvents}
        exportName="azums-audit-export"
        filters={[
          { key: "event", label: "Event", get: (a) => a.event },
          { key: "actor", label: "Actor", get: (a) => a.actor },
        ]}
        columns={[
          { key: "at", label: "Time (UTC)", get: (a) => a.at },
          { key: "actor", label: "Actor", get: (a) => a.actor },
          { key: "event", label: "Event", get: (a) => a.event },
          {
            key: "target",
            label: "Target",
            get: (a) => a.target,
            render: (a) => <code className="text-xs">{a.target}</code>,
          },
          { key: "detail", label: "Detail", get: (a) => a.detail },
          {
            key: "id",
            label: "Audit ID",
            get: (a) => a.id,
            render: (a) => (
              <code className="text-xs text-muted-foreground">{a.id}</code>
            ),
          },
        ]}
      />
      <p className="text-xs text-muted-foreground">
        Append-only: entries can't be edited or deleted from any interface.
        Entries retain their recorded references.
      </p>
    </Gated>
  );
}

export const SECTION_COMPONENTS: Record<
  Exclude<SectionId, "overview">,
  () => ReactNode
> = {
  organizations: OrganizationsSection,
  enforcement: EnforcementSection,
  risk: RiskSection,
  compliance: ComplianceSection,
  payments: PaymentsSection,
  outcomes: OutcomesSection,
  wallets: WalletsSection,
  infrastructure: InfrastructureSection,
  billing: BillingSection,
  providers: ProvidersSection,
  support: SupportSection,
  audit: AuditSection,
};
