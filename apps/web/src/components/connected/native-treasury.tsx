import { useState, type FormEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus, RefreshCw } from "lucide-react";
import { nativeCall, usdcRaw } from "@/api/native-financial";
import { nativeWalletApi, walletList } from "@/api/native-wallets";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { EmptyState, PageHeader } from "./design-primitives";
import { useSession, ErrorNotice } from "./session";
import { ServiceGuide } from "./service-guide";
import { NativeSweepPolicies } from "./native-sweep-policies";

export function NativeTreasury() {
  const { org, session, pending } = useSession(),
    cache = useQueryClient();
  const root = [
    session.user.id,
    org.environment,
    org.id,
    [...org.permissions].sort().join(","),
    "native-treasury",
  ];
  const [bind, setBind] = useState(false),
    [destination, setDestination] = useState<string>();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>(),
    [notice, setNotice] = useState("");
  const destinations = useQuery({
    queryKey: [...root, "destinations"],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_treasury",
        { org: org.id },
        { signal },
      ),
    retry: false,
  });
  const wallets = useQuery({
    queryKey: [...root, "wallets"],
    enabled: org.permissions.includes("wallets:read"),
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        "wallets",
        walletList,
        undefined,
        undefined,
        signal,
      ),
    retry: false,
  });
  const connected =
    wallets.data?.wallets.filter((w) => w.state === "connected") ?? [];
  const target = destinations.data?.destinations.find(
    (d) => d.id === destination,
  );
  const sources = connected.filter(
    (w) => w.id !== target?.wallet_id && w.network === target?.network,
  );
  const canApprove = org.permissions.includes("payouts:approve");
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget,
      data = new FormData(form);
    const value = (key: string) => String(data.get(key) ?? "").trim();
    setBusy(true);
    setError(undefined);
    setNotice("");
    try {
      if (bind)
        await nativeCall(
          "post_v1_organizations_org_native_treasury",
          { org: org.id },
          { body: { wallet_id: value("wallet"), label: value("label") } },
        );
      else if (target) {
        const body = {
          source_wallet_id: value("source"),
          merchant_reference: value("reference"),
          amount_raw: usdcRaw(value("amount")),
          max_fee_raw: value("fee"),
          ...(data.get("sponsored") === "on"
            ? { fee_sponsorship_requested: true }
            : {}),
          source_token_account: value("source_token") || null,
          destination_token_account: value("destination_token") || null,
        };
        const fp = await pending.fingerprint(
          org.id,
          "treasury-sweep",
          { id: target.id },
          body,
        );
        const key = pending.original(fp) ?? crypto.randomUUID();
        pending.retain(fp, key);
        await nativeCall(
          "post_v1_organizations_org_native_treasury_id_sweep",
          { org: org.id, id: target.id },
          { body, key },
        );
        setNotice(
          "Sweep prepared. Review and authorize its original transfer in Payouts.",
        );
      }
      form.reset();
      setBind(false);
      setDestination(undefined);
      await cache.invalidateQueries({ queryKey: root });
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <PageHeader
        eyebrow="Workspace"
        title="Treasury"
        description="Register business-controlled destinations and prepare customer-authorized USDC sweeps."
        actions={
          <>
            <Button
              variant="outline"
              onClick={() => void destinations.refetch()}
            >
              <RefreshCw size={16} />
              Refresh
            </Button>
            {canApprove && (
              <Button
                onClick={() => {
                  setError(undefined);
                  setBind(true);
                }}
              >
                <Plus size={16} />
                Add destination
              </Button>
            )}
          </>
        }
      />
      <ErrorNotice error={error ?? destinations.error ?? wallets.error} />
      {notice && (
        <p role="status">
          {notice} <a href="/app/payouts">Open payouts</a>
        </p>
      )}
      <section className="panel">
        {destinations.isPending ? (
          <p role="status">Loading destinations...</p>
        ) : !destinations.data?.destinations.length ? (
          <EmptyState
            title="No treasury destination yet"
            description="Connect a separate customer-controlled wallet before registering it as a treasury destination."
            action={<a href="/app/wallets">Open wallets</a>}
          />
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Destination</th>
                  <th>Network</th>
                  <th>Address</th>
                  <th>Control</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {destinations.data.destinations.map((d) => (
                  <tr key={d.id}>
                    <td>{d.label}</td>
                    <td>
                      {d.network === "base_sepolia"
                        ? "Base Sepolia"
                        : "Solana Devnet"}
                    </td>
                    <td className="max-w-64 break-all font-mono text-xs">
                      {d.address}
                    </td>
                    <td>{d.control_state}</td>
                    <td>
                      {canApprove && d.control_state === "connected" && (
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => {
                            setError(undefined);
                            setDestination(d.id);
                          }}
                        >
                          Prepare sweep
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
      <Dialog
        open={bind || !!destination}
        onOpenChange={(open) => {
          if (!open) {
            setBind(false);
            setDestination(undefined);
          }
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {bind ? "Add treasury destination" : "Prepare treasury sweep"}
            </DialogTitle>
            <DialogDescription>
              {bind
                ? "Azums verifies customer control of an existing wallet. No signing authority is granted."
                : "The source and destination must belong to this workspace and use the same network. Creating a sweep does not sign or send it."}
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          {(bind ? !connected.length : !sources.length) ? (
            <EmptyState
              title="A connected wallet is required"
              description={
                bind
                  ? "Connect your customer-controlled wallet first."
                  : "Connect a different source wallet on this destination's network."
              }
              action={<a href="/app/wallets">Open wallets</a>}
            />
          ) : (
            <form className="grid gap-3" onSubmit={(e) => void submit(e)}>
              {bind ? (
                <>
                  <label>
                    Destination wallet
                    <select name="wallet" required>
                      {connected.map((w) => (
                        <option key={w.id} value={w.id}>
                          {w.customer_reference} · {w.network}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Label
                    <input name="label" required maxLength={80} />
                  </label>
                </>
              ) : (
                <>
                  <label>
                    Source wallet
                    <select name="source" required>
                      {sources.map((w) => (
                        <option key={w.id} value={w.id}>
                          {w.customer_reference}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Reference
                    <input name="reference" required maxLength={80} />
                  </label>
                  <label className="flex items-start gap-2">
                    <input type="checkbox" name="sponsored" />
                    Use company gas sponsorship (Solana Devnet only; approved
                    gas policy required).
                  </label>
                  <label>
                    Amount (USDC)
                    <input name="amount" inputMode="decimal" required />
                  </label>
                  <label>
                    Maximum network fee (lamports or wei)
                    <input
                      name="fee"
                      inputMode="numeric"
                      pattern="[1-9][0-9]*"
                      required
                    />
                  </label>
                  {target?.network === "solana_devnet" && (
                    <>
                      <label>
                        Existing source USDC token account
                        <input name="source_token" required />
                      </label>
                      <label>
                        Existing treasury USDC token account
                        <input name="destination_token" required />
                      </label>
                    </>
                  )}
                </>
              )}
              <Button type="submit" disabled={busy}>
                {busy
                  ? "Verifying..."
                  : bind
                    ? "Verify destination"
                    : "Prepare for customer review"}
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
      <ServiceGuide service="treasury" />
      <NativeSweepPolicies
        key={`${session.user.id}:${org.id}:${org.environment}:${org.permissions.join(",")}`}
        wallets={connected}
        destinations={destinations.data?.destinations ?? []}
      />
    </>
  );
}
