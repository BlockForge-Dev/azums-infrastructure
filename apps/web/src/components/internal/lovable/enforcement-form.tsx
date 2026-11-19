import { useState, type FormEvent } from "react";
import { AlertTriangle, Loader2, ShieldCheck, Users } from "lucide-react";
import {
  CAPABILITIES,
  ENFORCEMENT_ACTIONS,
  NOTIFICATION_POLICIES,
  enforcementRequestSchema,
  requiresDualApproval,
  type Capability,
  type EnforcementKind,
  type EnforcementRequestInput,
} from "./catalog";

const today = () => new Date().toISOString().slice(0, 10);

export function EnforcementForm({
  orgId: fixedOrg,
  orgOptions,
}: {
  orgId?: string;
  orgOptions: { id: string; name: string }[];
}) {
  const [v, setV] = useState<EnforcementRequestInput>({
    orgId: fixedOrg ?? "",
    action: "review",
    reason: "",
    evidence: "",
    policyRef: "",
    caseRef: "",
    capabilities: [],
    credentialIds: "",
    effectiveAt: today(),
    reviewAt: "",
    notification: "notify_now",
    appealPath: "",
    confirmText: "",
  });
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [step, setStep] = useState<"edit" | "confirm">("edit");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(
    null,
  );
  const set = <K extends keyof EnforcementRequestInput>(
    k: K,
    val: EnforcementRequestInput[K],
  ) => setV((p) => ({ ...p, [k]: val }));
  const backend = false;
  const permitted = false;
  const meta = ENFORCEMENT_ACTIONS[v.action];
  const dual = requiresDualApproval(v.action);

  function review(e: FormEvent) {
    e.preventDefault();
    const parsed = enforcementRequestSchema.safeParse({
      ...v,
      confirmText: v.orgId,
    });
    const next: Record<string, string> = {};
    if (!parsed.success)
      for (const i of parsed.error.issues)
        next[String(i.path[0])] ??= i.message;
    delete next["confirmText"];
    setErrors(next);
    if (!Object.keys(next).length) {
      setStep("confirm");
      setResult(null);
    }
  }
  async function submit() {
    setResult({
      ok: false,
      text: "This action is unavailable for your account.",
    });
  }

  const f =
    "w-full rounded-md border border-border bg-background px-3 py-2 text-sm outline-hidden focus:border-primary";
  const E = ({ k }: { k: string }) =>
    errors[k] ? (
      <span className="text-xs text-destructive">{errors[k]}</span>
    ) : null;

  if (step === "confirm") {
    const org = orgOptions.find((o) => o.id === v.orgId);
    return (
      <div className="space-y-4">
        <div className="rounded-lg border border-destructive/40 bg-destructive/5 p-4 text-sm">
          <p className="flex items-center gap-2 font-semibold text-destructive">
            <AlertTriangle size={15} />
            Confirm: {meta.label}
          </p>
          <dl className="mt-3 grid gap-x-4 gap-y-1.5 text-xs sm:grid-cols-[140px_1fr]">
            <dt className="text-muted-foreground">Organization</dt>
            <dd>
              {org?.name ?? v.orgId} · <code>{v.orgId}</code>
            </dd>
            {v.action === "restrict" && (
              <>
                <dt className="text-muted-foreground">Scope</dt>
                <dd>{v.capabilities.map((c) => CAPABILITIES[c]).join(", ")}</dd>
              </>
            )}
            {v.action === "revoke_credentials" && (
              <>
                <dt className="text-muted-foreground">Credentials</dt>
                <dd>{v.credentialIds}</dd>
              </>
            )}
            <dt className="text-muted-foreground">Effective / review</dt>
            <dd>
              {v.effectiveAt}
              {v.reviewAt ? ` → review ${v.reviewAt}` : ""}
            </dd>
            <dt className="text-muted-foreground">Case · policy</dt>
            <dd>
              {v.caseRef} · {v.policyRef}
            </dd>
            <dt className="text-muted-foreground">Notification</dt>
            <dd>{NOTIFICATION_POLICIES[v.notification]}</dd>
            <dt className="text-muted-foreground">Approval</dt>
            <dd>
              {dual
                ? "Dual approval — a second authorized admin must approve before anything takes effect"
                : "Single authorized admin"}
            </dd>
          </dl>
          <p className="mt-3 text-xs text-muted-foreground">
            Suspension blocks <em>newly initiated</em> restricted actions only.
            Transactions already submitted on-chain are not cancelled;
            monitoring, reconciliation, evidence retention, support access and
            safe recovery stay available. Admins can never move or seize
            customer funds, extract keys or sign for the customer.
          </p>
        </div>
        <label className="grid gap-1 text-sm">
          Type <code className="text-xs">{v.orgId}</code> to confirm
          <input
            className={f}
            value={v.confirmText}
            onChange={(e) => set("confirmText", e.target.value)}
          />
          <E k="confirmText" />
        </label>
        <div className="flex flex-wrap gap-2">
          <button
            onClick={() => setStep("edit")}
            className="rounded-md border border-border px-3 py-2 text-sm"
          >
            Back
          </button>
          <button
            onClick={submit}
            disabled={busy || !backend || !permitted}
            className="inline-flex items-center gap-2 rounded-md bg-destructive px-4 py-2 text-sm font-medium text-primary-foreground disabled:opacity-50"
          >
            {busy ? (
              <Loader2 size={14} className="animate-spin" />
            ) : dual ? (
              <Users size={14} />
            ) : (
              <ShieldCheck size={14} />
            )}
            {dual ? "Submit for second approval" : "Submit request"}
          </button>
        </div>
        {!backend && (
          <p className="text-xs text-warning">
            Enforcement requests are not available yet.
          </p>
        )}
        {backend && !permitted && (
          <p className="text-xs text-warning">Your account has read access.</p>
        )}
        {result && (
          <p
            role="status"
            className={`rounded-md border px-3 py-2 text-sm ${result.ok ? "border-success/40 text-success" : "border-destructive/40 text-destructive"}`}
          >
            {result.text}
          </p>
        )}
      </div>
    );
  }

  return (
    <form onSubmit={review} noValidate className="grid gap-3 sm:grid-cols-2">
      {!fixedOrg && (
        <label className="grid gap-1 text-sm">
          Organization
          <select
            className={f}
            value={v.orgId}
            onChange={(e) => set("orgId", e.target.value)}
          >
            <option value="">Choose…</option>
            {orgOptions.map((o) => (
              <option key={o.id} value={o.id}>
                {o.name} ({o.id})
              </option>
            ))}
          </select>
          <E k="orgId" />
        </label>
      )}
      <label className="grid gap-1 text-sm">
        Action
        <select
          className={f}
          value={v.action}
          onChange={(e) => set("action", e.target.value as EnforcementKind)}
        >
          {(Object.keys(ENFORCEMENT_ACTIONS) as EnforcementKind[]).map((k) => (
            <option key={k} value={k}>
              {ENFORCEMENT_ACTIONS[k].label}
              {ENFORCEMENT_ACTIONS[k].highImpact ? " · dual approval" : ""}
            </option>
          ))}
        </select>
      </label>
      {v.action === "restrict" && (
        <fieldset className="grid gap-1.5 text-sm sm:col-span-2">
          <legend className="mb-1">
            Capabilities to block (new activity only)
          </legend>
          <div className="grid gap-1.5 sm:grid-cols-2">
            {(Object.keys(CAPABILITIES) as Capability[]).map((c) => (
              <label
                key={c}
                className="flex items-center gap-2 rounded-md border border-border px-3 py-2 text-xs"
              >
                <input
                  type="checkbox"
                  checked={v.capabilities.includes(c)}
                  onChange={() =>
                    set(
                      "capabilities",
                      v.capabilities.includes(c)
                        ? v.capabilities.filter((x) => x !== c)
                        : [...v.capabilities, c],
                    )
                  }
                />
                {CAPABILITIES[c]}
              </label>
            ))}
          </div>
          <E k="capabilities" />
        </fieldset>
      )}
      {v.action === "revoke_credentials" && (
        <label className="grid gap-1 text-sm sm:col-span-2">
          Credential IDs (metadata only, comma separated)
          <input
            className={f}
            value={v.credentialIds}
            onChange={(e) => set("credentialIds", e.target.value)}
            placeholder="key_live_8f2…, key_test_19a…"
          />
          <E k="credentialIds" />
        </label>
      )}
      <label className="grid gap-1 text-sm sm:col-span-2">
        Documented reason
        <textarea
          rows={3}
          className={f}
          value={v.reason}
          onChange={(e) => set("reason", e.target.value)}
        />
        <E k="reason" />
      </label>
      <label className="grid gap-1 text-sm sm:col-span-2">
        Evidence or linked violation
        <input
          className={f}
          value={v.evidence}
          onChange={(e) => set("evidence", e.target.value)}
          placeholder="RISK-3105 timeline, screening record SCR-712"
        />
        <E k="evidence" />
      </label>
      <label className="grid gap-1 text-sm">
        Policy reference
        <input
          className={f}
          value={v.policyRef}
          onChange={(e) => set("policyRef", e.target.value)}
          placeholder="P-07 Acceptable use"
        />
        <E k="policyRef" />
      </label>
      <label className="grid gap-1 text-sm">
        Case / incident reference
        <input
          className={f}
          value={v.caseRef}
          onChange={(e) => set("caseRef", e.target.value)}
          placeholder="CASE-2041"
        />
        <E k="caseRef" />
      </label>
      <label className="grid gap-1 text-sm">
        Effective date
        <input
          type="date"
          className={f}
          value={v.effectiveAt}
          onChange={(e) => set("effectiveAt", e.target.value)}
        />
        <E k="effectiveAt" />
      </label>
      <label className="grid gap-1 text-sm">
        Expiry / review date{meta.needsReviewDate ? "" : " (optional)"}
        <input
          type="date"
          className={f}
          value={v.reviewAt}
          onChange={(e) => set("reviewAt", e.target.value)}
        />
        <E k="reviewAt" />
      </label>
      <label className="grid gap-1 text-sm sm:col-span-2">
        Notification policy
        <select
          className={f}
          value={v.notification}
          onChange={(e) =>
            set(
              "notification",
              e.target.value as EnforcementRequestInput["notification"],
            )
          }
        >
          {Object.entries(NOTIFICATION_POLICIES).map(([k, l]) => (
            <option key={k} value={k}>
              {l}
            </option>
          ))}
        </select>
      </label>
      <label className="grid gap-1 text-sm sm:col-span-2">
        Reversal / appeal process
        <input
          className={f}
          value={v.appealPath}
          onChange={(e) => set("appealPath", e.target.value)}
          placeholder="Owner may appeal via support within 14 days; reviewed by a second admin"
        />
        <E k="appealPath" />
      </label>
      <div className="flex flex-wrap items-center gap-3 sm:col-span-2">
        <button className="rounded-md border border-destructive/50 px-4 py-2 text-sm font-medium text-destructive hover:bg-destructive/10">
          Review action
        </button>
        {dual && (
          <span className="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
            <Users size={13} />
            Requires dual approval
          </span>
        )}
      </div>
    </form>
  );
}
