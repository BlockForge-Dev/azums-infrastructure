import { useRef, useState, type FormEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { nativeCall } from "@/api/native-financial";
import { parseUnits, formatUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import { Link } from "@tanstack/react-router";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { useSession, ErrorNotice } from "./session";

const labels = {
  prepared: "Preparing quote",
  provider_unknown: "Quote needs review",
  quoted: "Payout prepared",
  expired_unsigned: "Closed before quote",
  closed_without_transfer: "Closed without a payout",
};
export function NativeBaseSponsorship() {
  const { org, session, pending } = useSession();
  const cache = useQueryClient(),
    lock = useRef(false);
  const [open, setOpen] = useState<"policy" | "payout">(),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const permissions = [...org.permissions].sort().join(",");
  const root = [
    session.user.id,
    org.environment,
    org.id,
    permissions,
    "native-base-sponsorship",
  ];
  const canRead =
    org.environment === "staging" && org.permissions.includes("payouts:read");
  const canApprove = [
    "payouts:read",
    "payouts:write",
    "payouts:approve",
    "wallets:read",
  ].every((p) => org.permissions.includes(p));
  const query = useQuery({
    queryKey: root,
    enabled: canRead,
    retry: false,
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_gas_base",
        { org: org.id },
        { signal },
      ),
  });
  const accounts = useQuery({
    queryKey: [
      session.user.id,
      org.environment,
      org.id,
      permissions,
      "native-base-accounts",
    ],
    enabled: canRead,
    retry: false,
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_gas_base-accounts",
        { org: org.id },
        { signal },
      ),
  });
  const data = !query.error && canRead ? query.data : undefined;
  const choices = !accounts.error
    ? (accounts.data?.accounts.filter(
        (a) => a.source_wallet_state === "connected",
      ) ?? [])
    : [];
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (lock.current || !canApprove) return;
    lock.current = true;
    setBusy(true);
    setError(undefined);
    const form = event.currentTarget,
      fields = new FormData(form),
      action = open;
    try {
      if (fields.get("acknowledge") !== "on")
        throw new Error("Please review and confirm your request.");
      if (action === "policy") {
        const body = {
          expected_revision: data?.policy?.revision ?? 0,
          enabled: fields.get("enabled") === "on",
          daily_limit_wei: parseUnits(
            String(fields.get("daily") ?? "").trim(),
            18,
          ),
          per_operation_limit_wei: parseUnits(
            String(fields.get("per") ?? "").trim(),
            18,
          ),
          daily_quote_requests: Number(fields.get("requests")),
          valid_for_seconds: Number(fields.get("duration")),
        };
        const fingerprint = await pending.fingerprint(
            org.id,
            "native-base-gas-policy",
            {},
            body,
          ),
          key = pending.original(fingerprint) ?? crypto.randomUUID();
        pending.retain(fingerprint, key);
        await nativeCall(
          "post_v1_organizations_org_native_gas_base_policy",
          { org: org.id },
          { body, key },
        );
      } else if (action === "payout") {
        const body = {
          smart_account_id: String(fields.get("account") ?? ""),
          merchant_reference: String(fields.get("reference") ?? "").trim(),
          recipient: String(fields.get("recipient") ?? "").trim(),
          amount_raw: parseUnits(String(fields.get("amount") ?? "").trim(), 6),
          maximum_prefund_wei: parseUnits(
            String(fields.get("maximum") ?? "").trim(),
            18,
          ),
        };
        const fingerprint = await pending.fingerprint(
            org.id,
            "native-base-sponsored-payout",
            {},
            body,
          ),
          key = pending.original(fingerprint) ?? crypto.randomUUID();
        pending.retain(fingerprint, key);
        await nativeCall(
          "post_v1_organizations_org_native_gas_base_payouts",
          { org: org.id },
          { body, key },
        );
      }
      form.reset();
      setOpen(undefined);
    } catch (cause) {
      setError(cause);
    } finally {
      try {
        await cache.invalidateQueries({ queryKey: root });
      } finally {
        lock.current = false;
        setBusy(false);
      }
    }
  }
  async function close(id: string) {
    if (lock.current || !canApprove) return;
    lock.current = true;
    setBusy(true);
    setError(undefined);
    try {
      await nativeCall(
        "post_v1_organizations_org_native_gas_base_requests_id_close",
        { org: org.id, id },
        { body: {} },
      );
    } catch (cause) {
      setError(cause);
    } finally {
      try {
        await cache.invalidateQueries({ queryKey: root });
      } finally {
        lock.current = false;
        setBusy(false);
      }
    }
  }
  if (!canRead) return null;
  return (
    <section className="space-y-4 border-t border-border pt-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h3 className="font-semibold">Base sponsored payouts</h3>
          <p className="mt-1 text-sm text-muted-foreground">
            The smart account holds USDC. Its owner approves each payout; the
            company supplies an approved EntryPoint prefund.
          </p>
        </div>
        {canApprove && (
          <div className="flex gap-2">
            <Button
              variant="outline"
              onClick={() => {
                setError(undefined);
                setOpen("policy");
              }}
            >
              Base gas policy
            </Button>
            {data?.preparation_available &&
              data.policy?.enabled &&
              choices.length > 0 && (
                <Button
                  onClick={() => {
                    setError(undefined);
                    setOpen("payout");
                  }}
                >
                  Prepare sponsored payout
                </Button>
              )}
          </div>
        )}
      </div>
      {!open && <ErrorNotice error={error ?? query.error ?? accounts.error} />}
      {query.isPending && (
        <p role="status" className="text-sm text-muted-foreground">
          Loading sponsorship records...
        </p>
      )}
      {data && !data.preparation_available && (
        <p className="rounded-xl border border-border p-4 text-sm text-muted-foreground">
          Base sponsorship is not connected. Saved policies and requests remain
          available below.
        </p>
      )}
      {data?.policy && (
        <p className="text-sm text-muted-foreground">
          Policy {data.policy.enabled ? "enabled" : "paused"}. Daily prefund:{" "}
          {formatUnits(data.policy.daily_limit_wei, 18)} ETH. Per payout:{" "}
          {formatUnits(data.policy.per_operation_limit_wei, 18)} ETH. Quote
          requests per day: {data.policy.daily_quote_requests}.
        </p>
      )}
      <p className="text-xs text-muted-foreground">
        Prefund limits cover EntryPoint operation gas. Provider invoices and
        other network charges remain separate. Preparing a quote does not sign
        or submit a payout.
      </p>
      {data && data.requests.length === 0 && (
        <p className="rounded-xl border border-dashed border-border p-6 text-center text-sm text-muted-foreground">
          Your sponsorship requests will appear here.
        </p>
      )}
      {data && data.requests.length > 0 && (
        <div className="overflow-x-auto rounded-xl border border-border">
          <table className="w-full text-left text-sm">
            <thead className="bg-muted/40 text-muted-foreground">
              <tr>
                <th className="px-4 py-3">Reference</th>
                <th className="px-4 py-3">USDC</th>
                <th className="px-4 py-3">Status</th>
                <th className="px-4 py-3">Reserved prefund</th>
                <th className="px-4 py-3">Action</th>
              </tr>
            </thead>
            <tbody>
              {data.requests.map((r) => (
                <tr key={r.id} className="border-t border-border">
                  <td className="px-4 py-3">{r.merchant_reference}</td>
                  <td className="px-4 py-3 font-mono">
                    {formatUnits(r.amount_raw, 6)}
                  </td>
                  <td className="px-4 py-3">
                    {r.transfer_state
                      ? r.transfer_state.replaceAll("_", " ")
                      : labels[r.state]}
                  </td>
                  <td className="px-4 py-3 font-mono">
                    {r.actual_entrypoint_cost_wei !== null
                      ? `${formatUnits(r.actual_entrypoint_cost_wei, 18)} ETH charged`
                      : `${formatUnits(r.prefund_held_wei, 18)} ETH reserved`}
                  </td>
                  <td className="px-4 py-3">
                    {r.transfer_id ? (
                      <Button variant="outline" size="sm" asChild>
                        <Link to="/app/$module" params={{ module: "payouts" }}>
                          Review payout
                        </Link>
                      </Button>
                    ) : canApprove &&
                      ["prepared", "provider_unknown"].includes(r.state) ? (
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={busy}
                        onClick={() => void close(r.id)}
                      >
                        Close quote
                      </Button>
                    ) : null}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <Dialog
        open={Boolean(open)}
        onOpenChange={(value) => {
          if (!busy) setOpen(value ? open : undefined);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {open === "policy"
                ? "Base gas policy"
                : "Prepare sponsored payout"}
            </DialogTitle>
            <DialogDescription>
              {open === "policy"
                ? "Choose finite limits within the company allocation. Customer signing authority stays separate."
                : "Review the genuine account, exact USDC amount and company prefund. Approve the saved payout separately with your passkey."}
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          <form className="grid gap-4" onSubmit={(event) => void submit(event)}>
            {open === "policy" ? (
              <>
                <label className="grid gap-2 text-sm">
                  Daily prefund (ETH)
                  <input
                    className="h-10 w-full rounded-xl border border-border bg-background px-3 text-sm"
                    name="daily"
                    inputMode="decimal"
                    required
                    defaultValue={
                      data?.policy
                        ? formatUnits(data.policy.daily_limit_wei, 18)
                        : data?.allocation
                          ? formatUnits(data.allocation.daily_limit_wei, 18)
                          : undefined
                    }
                  />
                </label>
                <label className="grid gap-2 text-sm">
                  Per-payout prefund (ETH)
                  <input
                    className="h-10 w-full rounded-xl border border-border bg-background px-3 text-sm"
                    name="per"
                    inputMode="decimal"
                    required
                    defaultValue={
                      data?.policy
                        ? formatUnits(data.policy.per_operation_limit_wei, 18)
                        : data?.allocation
                          ? formatUnits(
                              data.allocation.per_operation_limit_wei,
                              18,
                            )
                          : undefined
                    }
                  />
                </label>
                <label className="grid gap-2 text-sm">
                  Quote requests per day
                  <input
                    className="h-10 w-full rounded-xl border border-border bg-background px-3 text-sm"
                    name="requests"
                    type="number"
                    min="1"
                    max="10000"
                    required
                    defaultValue={
                      data?.policy?.daily_quote_requests ??
                      data?.allocation?.daily_quote_requests
                    }
                  />
                </label>
                <label className="grid gap-2 text-sm">
                  Policy duration
                  <select
                    name="duration"
                    className="h-10 rounded-md border border-input bg-background px-3"
                    defaultValue="300"
                  >
                    <option value="300">5 minutes</option>
                    <option value="900">15 minutes</option>
                    <option value="3600">1 hour</option>
                  </select>
                </label>
                <label className="flex items-start gap-2 text-sm">
                  <input
                    name="enabled"
                    type="checkbox"
                    disabled={!data?.allocation}
                    defaultChecked={Boolean(
                      data?.allocation && data.policy?.enabled,
                    )}
                  />
                  Enable within the company allocation
                </label>
              </>
            ) : (
              <>
                <label className="grid gap-2 text-sm">
                  Smart account
                  <select
                    name="account"
                    className="h-10 rounded-md border border-input bg-background px-3"
                    required
                    defaultValue=""
                  >
                    <option value="" disabled>
                      Choose a registered account
                    </option>
                    {choices.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.address}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="grid gap-2 text-sm">
                  Reference
                  <input
                    className="h-10 w-full rounded-xl border border-border bg-background px-3 text-sm"
                    name="reference"
                    required
                    maxLength={80}
                  />
                </label>
                <label className="grid gap-2 text-sm">
                  Recipient
                  <input
                    className="h-10 w-full rounded-xl border border-border bg-background px-3 text-sm"
                    name="recipient"
                    required
                    autoComplete="off"
                  />
                </label>
                <label className="grid gap-2 text-sm">
                  Amount (USDC)
                  <input
                    className="h-10 w-full rounded-xl border border-border bg-background px-3 text-sm"
                    name="amount"
                    inputMode="decimal"
                    required
                  />
                </label>
                <label className="grid gap-2 text-sm">
                  Maximum company prefund (ETH)
                  <input
                    className="h-10 w-full rounded-xl border border-border bg-background px-3 text-sm"
                    name="maximum"
                    inputMode="decimal"
                    required
                    defaultValue={
                      data?.allocation
                        ? formatUnits(
                            data.allocation.per_operation_limit_wei,
                            18,
                          )
                        : undefined
                    }
                  />
                </label>
              </>
            )}
            <label className="flex items-start gap-2 text-sm">
              <input name="acknowledge" type="checkbox" required />I approve
              these exact limits and amounts. Customer transfer authorization
              remains required.
            </label>
            <Button disabled={busy} type="submit">
              {busy
                ? "Saving..."
                : open === "policy"
                  ? "Save Base policy"
                  : "Prepare original payout"}
            </Button>
          </form>
        </DialogContent>
      </Dialog>
    </section>
  );
}
