import { useRef, useState, type FormEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus, RefreshCw, ShieldCheck } from "lucide-react";
import { nativeCall, type NativeResponse } from "@/api/native-financial";
import { nativeWalletApi, walletList } from "@/api/native-wallets";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { PageHeader, MetricCard, EmptyState } from "./design-primitives";
import { ErrorNotice, useSession } from "./session";
import { ServiceGuide } from "./service-guide";
type Case =
  NativeResponse<"get_v1_organizations_org_native_compliance">["cases"][number];
export function NativeCompliance() {
  const { org, session, pending } = useSession(),
    cache = useQueryClient(),
    lock = useRef(false);
  const root = [
    session.user.id,
    org.environment,
    org.id,
    [...org.permissions].sort().join(","),
    "native-compliance",
  ];
  const canReview =
    org.permissions.includes("payouts:approve") &&
    org.permissions.includes("outcomes:write");
  const [open, setOpen] = useState(false),
    [review, setReview] = useState<Case>(),
    [error, setError] = useState<unknown>(),
    [busy, setBusy] = useState(false);
  const value = useQuery({
    queryKey: root,
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_compliance",
        { org: org.id },
        { signal },
      ),
    retry: false,
  });
  const wallets = useQuery({
    queryKey: [...root, "wallets"],
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        "wallets",
        walletList,
        undefined,
        undefined,
        signal,
      ),
    enabled: canReview,
    retry: false,
  });
  const connected =
    wallets.data?.wallets.filter((w) => w.state === "connected") ?? [];
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    setError(undefined);
    const form = e.currentTarget,
      data = new FormData(form),
      reason = String(data.get("reason") ?? "").trim();
    try {
      if (data.get("acknowledge") !== "on")
        throw new Error("Please review and confirm this decision.");
      const params = { org: org.id, ...(review ? { id: review.id } : {}) };
      const body = review
        ? {
            expected_revision: review.revision,
            disposition: "released" as const,
            reason,
          }
        : {
            wallet_id: String(data.get("wallet")),
            recipient: String(data.get("recipient") ?? "").trim() || null,
            reason,
          };
      const fingerprint = await pending.fingerprint(
        org.id,
        review ? "review-native-compliance" : "hold-native-compliance",
        params,
        body,
      );
      const key = pending.original(fingerprint) ?? crypto.randomUUID();
      pending.retain(fingerprint, key);
      if (review)
        await nativeCall(
          "post_v1_organizations_org_native_compliance_id_reviews",
          params,
          {
            body: {
              expected_revision: review.revision,
              disposition: "released",
              reason,
            },
            key,
          },
        );
      else
        await nativeCall(
          "post_v1_organizations_org_native_compliance",
          params,
          {
            body: {
              wallet_id: String(data.get("wallet")),
              recipient: String(data.get("recipient") ?? "").trim() || null,
              reason,
            },
            key,
          },
        );
      form.reset();
      setOpen(false);
      setReview(undefined);
      await cache.invalidateQueries({ queryKey: root });
    } catch (e) {
      setError(e);
      try {
        await cache.invalidateQueries({ queryKey: root });
      } catch {
        /* Preserve the original failure. */
      }
    } finally {
      lock.current = false;
      setBusy(false);
    }
  }
  const held = value.data?.cases.filter((c) => c.disposition === "held").length;
  return (
    <>
      <PageHeader
        eyebrow="CONTROLS"
        title="Compliance"
        description="Review financial activity and manage wallet or recipient holds."
        actions={
          <>
            <Button variant="outline" onClick={() => void value.refetch()}>
              <RefreshCw className="size-4" />
              Refresh
            </Button>
            {canReview && (
              <Button
                onClick={() => {
                  setReview(undefined);
                  setError(undefined);
                  setOpen(true);
                }}
              >
                <Plus className="size-4" />
                Place review hold
              </Button>
            )}
          </>
        }
      />
      <ErrorNotice error={error ?? value.error ?? wallets.error} />
      <div className="grid gap-4 md:grid-cols-3">
        <MetricCard
          icon={<ShieldCheck />}
          label="Active review holds"
          value={held === undefined ? "—" : String(held)}
          footnote="Across listed wallet and recipient cases"
        />
        <MetricCard
          icon={<ShieldCheck />}
          label="Review cases"
          value={value.data ? String(value.data.cases.length) : "—"}
          footnote="Latest 100 cases, active holds first"
        />
        <MetricCard
          icon={<ShieldCheck />}
          label="External financial screening"
          value="Not connected"
          footnote="Manual review does not provide sanctions clearance"
        />
      </div>
      <section className="panel">
        <h2>Review cases</h2>
        <p className="mb-4 text-sm text-muted-foreground">
          An active hold stops new transfer admission, signing and submission.
          Existing transaction monitoring and records remain available. AnChain
          address intelligence currently has no accepted financial screening
          coverage on these test networks.
        </p>
        {value.isPending ? (
          <p role="status">Loading review cases…</p>
        ) : value.data && !value.data.cases.length ? (
          <EmptyState
            title="No review cases"
            description="Financial review cases appear here when an authorized reviewer places a hold."
          />
        ) : (
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Wallet</th>
                  <th>Recipient</th>
                  <th>Reason</th>
                  <th>Status</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {value.data?.cases.map((c) => (
                  <tr key={c.id}>
                    <td className="break-all">{c.wallet_id}</td>
                    <td className="break-all">
                      {c.recipient ?? "All recipients"}
                    </td>
                    <td>{c.reason}</td>
                    <td>
                      {c.disposition === "held"
                        ? "Under review"
                        : "Manual hold released"}
                    </td>
                    <td>
                      <Button
                        variant="outline"
                        onClick={() => {
                          setReview(c);
                          setError(undefined);
                          setOpen(true);
                        }}
                      >
                        Review
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {review ? "Review original hold" : "Place review hold"}
            </DialogTitle>
            <DialogDescription>
              Manual decisions remain separate from external screening. A
              release cannot confirm a payment or authorize another signing
              attempt.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error} />
          {review && (
            <div>
              <p>{review.reason}</p>
              {review.history.map((r) => (
                <p key={r.id}>
                  {r.disposition === "released"
                    ? "Released"
                    : "Hold maintained"}
                  : {r.reason} · {new Date(r.reviewed_at).toLocaleString()}
                </p>
              ))}
            </div>
          )}
          {canReview && (!review || review.disposition === "held") && (
            <form onSubmit={(e) => void submit(e)} className="grid gap-3">
              {!review && (
                <>
                  <label>
                    Wallet
                    <select name="wallet" required className="form-control">
                      <option value="">Select a connected wallet</option>
                      {connected.map((w) => (
                        <option key={w.id} value={w.id}>
                          {w.address} · {w.network.replaceAll("_", " ")}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Recipient (optional)
                    <input
                      name="recipient"
                      className="form-control"
                      placeholder="Leave empty to hold all outgoing transfers"
                    />
                  </label>
                </>
              )}
              {review && (
                <label>
                  Decision
                  <select name="disposition" className="form-control">
                    <option value="released">Release this manual hold</option>
                  </select>
                </label>
              )}
              <label>
                Review reason
                <textarea
                  name="reason"
                  minLength={16}
                  maxLength={1000}
                  required
                  className="form-control"
                />
              </label>
              <label className="flex gap-2">
                <input name="acknowledge" type="checkbox" required />I have
                reviewed this scope. This decision does not provide external
                financial or sanctions clearance.
              </label>
              <Button
                type="submit"
                disabled={busy || (!review && !connected.length)}
              >
                Save reviewed decision
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
      <ServiceGuide service="compliance" />
    </>
  );
}
