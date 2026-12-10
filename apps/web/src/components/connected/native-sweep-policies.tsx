import { useRef, useState, type FormEvent } from "react";
import { useQuery } from "@tanstack/react-query";
import { nativeCall, type NativeResponse } from "@/api/native-financial";
import { formatUnits, parseUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { ErrorNotice, useSession } from "./session";
type Value =
  NativeResponse<"get_v1_organizations_org_native_treasury_policies">;
type Configuration = Value["policies"][number]["configuration"];
type Destination =
  NativeResponse<"get_v1_organizations_org_native_treasury">["destinations"][number];
type Wallet = { id: string; network: string; customer_reference: string };
export function NativeSweepPolicies({
  wallets,
  destinations,
}: {
  wallets: Wallet[];
  destinations: Destination[];
}) {
  const { session, org, pending } = useSession();
  const [open, setOpen] = useState(false),
    [source, setSource] = useState(""),
    [destination, setDestination] = useState(""),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>(),
    [notice, setNotice] = useState("");
  const running = useRef(false);
  const query = useQuery({
    queryKey: [
      session.user.id,
      org.id,
      org.environment,
      [...org.permissions].sort().join(","),
      "native-sweep-policies",
    ],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_treasury_policies",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 15000,
  });
  const target = destinations.find((d) => d.id === destination);
  const sources = wallets.filter(
    (w) => w.id !== target?.wallet_id && w.network === target?.network,
  );
  const revision =
    query.data?.policies.find((p) => p.source_wallet_id === source)?.revision ??
    0;
  const canApprove =
    org.permissions.includes("payouts:approve") &&
    org.permissions.includes("payouts:write");
  async function perform(fn: () => Promise<void>) {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setError(undefined);
    setNotice("");
    try {
      await fn();
    } catch (e) {
      setError(e);
    } finally {
      await query.refetch();
      running.current = false;
      setBusy(false);
    }
  }
  async function save(body: Configuration) {
    const fp = await pending.fingerprint(
      org.id,
      "native-sweep-policy",
      {},
      body,
    );
    const key = pending.original(fp) ?? crypto.randomUUID();
    pending.retain(fp, key);
    await nativeCall(
      "post_v1_organizations_org_native_treasury_policies",
      { org: org.id },
      { key, body },
    );
    setOpen(false);
    setNotice(
      body.enabled
        ? "Sweep policy saved. Eligible balances can now produce proposals for your review."
        : "Future sweep proposals are paused. Prepared transfers keep their existing approval requirements.",
    );
  }
  function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const value = (name: string) => String(f.get(name) ?? "").trim();
    const body: Configuration = {
      source_wallet_id: source,
      destination_id: destination,
      expected_revision: revision,
      enabled: true,
      threshold_raw: parseUnits(value("threshold"), 6),
      retain_raw: parseUnits(value("retain"), 6),
      max_amount_raw: parseUnits(value("maximum"), 6),
      max_fee_raw: value("fee"),
      interval_seconds: Number(value("interval")),
      valid_for_seconds: Number(value("valid")),
      source_token_account: value("source_token") || null,
      destination_token_account: value("destination_token") || null,
      ...(f.get("sponsored") === "on"
        ? { fee_sponsorship_requested: true }
        : {}),
    };
    void perform(() => save(body));
  }
  return (
    <section className="panel">
      <div className="panel-heading">
        <div>
          <h2>Sweep policies</h2>
          <p>
            Prepare unsigned sweep proposals automatically. Every transfer still
            requires your wallet approval.
          </p>
        </div>
        {canApprove && (
          <Button variant="outline" onClick={() => setOpen(true)}>
            Add policy
          </Button>
        )}
      </div>
      <ErrorNotice error={error ?? query.error} />
      {notice && (
        <p role="status">
          {notice} <a href="/app/payouts">Review transfers</a>
        </p>
      )}
      {query.isPending ? (
        <p role="status">Loading sweep policies...</p>
      ) : !query.data?.policies.length ? (
        <p>No sweep policies configured.</p>
      ) : (
        <div className="table-scroll">
          <table className="data-table">
            <thead>
              <tr>
                <th>Source wallet</th>
                <th>Trigger balance</th>
                <th>Retain</th>
                <th>Maximum sweep</th>
                <th>Window ends</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {query.data.policies.map((p) => (
                <tr key={p.id}>
                  <td>
                    {wallets.find((w) => w.id === p.source_wallet_id)
                      ?.customer_reference ?? "Wallet"}
                    <span className="block text-xs">
                      {p.enabled ? "Proposals enabled" : "Paused"}
                    </span>
                  </td>
                  <td>{formatUnits(p.configuration.threshold_raw, 6)} USDC</td>
                  <td>{formatUnits(p.configuration.retain_raw, 6)} USDC</td>
                  <td>{formatUnits(p.configuration.max_amount_raw, 6)} USDC</td>
                  <td>{new Date(p.expires_at).toLocaleString()}</td>
                  <td>
                    {canApprove && (
                      <Button
                        variant="outline"
                        disabled={busy}
                        onClick={() =>
                          void perform(() =>
                            save({
                              ...p.configuration,
                              expected_revision: p.revision,
                              enabled: !p.enabled,
                            }),
                          )
                        }
                      >
                        {p.enabled ? "Pause" : "Enable"}
                      </Button>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <h3 className="mt-6">Sweep proposals</h3>
      {!query.data?.proposals.length ? (
        <p>No eligible sweep proposals yet.</p>
      ) : (
        <div className="table-scroll">
          <table className="data-table">
            <thead>
              <tr>
                <th>Created</th>
                <th>Amount</th>
                <th>State</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {query.data.proposals.map((p) => (
                <tr key={p.id}>
                  <td>{new Date(p.created_at).toLocaleString()}</td>
                  <td>{formatUnits(p.amount_raw, 6)} USDC</td>
                  <td>{p.state}</td>
                  <td>
                    {p.transfer_id ? (
                      <a href="/app/payouts">Review original transfer</a>
                    ) : (
                      canApprove &&
                      p.state === "pending" &&
                      p.policy_current && (
                        <Button
                          variant="outline"
                          disabled={busy}
                          onClick={() =>
                            void perform(async () => {
                              await nativeCall(
                                "post_v1_organizations_org_native_treasury_proposals_id_prepare",
                                { org: org.id, id: p.id },
                                {
                                  body: {
                                    expected_review_sha256: p.review_sha256,
                                  },
                                },
                              );
                              setNotice(
                                "Sweep prepared. Review its original transfer and approve it with your wallet.",
                              );
                            })
                          }
                        >
                          Review and prepare
                        </Button>
                      )
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Automatic sweep proposals</DialogTitle>
            <DialogDescription>
              Choose controlled wallets, an exact retained balance and limits.
              This policy grants no automatic signing or fund movement.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          <ErrorNotice error={error} />
          <form
            className="grid gap-3"
            onSubmit={(e) => {
              try {
                submit(e);
              } catch (error) {
                setError(error);
              }
            }}
          >
            <label>
              Destination
              <select
                value={destination}
                onChange={(e) => {
                  setDestination(e.target.value);
                  setSource("");
                }}
                required
                disabled={busy}
              >
                <option value="">Choose destination</option>
                {destinations.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.label} · {d.network}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Source wallet
              <select
                value={source}
                onChange={(e) => setSource(e.target.value)}
                required
                disabled={busy}
              >
                <option value="">Choose source wallet</option>
                {sources.map((w) => (
                  <option key={w.id} value={w.id}>
                    {w.customer_reference}
                  </option>
                ))}
              </select>
            </label>
            <label>
              Trigger balance (USDC)
              <input
                name="threshold"
                required
                inputMode="decimal"
                disabled={busy}
              />
            </label>
            <label>
              Retain in source wallet (USDC)
              <input
                name="retain"
                required
                inputMode="decimal"
                disabled={busy}
              />
            </label>
            <label>
              Maximum per sweep (USDC)
              <input
                name="maximum"
                required
                inputMode="decimal"
                disabled={busy}
              />
            </label>
            <label>
              Maximum network fee (
              {target?.network === "solana_devnet" ? "lamports" : "wei"})
              <input
                name="fee"
                required
                pattern="[1-9][0-9]*"
                inputMode="numeric"
                disabled={busy}
              />
            </label>
            <label>
              Check interval
              <select name="interval" disabled={busy}>
                <option value="300">5 minutes</option>
                <option value="900">15 minutes</option>
                <option value="3600">1 hour</option>
              </select>
            </label>
            <label>
              Policy validity
              <select name="valid" disabled={busy}>
                <option value="600">10 minutes</option>
                <option value="3600">1 hour</option>
                <option value="86400">24 hours</option>
              </select>
            </label>
            {target?.network === "solana_devnet" && (
              <>
                <label>
                  Existing source USDC token account
                  <input name="source_token" required disabled={busy} />
                </label>
                <label>
                  Existing destination USDC token account
                  <input name="destination_token" required disabled={busy} />
                </label>
              </>
            )}
            {target?.network === "solana_devnet" && (
              <label className="flex items-start gap-2 text-sm">
                <input type="checkbox" name="sponsored" />
                Request company gas sponsorship for proposals. Customer approval
                is still required.
              </label>
            )}
            <Button disabled={busy || !source || !target} type="submit">
              {busy ? "Saving..." : "Save sweep policy"}
            </Button>
          </form>
        </DialogContent>
      </Dialog>
    </section>
  );
}
