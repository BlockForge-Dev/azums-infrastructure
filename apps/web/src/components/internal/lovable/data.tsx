import {
  createContext,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";
import { z } from "zod";
import {
  staffRequest,
  staffSection,
  StaffError,
  type StaffSectionId,
  staffOverview,
} from "@/api/staff";
import type { Integrations } from "@/api/integrations";
import { loadPricing, usdCents, type ProposedPricing } from "@/api/pricing";
import { money } from "@/api/commercial";
import { displayError } from "@/api/display-error";
import { useCC } from "./state";

type Projection = z.infer<typeof staffSection>;
type Row = Record<string, string>;
export type Org = {
  id: string;
  name: string;
  state: string;
  created: string;
  members: string;
  verification: string;
  plan: string;
  billing: string;
  networks: string;
  volume30d: string;
  riskScore: number | null;
  riskReasons: string[];
  lastActive: string;
  manager: string;
  country: string;
};
type Payment = {
  id: string;
  org: string;
  type: string;
  asset: string;
  chain: string;
  amount: string;
  currency: string;
  status: string;
  exception: string;
  at: string;
};
type Outcome = {
  id: string;
  org: string;
  kind: string;
  amount: string;
  currency: string;
  owner: string;
  age: string;
  status: string;
};
type Invoice = {
  id: string;
  org: string;
  plan: string;
  amount: string;
  currency: string;
  status: string;
  paystack: string;
  due: string;
};
type Risk = {
  id: string;
  severity: string;
  signal: string;
  org: string;
  ref: string;
  reviewer: string;
  opened: string;
  status: string;
  evidence: string[];
};
type Kyb = {
  id: string;
  org: string;
  stage: string;
  kyb: string;
  screening: string;
  jurisdiction: string;
  risk: string;
  submitted: string;
};
type Ticket = {
  id: string;
  org: string;
  subject: string;
  severity: string;
  owner: string;
  status: string;
  updated: string;
};
type Incident = {
  id: string;
  title: string;
  severity: string;
  status: string;
  owner: string;
  started: string;
  timeline: string[];
};
type Audit = {
  id: string;
  at: string;
  actor: string;
  event: string;
  target: string;
  detail: string;
};
type Provider = {
  provider: string;
  scope: string;
  state: string;
  detail: string;
};
export type Records = {
  organizations: Org[];
  payments: Payment[];
  outcomes: Outcome[];
  invoices: Invoice[];
  riskCases: Risk[];
  kybReviews: Kyb[];
  tickets: Ticket[];
  incidents: Incident[];
  auditEvents: Audit[];
  providers: Provider[];
  raw: Partial<Record<StaffSectionId, Projection>>;
  overview: z.infer<typeof staffOverview> | undefined;
  pricing: ProposedPricing | null;
  loading: boolean;
  error: string;
  refresh: () => void;
};
const Context = createContext<Records | null>(null);
export function useRecords() {
  const c = useContext(Context);
  if (!c) throw Error("Records required");
  return c;
}
export const unavailable = "—";
export function proposedPrice(planId: string, pricing: ProposedPricing | null) {
  const value = pricing?.plans.find(
    (plan) => plan.id === planId,
  )?.monthly_minor;
  return value === undefined
    ? unavailable
    : value === null
      ? "Custom"
      : `${usdCents(value)}/mo proposed`;
}
export function formatAmount(raw: string, currency: string) {
  return /^\d+$/.test(raw) && /^[A-Z]{3}$/.test(currency)
    ? money(raw, currency)
    : unavailable;
}
export function compareAmount(
  left: { amount: string; currency: string },
  right: { amount: string; currency: string },
) {
  const currency = left.currency.localeCompare(right.currency);
  if (currency) return currency;
  if (!/^\d+$/.test(left.amount) || !/^\d+$/.test(right.amount)) return 0;
  const a = BigInt(left.amount),
    b = BigInt(right.amount);
  return a < b ? -1 : a > b ? 1 : 0;
}
export function utc(value: string) {
  const d = new Date(value);
  return Number.isNaN(d.valueOf())
    ? unavailable
    : d.toISOString().replace("T", " ").slice(0, 19);
}
export function age(value: string) {
  const elapsed = Math.max(0, Date.now() - new Date(value).valueOf());
  if (!Number.isFinite(elapsed)) return unavailable;
  if (elapsed < 60000) return "Just now";
  if (elapsed < 3600000) return `${Math.floor(elapsed / 60000)}m`;
  if (elapsed < 86400000) return `${Math.floor(elapsed / 3600000)}h`;
  return `${Math.floor(elapsed / 86400000)}d`;
}
export function stateLabel(value: string) {
  return value.replaceAll("_", " ").replace(/\b\w/g, (c) => c.toUpperCase());
}

export function RecordsProvider({
  children,
  canRead,
  overview,
  connections,
  onExpired,
}: {
  children: ReactNode;
  canRead: boolean;
  overview: Records["overview"];
  connections: Integrations | undefined;
  onExpired: () => void;
}) {
  const { section, range, network, env } = useCC();
  const [raw, setRaw] = useState<Records["raw"]>({}),
    [loading, setLoading] = useState(true),
    [error, setError] = useState(""),
    [version, setVersion] = useState(0),
    [pricing, setPricing] = useState<ProposedPricing | null>(null);
  useEffect(() => {
    const refresh = () => {
      if (document.visibilityState === "visible") setVersion((v) => v + 1);
    };
    const timer = window.setInterval(refresh, 30000);
    window.addEventListener("focus", refresh);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", refresh);
    };
  }, []);
  useEffect(() => {
    const controller = new AbortController();
    let active = true;
    const needs: StaffSectionId[] = canRead
      ? [
          ...new Set<StaffSectionId>([
            "organizations",
            ...(section === "overview"
              ? (["outcomes", "infrastructure"] as StaffSectionId[])
              : section === "providers"
                ? []
                : [section]),
          ]),
        ]
      : section === "overview" || section === "providers"
        ? []
        : [section];
    setLoading(true);
    setError("");
    setRaw({});
    void (async () => {
      try {
        if (needs.length && !canRead) throw new StaffError(403);
        const entries = await Promise.all(
          needs.map(async (id) => {
            const result = await staffRequest(
              `sections/${id}`,
              staffSection,
              undefined,
              controller.signal,
            );
            if (result.section !== id || result.environment !== env)
              throw new StaffError(502);
            return [id, result] as const;
          }),
        );
        if (active) setRaw(Object.fromEntries(entries));
      } catch (e) {
        if (active) {
          setRaw({});
          if (e instanceof StaffError && e.status === 401) onExpired();
          else setError(displayError(e));
        }
      } finally {
        if (active) setLoading(false);
      }
    })();
    return () => {
      active = false;
      controller.abort();
    };
  }, [section, canRead, env, onExpired, version]);
  useEffect(() => {
    if (section !== "billing") return;
    const c = new AbortController();
    setPricing(null);
    void loadPricing(c.signal)
      .then(setPricing)
      .catch(() => {});
    return () => c.abort();
  }, [section]);
  const activity = (name: StaffSectionId): Row[] => {
    const rows = raw[name]?.rows ?? [];
    const since =
      Date.now() -
      { "24h": 1, "7d": 7, "30d": 30, "90d": 90 }[range] * 86400000;
    return rows.filter((r) => {
      const stamp = r["created"] ?? r["verified"];
      if (stamp && new Date(stamp).valueOf() < since) return false;
      if (
        network !== "all" &&
        (name === "payments" || name === "wallets") &&
        r["network"] !== network
      )
        return false;
      return true;
    });
  };
  const organizations: Org[] = (raw.organizations?.rows ?? []).map((r) => ({
    id: r["id"]!,
    name: r["name"]!,
    state: r["status"]!,
    created: utc(r["created"]!),
    members: r["members"]!,
    verification: unavailable,
    plan: unavailable,
    billing: unavailable,
    networks: unavailable,
    volume30d: unavailable,
    riskScore: null,
    riskReasons: [],
    lastActive: unavailable,
    manager: unavailable,
    country: unavailable,
  }));
  const payments: Payment[] = activity("payments").map((r) => ({
    id: r["id"]!,
    org: r["organization"]!,
    type: "Subscription purchase",
    asset: r["currency"]!,
    chain: unavailable,
    amount: r["amount"]!,
    currency: r["currency"]!,
    status: stateLabel(r["state"]!),
    exception: unavailable,
    at: utc(r["created"]!),
  }));
  const outcomes: Outcome[] = activity("outcomes").map((r) => ({
    id: r["id"]!,
    org: r["organization"]!,
    kind: r["kind"]!,
    amount: unavailable,
    currency: unavailable,
    owner: unavailable,
    age: age(r["created"]!),
    status: stateLabel(r["state"]!),
  }));
  const invoices: Invoice[] = activity("billing").map((r) => ({
    id: r["id"]!,
    org: r["organization"]!,
    plan: unavailable,
    amount: r["amount"]!,
    currency: r["currency"]!,
    status: stateLabel(r["state"]!),
    paystack: "Verified payment",
    due: utc(r["verified"]!),
  }));
  const auditEvents: Audit[] = activity("audit").map((r) => ({
    id: r["id"]!,
    at: utc(r["created"]!),
    actor: r["actor"]!,
    event: r["action"]!,
    target: r["organization"]!,
    detail: unavailable,
  }));
  const providers: Provider[] = (connections?.providers ?? []).map((p) => ({
    provider:
      p.id === "anchain"
        ? "AnChain"
        : p.id.replace(/\b\w/g, (c) => c.toUpperCase()),
    scope:
      p.id === "alchemy"
        ? "Solana & Base RPC"
        : p.id === "turnkey"
          ? "Wallets & signing"
          : p.id === "paystack"
            ? "Subscription payments"
            : "Mainnet address intelligence",
    state: !p.configured
      ? "Not configured"
      : p.connection === "connected" &&
          p.checked_at_epoch !== null &&
          Date.now() - p.checked_at_epoch * 1000 < 900000
        ? "Connected"
        : p.connection === "unavailable"
          ? "Disconnected"
          : "Configured",
    detail:
      p.connection === "connected" &&
      p.checked_at_epoch !== null &&
      Date.now() - p.checked_at_epoch * 1000 < 900000
        ? "Connection verified"
        : !p.configured
          ? "Not connected"
          : p.id === "anchain"
            ? "Mainnet intelligence only; screening acceptance pending"
            : "Connection check unavailable",
  }));
  for (const slot of [
    { provider: "Alchemy", scope: "Solana & Base RPC" },
    { provider: "Turnkey", scope: "Wallets & signing" },
    { provider: "Paystack", scope: "Azums subscription payments" },
    { provider: "Circle CCTP", scope: "Cross-chain USDC attestations" },
    { provider: "AnChain", scope: "Mainnet address intelligence" },
  ])
    if (!providers.some((p) => p.provider === slot.provider))
      providers.push({
        ...slot,
        state: "Unknown",
        detail: "No verified connection status available",
      });
  return (
    <Context.Provider
      value={{
        organizations,
        payments,
        outcomes,
        invoices,
        riskCases: [],
        kybReviews: [],
        tickets: [],
        incidents: [],
        auditEvents,
        providers,
        raw,
        overview,
        pricing,
        loading,
        error,
        refresh: () => setVersion((v) => v + 1),
      }}
    >
      {children}
    </Context.Provider>
  );
}
