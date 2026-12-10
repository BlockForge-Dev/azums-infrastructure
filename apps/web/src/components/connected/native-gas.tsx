import { useRef, useState, type FormEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Fuel, RefreshCw } from "lucide-react";
import { nativeCall } from "@/api/native-financial";
import { formatUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { EmptyState, MetricCard, PageHeader } from "./design-primitives";
import { NativeBaseAccounts } from "./native-base-accounts";
import { NativeBaseSponsorship } from "./native-base-sponsorship";
import { useSession, ErrorNotice } from "./session";

export function NativeGas() {
  const { org, session, pending } = useSession(),
    cache = useQueryClient(),
    lock = useRef(false);
  const [open, setOpen] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const [baseOpen, setBaseOpen] = useState(false);
  const root = [
    session.user.id,
    org.environment,
    org.id,
    [...org.permissions].sort().join(","),
    "native-gas",
  ];
  const gas = useQuery({
    queryKey: root,
    enabled: org.permissions.includes("payouts:read"),
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_gas",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 30000,
  });
  const policy = gas.data?.policy,
    allocation = gas.data?.allocation;
  const held =
    gas.data?.reservations.filter((r) => r.state === "reserved") ?? [];
  const reserved = held
    .reduce((n, r) => n + BigInt(r.maximum_lamports), 0n)
    .toString();
  const canReview =
    org.permissions.includes("payouts:approve") &&
    org.permissions.includes("payouts:write");
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    setError(undefined);
    const form = e.currentTarget,
      data = new FormData(form);
    try {
      if (data.get("acknowledge") !== "on")
        throw new Error("Please confirm your gas policy.");
      const body = {
        expected_revision: policy?.revision ?? 0,
        enabled: data.get("enabled") === "on",
        daily_limit_lamports: String(data.get("daily") ?? "").trim(),
        per_transfer_limit_lamports: String(data.get("per") ?? "").trim(),
        valid_for_seconds: Number(data.get("duration")),
      };
      const fingerprint = await pending.fingerprint(
        org.id,
        "native-gas-policy",
        {},
        body,
      );
      const key = pending.original(fingerprint) ?? crypto.randomUUID();
      pending.retain(fingerprint, key);
      await nativeCall(
        "post_v1_organizations_org_native_gas_policy",
        { org: org.id },
        { body, key },
      );
      form.reset();
      setOpen(false);
      await cache.invalidateQueries({ queryKey: root });
    } catch (e) {
      setError(e);
    } finally {
      lock.current = false;
      setBusy(false);
    }
  }
  return (
    <div className="space-y-6">
      <PageHeader
        eyebrow="GAS SPONSORSHIP"
        title="Gas sponsorship"
        description="Review your fee allowance and track reserved network costs."
        actions={
          <>
            <Button variant="outline" onClick={() => setBaseOpen(true)}>
              Base accounts
            </Button>
            <Button variant="outline" onClick={() => void gas.refetch()}>
              <RefreshCw size={16} />
              Refresh
            </Button>
            <Button
              disabled={!canReview || !gas.data}
              onClick={() => setOpen(true)}
            >
              <Fuel size={16} />
              Review policy
            </Button>
          </>
        }
      />
      <ErrorNotice error={error ?? gas.error} />
      <div className="grid gap-4 sm:grid-cols-3">
        <MetricCard
          icon={<Fuel size={16} />}
          footnote="Solana Devnet"
          label="Company allowance"
          value={
            allocation
              ? `${formatUnits(allocation.daily_limit_lamports, 9)} SOL`
              : "Not configured"
          }
        />
        <MetricCard
          icon={<Fuel size={16} />}
          footnote="Solana Devnet"
          label="Reserved fees (shown transfers)"
          value={gas.data ? `${formatUnits(reserved, 9)} SOL` : "—"}
        />
        <MetricCard
          icon={<Fuel size={16} />}
          footnote="Solana Devnet"
          label="Policy"
          value={
            gas.data
              ? policy?.enabled && Date.parse(policy.expires_at) > Date.now()
                ? "Enabled"
                : "Paused"
              : "?"
          }
        />
      </div>
      <section className="card-surface p-6 space-y-3">
        <h2 className="text-lg font-semibold">Solana Devnet</h2>
        <p className="text-sm text-muted-foreground">
          Each transfer still requires your customer signature. Company fees are
          reserved before approval and stay reserved while an outcome is
          uncertain. Network fees are not automatically charged to your
          subscription.
        </p>
        {allocation && (
          <p className="text-sm">
            Allocation expires{" "}
            {new Date(allocation.expires_at_epoch * 1000).toLocaleString()}.
          </p>
        )}
        <p className="text-sm text-muted-foreground">
          Base paymaster:{" "}
          {gas.data?.base_paymaster_connected
            ? "configured for review"
            : "not connected"}
          .
        </p>
      </section>
      {gas.isPending && <p role="status">Loading fee reservations…</p>}
      {gas.data &&
        (gas.data.reservations.length ? (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Transfer</th>
                  <th>Reserved</th>
                  <th>Actual</th>
                  <th>Status</th>
                </tr>
              </thead>
              <tbody>
                {gas.data.reservations.map((r) => (
                  <tr key={r.transfer_id}>
                    <td>
                      <a href="/app/payouts">{r.transfer_id}</a>
                    </td>
                    <td>{formatUnits(r.maximum_lamports, 9)} SOL</td>
                    <td>
                      {r.actual_lamports === null
                        ? "Pending"
                        : `${formatUnits(r.actual_lamports, 9)} SOL`}
                    </td>
                    <td>{r.state}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="text-xs text-muted-foreground p-3">
              Most recent {gas.data.limit} reservations.
            </p>
          </div>
        ) : (
          <EmptyState
            title="No sponsored transfers yet"
            description="An approved company allocation and your fee policy are required before preparing a sponsored payout."
          />
        ))}
      <Dialog open={baseOpen} onOpenChange={setBaseOpen}>
        <DialogContent className="max-h-[90vh] max-w-5xl overflow-y-auto">
          <DialogHeader>
            <DialogTitle>Base smart accounts</DialogTitle>
            <DialogDescription>
              Review account ownership observations and last observed balances.
            </DialogDescription>
          </DialogHeader>
          {baseOpen && <NativeBaseAccounts key={org.id} />}
          {baseOpen && (
            <NativeBaseSponsorship
              key={`${session.user.id}:${org.environment}:${org.id}`}
            />
          )}
        </DialogContent>
      </Dialog>
      <Dialog
        open={open}
        onOpenChange={(value) => {
          if (!busy) setOpen(value);
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Gas policy</DialogTitle>
            <DialogDescription>
              Choose limits within your current company allocation. Pausing
              preserves existing financial records and reserved liabilities.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          <form className="grid gap-4" onSubmit={(e) => void submit(e)}>
            <label className="grid gap-2">
              Daily budget (lamports)
              <input
                name="daily"
                required
                pattern="[1-9][0-9]*"
                inputMode="numeric"
                defaultValue={
                  policy?.daily_limit_lamports ??
                  allocation?.daily_limit_lamports
                }
              />
            </label>
            <label className="grid gap-2">
              Per-transfer budget (lamports)
              <input
                name="per"
                required
                pattern="[1-9][0-9]*"
                inputMode="numeric"
                defaultValue={
                  policy?.per_transfer_limit_lamports ??
                  allocation?.per_transfer_limit_lamports
                }
              />
            </label>
            <label className="grid gap-2">
              Policy duration
              <select name="duration" defaultValue="300">
                <option value="300">5 minutes</option>
                <option value="900">15 minutes</option>
                <option value="3600">1 hour</option>
              </select>
            </label>
            <label className="flex items-start gap-2">
              <input
                type="checkbox"
                name="enabled"
                disabled={!allocation}
                defaultChecked={Boolean(allocation && policy?.enabled)}
              />
              Enable sponsorship within the approved allocation
            </label>
            <label className="flex items-start gap-2">
              <input type="checkbox" name="acknowledge" required />I approve
              these limits. Customer transfer authorization remains required.
            </label>
            <Button type="submit" disabled={busy}>
              {busy ? "Saving…" : "Save policy"}
            </Button>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}
