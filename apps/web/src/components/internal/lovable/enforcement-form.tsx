import { useEffect, useRef, useState, type FormEvent } from "react";
import { AlertTriangle, Loader2, ShieldCheck } from "lucide-react";
import {
  changeRestriction,
  loadRestriction,
  restrictionStates,
  type Restriction,
  type RestrictionInput,
} from "@/api/staff-restrictions";
import { displayError } from "@/api/display-error";
import { useCC } from "./state";
import { useRecords } from "./data";
const labels = {
  active: "Active",
  under_review: "Under Review",
  restricted: "Restricted",
  suspended: "Suspended",
  reinstated: "Reinstated",
} as const;
export function EnforcementForm({
  orgId: fixedOrg,
  orgOptions,
}: {
  orgId?: string;
  orgOptions: { id: string; name: string }[];
}) {
  const { canRestrict = false, reauthenticate } = useCC();
  const records = useRecords();
  const [org, setOrg] = useState(fixedOrg ?? ""),
    [state, setState] = useState<RestrictionInput["state"]>("under_review"),
    [reason, setReason] = useState(""),
    [caseRef, setCaseRef] = useState(""),
    [confirm, setConfirm] = useState("");
  const [current, setCurrent] = useState<Restriction>(),
    [step, setStep] = useState<"edit" | "confirm">("edit"),
    [busy, setBusy] = useState(false),
    [message, setMessage] = useState(""),
    [recorded, setRecorded] = useState(false);
  const pending = useRef<{
      org: string;
      key: string;
      body: RestrictionInput;
    } | null>(null),
    epoch = useRef(0),
    inFlight = useRef(false);
  useEffect(() => {
    if (fixedOrg !== undefined) setOrg(fixedOrg);
  }, [fixedOrg]);
  useEffect(() => {
    const version = ++epoch.current,
      controller = new AbortController();
    setCurrent(undefined);
    setStep("edit");
    setBusy(false);
    setMessage("");
    setRecorded(false);
    pending.current = null;
    if (org)
      void loadRestriction(org, controller.signal)
        .then((v) => {
          if (version === epoch.current) setCurrent(v);
        })
        .catch((e) => {
          if (!controller.signal.aborted && version === epoch.current)
            setMessage(displayError(e));
        });
    return () => {
      controller.abort();
      epoch.current = version + 1;
    };
  }, [org]);
  async function review(e: FormEvent) {
    e.preventDefault();
    setMessage("");
    setRecorded(false);
    if (
      reason.trim().length < 20 ||
      reason.trim().length > 2000 ||
      caseRef.trim().length < 8 ||
      caseRef.trim().length > 120
    ) {
      setMessage(
        "Add a reason of 20 to 2,000 characters and a case reference of 8 to 120 characters.",
      );
      return;
    }
    setBusy(true);
    const version = epoch.current;
    try {
      const latest = await loadRestriction(org);
      if (version !== epoch.current) return;
      setCurrent(latest);
      if (!latest.can_write) {
        setMessage(
          "Refresh your staff access and MFA verification before this change.",
        );
        return;
      }
      pending.current = {
        org,
        key: `restriction_${crypto.randomUUID()}`,
        body: {
          expected_revision: latest.revision,
          state,
          reason: reason.trim(),
          case_reference: caseRef.trim(),
        },
      };
      setConfirm("");
      setStep("confirm");
    } catch (e) {
      if (version === epoch.current) setMessage(displayError(e));
    } finally {
      if (version === epoch.current) setBusy(false);
    }
  }
  async function submit() {
    const original = pending.current;
    if (!original || confirm !== original.org || busy || inFlight.current)
      return;
    inFlight.current = true;
    setBusy(true);
    setMessage("");
    setRecorded(false);
    const version = epoch.current;
    try {
      const result = await changeRestriction(
        original.org,
        original.key,
        original.body,
      );
      if (version !== epoch.current) return;
      setRecorded(true);
      setMessage(`Organization status updated. Reference: ${result.id}`);
      pending.current = null;
      setStep("edit");
      setReason("");
      setCaseRef("");
      setConfirm("");
      setCurrent(undefined);
      records.refresh();
      try {
        const latest = await loadRestriction(original.org);
        if (version === epoch.current) setCurrent(latest);
      } catch {
        if (version === epoch.current)
          setMessage(
            `Change recorded. Reference: ${result.id}. Refresh the current status before another action.`,
          );
      }
    } catch (e) {
      if (version === epoch.current) setMessage(displayError(e));
    } finally {
      inFlight.current = false;
      if (version === epoch.current) setBusy(false);
    }
  }
  const field =
      "w-full rounded-md border border-border bg-background px-3 py-2 text-sm outline-hidden focus:border-primary",
    canWrite = canRestrict && current?.can_write === true;
  if (step === "confirm")
    return (
      <div className="space-y-4">
        <div className="rounded-lg border border-destructive/40 bg-destructive/5 p-4 text-sm">
          <p className="flex items-center gap-2 font-semibold text-destructive">
            <AlertTriangle size={15} />
            Confirm: {labels[pending.current?.body.state ?? state]}
          </p>
          <dl className="mt-3 grid gap-x-4 gap-y-1.5 text-xs sm:grid-cols-[140px_1fr]">
            <dt className="text-muted-foreground">Organization</dt>
            <dd>
              {orgOptions.find((o) => o.id === org)?.name ?? org}{" "}
              <code>{org}</code>
            </dd>
            <dt className="text-muted-foreground">Current status</dt>
            <dd>{current ? labels[current.state] : "Loading..."}</dd>
            <dt className="text-muted-foreground">Case reference</dt>
            <dd>{pending.current?.body.case_reference}</dd>
            <dt className="text-muted-foreground">Reason</dt>
            <dd>{pending.current?.body.reason}</dd>
          </dl>
          <p className="mt-3 text-xs text-muted-foreground">
            Under Review, Restricted and Suspended block new financial activity
            across the workspace. Monitoring, records and original recovery stay
            available. Reinstatement still requires the ordinary wallet,
            compliance and financial checks. This action grants no control over
            customer funds.
          </p>
        </div>
        <label className="grid gap-1 text-sm">
          Type the organization reference to confirm
          <input
            className={field}
            value={confirm}
            onChange={(e) => setConfirm(e.target.value)}
            disabled={busy}
          />
        </label>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              setStep("edit");
              setMessage("");
            }}
            className="rounded-md border border-border px-3 py-2 text-sm"
          >
            Back
          </button>
          <button
            type="button"
            onClick={() => void submit()}
            disabled={busy || !canWrite || confirm !== org}
            className="inline-flex items-center gap-2 rounded-md bg-destructive px-4 py-2 text-sm font-medium text-primary-foreground disabled:opacity-50"
          >
            {busy ? (
              <Loader2 size={14} className="animate-spin" />
            ) : (
              <ShieldCheck size={14} />
            )}
            Confirm change
          </button>
        </div>
        {message && (
          <p
            role="status"
            className={`rounded-md border px-3 py-2 text-sm ${recorded ? "border-success/40 text-success" : "border-destructive/40 text-destructive"}`}
          >
            {message}
          </p>
        )}
      </div>
    );
  return (
    <form
      onSubmit={(e) => void review(e)}
      noValidate
      className="grid gap-3 sm:grid-cols-2"
    >
      {!fixedOrg && (
        <label className="grid gap-1 text-sm">
          Organization
          <select
            className={field}
            value={org}
            onChange={(e) => setOrg(e.target.value)}
            disabled={busy}
          >
            <option value="">Choose...</option>
            {orgOptions.map((o) => (
              <option key={o.id} value={o.id}>
                {o.name} ({o.id})
              </option>
            ))}
          </select>
        </label>
      )}
      <label className="grid gap-1 text-sm">
        Action
        <select
          className={field}
          value={state}
          onChange={(e) =>
            setState(e.target.value as RestrictionInput["state"])
          }
          disabled={busy}
        >
          {restrictionStates.map((s) => (
            <option key={s} value={s} disabled={s === current?.state}>
              {labels[s]}
            </option>
          ))}
        </select>
      </label>
      <label className="grid gap-1 text-sm sm:col-span-2">
        Reason
        <textarea
          className={field}
          value={reason}
          onChange={(e) => setReason(e.target.value)}
          rows={3}
          maxLength={2000}
          disabled={busy}
        />
      </label>
      <label className="grid gap-1 text-sm">
        Case reference
        <input
          className={field}
          value={caseRef}
          onChange={(e) => setCaseRef(e.target.value)}
          maxLength={120}
          disabled={busy}
        />
      </label>
      <div className="flex flex-wrap items-center gap-3 sm:col-span-2">
        <button
          disabled={!org || !canWrite || busy}
          className="rounded-md border border-destructive/50 px-4 py-2 text-sm font-medium text-destructive hover:bg-destructive/10"
        >
          {busy ? "Loading..." : "Review action"}
        </button>
        {current && (
          <span className="text-xs text-muted-foreground">
            Current status: {labels[current.state]}
          </span>
        )}
      </div>
      {!canRestrict && (
        <p className="text-xs text-warning sm:col-span-2">
          Your account has read access.
        </p>
      )}
      {canRestrict && current && !current.can_write && (
        <p className="text-xs text-warning sm:col-span-2">
          Refresh your staff access and MFA verification before making a change.{" "}
          <button type="button" className="underline" onClick={reauthenticate}>
            Verify access again
          </button>
        </p>
      )}
      {message && (
        <p
          role="status"
          className={`rounded-md border px-3 py-2 text-sm sm:col-span-2 ${recorded ? "border-success/40 text-success" : "border-destructive/40 text-destructive"}`}
        >
          {message}
        </p>
      )}
    </form>
  );
}
