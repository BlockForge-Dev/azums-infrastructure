import { useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { nativeCall, type NativeResponse } from "@/api/native-financial";
import { formatUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { ErrorNotice, useSession } from "./session";

type Kind = "checkout" | "transfer" | "deposit" | "cross_chain";
type Receipt =
  NativeResponse<"get_v1_organizations_org_native_outcomes_receipts_id">["receipt"];
function download(receipt: Receipt) {
  const url = URL.createObjectURL(
    new Blob([JSON.stringify(receipt, null, 2)], { type: "application/json" }),
  );
  const link = document.createElement("a");
  link.href = url;
  link.download = `azums-outcome-${receipt.document.receipt_id}.json`;
  link.click();
  URL.revokeObjectURL(url);
}
export function NativeOutcomeAction({ kind, id }: { kind: Kind; id: string }) {
  const { org } = useSession();
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button variant="outline" size="sm" onClick={() => setOpen(true)}>
        Review outcome
      </Button>
      {open && (
        <OutcomeDialog
          key={`${org.id}:${kind}:${id}`}
          kind={kind}
          id={id}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}
function OutcomeDialog({
  kind,
  id,
  onClose,
}: {
  kind: Kind;
  id: string;
  onClose: () => void;
}) {
  const { org, pending, session } = useSession();
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>(),
    [receipt, setReceipt] = useState<Receipt>();
  const running = useRef(false);
  const [assertionKind, setAssertionKind] = useState<
      "business_fulfillment" | "customer_ledger_credit"
    >("business_fulfillment"),
    [reference, setReference] = useState(""),
    [statement, setStatement] = useState(""),
    [supersedes, setSupersedes] = useState("");
  const query = useQuery({
    queryKey: [
      session.user.id,
      org.id,
      org.environment,
      [...org.permissions].sort().join(","),
      "native-outcome",
      kind,
      id,
    ],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_outcomes_kind_id",
        { org: org.id, kind, id },
        { signal },
      ),
    retry: false,
  });
  const source = query.data?.source;
  async function run(action: "issue" | "assertion") {
    if (!source || running.current) return;
    running.current = true;
    setBusy(true);
    setError(undefined);
    try {
      const body =
        action === "issue"
          ? { expected_source_sha256: source.source_sha256 }
          : {
              expected_source_sha256: source.source_sha256,
              kind: assertionKind,
              reference: reference.trim(),
              statement: statement.trim(),
              supersedes: supersedes || null,
            };
      const fingerprint = await pending.fingerprint(
        org.id,
        `native-outcome-${action}`,
        body,
        { kind, id },
      );
      const key = pending.original(fingerprint) ?? crypto.randomUUID();
      pending.retain(fingerprint, key);
      if (action === "issue") {
        const response = await nativeCall(
          "post_v1_organizations_org_native_outcomes_kind_id_issue",
          { org: org.id, kind, id },
          { key, body: { expected_source_sha256: source.source_sha256 } },
        );
        setReceipt(response.receipt);
      } else {
        await nativeCall(
          "post_v1_organizations_org_native_outcomes_kind_id_assertions",
          { org: org.id, kind, id },
          {
            key,
            body: {
              expected_source_sha256: source.source_sha256,
              kind: assertionKind,
              reference: reference.trim(),
              statement: statement.trim(),
              supersedes: supersedes || null,
            },
          },
        );
        setReference("");
        setStatement("");
        setSupersedes("");
      }
    } catch (e) {
      setError(e);
    } finally {
      await query.refetch();
      running.current = false;
      setBusy(false);
    }
  }
  const corrections =
    source?.assertions.filter(
      (a) =>
        a.kind === assertionKind &&
        !source.assertions.some((b) => b.supersedes === a.id),
    ) ?? [];
  return (
    <Dialog
      open
      onOpenChange={(v) => {
        if (!v && !busy) onClose();
      }}
    >
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>Review outcome</DialogTitle>
          <DialogDescription>
            A signed receipt preserves this evidence at a point in time.
            Business assertions remain attributed to their author.
          </DialogDescription>
        </DialogHeader>
        <ErrorNotice error={error ?? query.error} />
        {query.isPending ? (
          <p role="status">Loading evidence...</p>
        ) : (
          source && (
            <>
              <dl className="grid grid-cols-2 gap-3 text-sm">
                <dt>Network outcome</dt>
                <dd>{source.facts.status.replaceAll("_", " ")}</dd>
                <dt>
                  {kind === "cross_chain"
                    ? "Minimum destination amount"
                    : "Expected amount"}
                </dt>
                <dd>
                  {source.facts.expected_raw === null
                    ? "No payment obligation"
                    : `${formatUnits(source.facts.expected_raw, source.facts.decimals)} ${source.facts.asset}`}
                </dd>
                <dt>Observed amount</dt>
                <dd>
                  {source.facts.observed_raw === null
                    ? "Not established"
                    : `${formatUnits(source.facts.observed_raw, source.facts.decimals)} ${source.facts.asset}`}
                </dd>
              </dl>
              <p className="detail-note">
                Network facts use the retained provider observations. An Azums
                signature does not independently certify network finality,
                customer ledger credit or business fulfillment.
              </p>
              {org.permissions.includes("outcomes:write") && (
                <Button disabled={busy} onClick={() => void run("issue")}>
                  {busy ? "Saving..." : "Create signed snapshot"}
                </Button>
              )}
              {receipt && (
                <div className="rounded-lg border p-4">
                  <p>
                    Signed snapshot saved. This receipt remains a record of the
                    evidence when it was issued.
                  </p>
                  <Button variant="outline" onClick={() => download(receipt)}>
                    Download receipt
                  </Button>
                </div>
              )}
              <section className="space-y-3">
                <h3>Business assertions</h3>
                {source.assertions.length === 0 ? (
                  <p>No business assertions recorded.</p>
                ) : (
                  source.assertions.map((a) => (
                    <article key={a.id} className="rounded-lg border p-3">
                      <strong>{a.kind.replaceAll("_", " ")}</strong>
                      <p>{a.statement}</p>
                      <p className="text-sm text-muted-foreground">
                        Reference: {a.reference} · Recorded{" "}
                        {new Date(a.recorded_at_epoch * 1000).toLocaleString()}
                        {a.supersedes
                          ? " · Correction of an earlier assertion"
                          : ""}
                        {source.assertions.some((b) => b.supersedes === a.id)
                          ? " · Superseded"
                          : ""}
                      </p>
                    </article>
                  ))
                )}
              </section>
              {org.permissions.includes("outcomes:write") && (
                <form
                  className="space-y-3"
                  onSubmit={(e) => {
                    e.preventDefault();
                    void run("assertion");
                  }}
                >
                  <h3>Record a business assertion</h3>
                  <p className="detail-note">
                    Use this for an action your business reports outside Azums.
                    It creates no ledger posting or independently verified
                    fulfillment.
                  </p>
                  <label className="block">
                    Assertion
                    <select
                      className="connected-input"
                      value={assertionKind}
                      disabled={busy}
                      onChange={(e) => {
                        setAssertionKind(
                          e.target.value as typeof assertionKind,
                        );
                        setSupersedes("");
                      }}
                    >
                      <option value="business_fulfillment">
                        Business fulfillment
                      </option>
                      <option value="customer_ledger_credit">
                        Customer ledger credit
                      </option>
                    </select>
                  </label>
                  <label className="block">
                    Record type
                    <select
                      className="connected-input"
                      value={supersedes}
                      disabled={busy}
                      onChange={(e) => setSupersedes(e.target.value)}
                    >
                      <option value="">New assertion</option>
                      {corrections.map((a) => (
                        <option key={a.id} value={a.id}>
                          Correct: {a.reference}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="block">
                    Business reference
                    <input
                      className="connected-input"
                      required
                      maxLength={160}
                      value={reference}
                      disabled={busy}
                      onChange={(e) => setReference(e.target.value)}
                    />
                  </label>
                  <label className="block">
                    Statement
                    <textarea
                      className="connected-input"
                      required
                      maxLength={2000}
                      value={statement}
                      disabled={busy}
                      onChange={(e) => setStatement(e.target.value)}
                    />
                  </label>
                  <Button type="submit" disabled={busy}>
                    {busy ? "Saving..." : "Save assertion"}
                  </Button>
                </form>
              )}
            </>
          )
        )}
      </DialogContent>
    </Dialog>
  );
}
export function NativeSignedReceipts() {
  const { session, org } = useSession();
  const [error, setError] = useState<unknown>(),
    [busy, setBusy] = useState(false);
  const running = useRef(false);
  const query = useQuery({
    queryKey: [
      session.user.id,
      org.id,
      org.environment,
      [...org.permissions].sort().join(","),
      "native-signed-receipts",
    ],
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_outcomes",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 15000,
  });
  async function get(id: string) {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setError(undefined);
    try {
      const value = await nativeCall(
        "get_v1_organizations_org_native_outcomes_receipts_id",
        { org: org.id, id },
      );
      download(value.receipt);
    } catch (e) {
      setError(e);
    } finally {
      running.current = false;
      setBusy(false);
    }
  }
  return (
    <section className="panel">
      <div className="panel-heading">
        <div>
          <h2>Signed snapshots</h2>
          <p>
            Saved evidence and attributed business assertions. Downloaded
            receipts require an independently trusted Azums issuer key for
            verification.
          </p>
        </div>
        <Button variant="outline" onClick={() => void query.refetch()}>
          Refresh receipts
        </Button>
      </div>
      <ErrorNotice error={error ?? query.error} />
      {query.isPending ? (
        <p role="status">Loading receipts...</p>
      ) : !query.data?.receipts.length ? (
        <p>No signed snapshots recorded.</p>
      ) : (
        <div className="table-scroll">
          <table className="data-table">
            <thead>
              <tr>
                <th>Issued</th>
                <th>Source</th>
                <th>Receipt</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {query.data.receipts.map((r) => (
                <tr key={r.id}>
                  <td>{new Date(r.created_at).toLocaleString()}</td>
                  <td>{r.source_kind}</td>
                  <td className="font-mono text-xs">{r.id}</td>
                  <td>
                    <Button
                      variant="outline"
                      disabled={busy}
                      onClick={() => void get(r.id)}
                    >
                      Download
                    </Button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
