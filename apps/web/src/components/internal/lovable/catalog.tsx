import { z } from "zod";
import type { ReactNode } from "react";
import type { StaffSectionId } from "@/api/staff";
export type SectionId = StaffSectionId | "overview" | "providers";
import {
  Activity,
  AlertOctagon,
  BadgeCheck,
  Ban,
  Building2,
  ChevronRight,
  Command,
  CreditCard,
  FileSearch,
  KeyRound,
  LayoutDashboard,
  LifeBuoy,
  Lock,
  Menu,
  Moon,
  PlugZap,
  Radar,
  ScrollText,
  Search,
  Server,
  ShieldAlert,
  Sun,
  Wallet,
  X,
} from "lucide-react";
export const SECTIONS: {
  id: SectionId;
  label: string;
  icon: ReactNode;
  group: string;
  blurb: string;
}[] = [
  {
    id: "overview",
    label: "Command Overview",
    icon: <LayoutDashboard size={15} />,
    group: "Operate",
    blurb: "Executive operations summary",
  },
  {
    id: "organizations",
    label: "Organizations",
    icon: <Building2 size={15} />,
    group: "Operate",
    blurb: "Directory and organization profiles",
  },
  {
    id: "payments",
    label: "Payments Monitoring",
    icon: <Activity size={15} />,
    group: "Operate",
    blurb: "Platform activity across Solana and Base",
  },
  {
    id: "outcomes",
    label: "Outcomes & Recovery",
    icon: <FileSearch size={15} />,
    group: "Operate",
    blurb: "Unresolved outcomes and recovery cases",
  },
  {
    id: "support",
    label: "Support & Incidents",
    icon: <LifeBuoy size={15} />,
    group: "Operate",
    blurb: "Tickets, incidents and runbooks",
  },
  {
    id: "risk",
    label: "Risk Intelligence",
    icon: <Radar size={15} />,
    group: "Govern",
    blurb: "Signals and investigation cases",
  },
  {
    id: "compliance",
    label: "Compliance & KYB",
    icon: <BadgeCheck size={15} />,
    group: "Govern",
    blurb: "Onboarding, screening and reviews",
  },
  {
    id: "enforcement",
    label: "Account Enforcement",
    icon: <Ban size={15} />,
    group: "Govern",
    blurb: "Restrictions, suspensions, reinstatements",
  },
  {
    id: "audit",
    label: "Audit & Security",
    icon: <ScrollText size={15} />,
    group: "Govern",
    blurb: "Append-only audit events",
  },
  {
    id: "infrastructure",
    label: "Infrastructure",
    icon: <Server size={15} />,
    group: "Platform",
    blurb: "API, database, workers, RPC",
  },
  {
    id: "wallets",
    label: "Wallets & Signing",
    icon: <Wallet size={15} />,
    group: "Platform",
    blurb: "Provisioning and signing health",
  },
  {
    id: "providers",
    label: "Provider Integrations",
    icon: <PlugZap size={15} />,
    group: "Platform",
    blurb: "Alchemy, Turnkey, Paystack, KYT",
  },
  {
    id: "billing",
    label: "Billing & Revenue",
    icon: <CreditCard size={15} />,
    group: "Platform",
    blurb: "Subscriptions, invoices, collections",
  },
];

export const ACCOUNT_STATES = [
  "active",
  "under_review",
  "restricted",
  "suspended",
  "reinstated",
  "reinstatement_pending",
  "closed",
] as const;
export type AccountState = (typeof ACCOUNT_STATES)[number];
export const ACCOUNT_STATE_LABEL: Record<AccountState, string> = {
  active: "Active",
  under_review: "Under Review",
  restricted: "Restricted",
  suspended: "Suspended",
  reinstated: "Reinstated",
  reinstatement_pending: "Reinstatement Pending",
  closed: "Closed",
};
export const CAPABILITIES = {
  checkout_creation: "New checkout creation",
  payout_initiation: "New payout initiation",
  wallet_provisioning: "New wallet provisioning",
  gas_sponsorship: "New gas sponsorship",
  treasury_sweeps: "New treasury sweep initiation",
} as const;
export type Capability = keyof typeof CAPABILITIES;
export const ENFORCEMENT_ACTIONS = {
  flag: {
    label: "Flag for investigation",
    highImpact: false,
    needsReviewDate: false,
  },
  review: {
    label: "Place under review",
    highImpact: false,
    needsReviewDate: true,
  },
  restrict: {
    label: "Restrict selected capabilities",
    highImpact: false,
    needsReviewDate: true,
  },
  revoke_credentials: {
    label: "Revoke / suspend API credentials",
    highImpact: false,
    needsReviewDate: false,
  },
  suspend: {
    label: "Suspend organization",
    highImpact: true,
    needsReviewDate: true,
  },
  reinstate: {
    label: "Reinstate organization",
    highImpact: true,
    needsReviewDate: false,
  },
  close: {
    label: "Close organization",
    highImpact: true,
    needsReviewDate: false,
  },
} as const;
export type EnforcementKind = keyof typeof ENFORCEMENT_ACTIONS;
export const requiresDualApproval = (a: EnforcementKind) =>
  ENFORCEMENT_ACTIONS[a].highImpact;
export const NOTIFICATION_POLICIES = {
  notify_now: "Notify organization owners when the action takes effect",
  notify_after_review: "Notify after second approval",
  legal_hold:
    "Withhold notification (legal / law-enforcement hold — requires policy reference)",
} as const;

export const enforcementRequestSchema = z
  .object({
    orgId: z.string().trim().min(1, "Choose an organization"),
    action: z.enum(
      Object.keys(ENFORCEMENT_ACTIONS) as [
        EnforcementKind,
        ...EnforcementKind[],
      ],
    ),
    reason: z
      .string()
      .trim()
      .min(20, "Document the reason (20+ characters)")
      .max(2000),
    evidence: z
      .string()
      .trim()
      .min(10, "Link evidence or describe the policy violation"),
    policyRef: z.string().trim().min(1, "Reference the policy that applies"),
    caseRef: z
      .string()
      .trim()
      .regex(
        /^(CASE|INC|RISK)-\d+$/,
        "Use a case or incident reference such as CASE-2041",
      ),
    capabilities: z.array(
      z.enum(Object.keys(CAPABILITIES) as [Capability, ...Capability[]]),
    ),
    credentialIds: z.string().trim(),
    effectiveAt: z
      .string()
      .regex(/^\d{4}-\d{2}-\d{2}$/, "Choose an effective date"),
    reviewAt: z.string(),
    notification: z.enum(
      Object.keys(NOTIFICATION_POLICIES) as [
        keyof typeof NOTIFICATION_POLICIES,
        ...(keyof typeof NOTIFICATION_POLICIES)[],
      ],
    ),
    appealPath: z
      .string()
      .trim()
      .min(10, "Describe how the customer can appeal or how this is reversed"),
    confirmText: z.string(),
  })
  .superRefine((v, ctx) => {
    if (v.action === "restrict" && v.capabilities.length === 0)
      ctx.addIssue({
        code: "custom",
        path: ["capabilities"],
        message: "Select at least one capability to restrict",
      });
    if (v.action === "revoke_credentials" && !v.credentialIds)
      ctx.addIssue({
        code: "custom",
        path: ["credentialIds"],
        message: "List the credential IDs to revoke",
      });
    if (ENFORCEMENT_ACTIONS[v.action].needsReviewDate) {
      if (!/^\d{4}-\d{2}-\d{2}$/.test(v.reviewAt))
        ctx.addIssue({
          code: "custom",
          path: ["reviewAt"],
          message: "Set an expiry or review date",
        });
      else if (v.reviewAt <= v.effectiveAt)
        ctx.addIssue({
          code: "custom",
          path: ["reviewAt"],
          message: "Review date must be after the effective date",
        });
    }
    if (v.confirmText.trim() !== v.orgId.trim())
      ctx.addIssue({
        code: "custom",
        path: ["confirmText"],
        message: "Type the organization ID exactly to confirm",
      });
  });
export type EnforcementRequestInput = z.infer<typeof enforcementRequestSchema>;
