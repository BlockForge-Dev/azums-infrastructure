import { useState, type FormEvent } from "react";
import { useQuery } from "@tanstack/react-query";
import { nativeCall, usdcRaw } from "@/api/native-financial";
import { nativeWalletApi, walletList } from "@/api/native-wallets";
import { formatUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import { EmptyState, PanelHeading } from "./design-primitives";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { ErrorNotice, useSession } from "./session";

type Item = {
  fee_sponsorship_requested: boolean;
  wallet_id: string;
  merchant_reference: string;
  recipient: string;
  amount: string;
  max_fee_raw: string;
  source_token_account: string;
  destination_token_account: string;
};
const emptyItem = (): Item => ({
  fee_sponsorship_requested: false,
  wallet_id: "",
  merchant_reference: "",
  recipient: "",
  amount: "",
  max_fee_raw: "",
  source_token_account: "",
  destination_token_account: "",
});
export function NativeBatches() {
  const { org, session, pending } = useSession();
  const root = [session.user.id, org.environment, org.id, "native-batches"];
  const [open, setOpen] = useState(false),
    [items, setItems] = useState<Item[]>([emptyItem()]),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const batches = useQuery({
    queryKey: root,
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_batches",
        { org: org.id },
        { signal },
      ),
    retry: false,
    refetchInterval: 15000,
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
  const canWrite = org.permissions.includes("payouts:write");
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    setBusy(true);
    setError(undefined);
    try {
      const body = {
        items: items.map((i) => ({
          wallet_id: i.wallet_id,
          ...(i.fee_sponsorship_requested
            ? { fee_sponsorship_requested: true }
            : {}),
          merchant_reference: i.merchant_reference.trim(),
          recipient: i.recipient.trim(),
          amount_raw: usdcRaw(i.amount),
          max_fee_raw: i.max_fee_raw.trim(),
          source_token_account: i.source_token_account.trim() || null,
          destination_token_account: i.destination_token_account.trim() || null,
        })),
      };
      const fp = await pending.fingerprint(org.id, "native-batch", {}, body),
        key = pending.original(fp) ?? crypto.randomUUID();
      pending.retain(fp, key);
      await nativeCall(
        "post_v1_organizations_org_native_batches",
        { org: org.id },
        { body, key },
      );
      setOpen(false);
      setItems([emptyItem()]);
      await batches.refetch();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  }
  async function prepare(id: string, ordinal: number) {
    setBusy(true);
    setError(undefined);
    try {
      await nativeCall(
        "post_v1_organizations_org_native_batches_id_items_index_prepare",
        { org: org.id, id, index: String(ordinal) },
        { body: {} },
      );
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
      await batches.refetch();
    }
  }
  function change(index: number, field: keyof Item, value: string) {
    setItems((all) =>
      all.map((item, n) => (n === index ? { ...item, [field]: value } : item)),
    );
  }
  return (
    <section className="panel">
      <PanelHeading
        title="Batch transfers"
        description="Each recipient has an independent authorization, original transaction and outcome."
        action={
          canWrite && (
            <Button
              variant="outline"
              onClick={() => {
                setError(undefined);
                setOpen(true);
              }}
            >
              Create batch
            </Button>
          )
        }
      />
      <ErrorNotice error={error ?? batches.error} />
      {batches.isPending ? (
        <p role="status">Loading batches...</p>
      ) : !batches.data?.batches.length ? (
        <EmptyState
          title="No batch transfers yet"
          description="Register up to 20 recipients, then prepare and approve each original payment separately."
        />
      ) : (
        batches.data.batches.map((batch) => (
          <details key={batch.id} className="border-t border-border p-4">
            <summary>
              Batch · {new Date(batch.created_at).toLocaleString()} ·{" "}
              {batch.items.length} recipients
            </summary>
            <div className="table-scroll">
              <table className="data-table">
                <thead>
                  <tr>
                    <th>Reference</th>
                    <th>Recipient</th>
                    <th>Amount</th>
                    <th>Status</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {batch.items.map((item) => (
                    <tr key={item.ordinal}>
                      <td>{item.intent.merchant_reference}</td>
                      <td className="max-w-48 break-all font-mono text-xs">
                        {item.intent.recipient}
                      </td>
                      <td>
                        {formatUnits(item.intent.amount_raw, 6)}{" "}
                        {item.intent.asset ?? "USDC"}
                      </td>
                      <td>{item.state.replaceAll("_", " ")}</td>
                      <td>
                        {item.transfer_id ? (
                          <a href="/app/payouts">Review original transfer</a>
                        ) : (
                          canWrite && (
                            <Button
                              size="sm"
                              variant="outline"
                              disabled={busy}
                              onClick={() =>
                                void prepare(batch.id, item.ordinal)
                              }
                            >
                              Prepare original
                            </Button>
                          )
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </details>
        ))
      )}
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent className="max-h-[85vh] overflow-y-auto sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>Create batch</DialogTitle>
            <DialogDescription>
              Register the exact recipients and amounts. This does not sign or
              submit a transaction. Solana items sharing a wallet are prepared
              one at a time.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error ?? wallets.error} />
          {!connected.length ? (
            <EmptyState
              title="Connect a source wallet first"
              description="Batch payments need a customer-controlled wallet."
              action={<a href="/app/wallets">Open wallets</a>}
            />
          ) : (
            <form className="grid gap-4" onSubmit={(e) => void submit(e)}>
              {items.map((item, index) => (
                <fieldset
                  key={index}
                  className="grid gap-3 rounded-lg border border-border p-4"
                >
                  <legend>Recipient {index + 1}</legend>
                  <label>
                    Source wallet
                    <select
                      required
                      value={item.wallet_id}
                      onChange={(e) =>
                        change(index, "wallet_id", e.target.value)
                      }
                    >
                      <option value="">Choose wallet</option>
                      {connected.map((w) => (
                        <option key={w.id} value={w.id}>
                          {w.customer_reference} · {w.network}
                        </option>
                      ))}
                    </select>
                  </label>
                  {(
                    [
                      ["merchant_reference", "Reference"],
                      ["recipient", "Recipient wallet address"],
                      ["amount", "Amount (USDC)"],
                      ["max_fee_raw", "Maximum network fee (lamports or wei)"],
                    ] as const
                  ).map(([field, label]) => (
                    <label key={field}>
                      {label}
                      <input
                        required
                        value={item[field]}
                        onChange={(e) => change(index, field, e.target.value)}
                      />
                    </label>
                  ))}
                  {connected.find((w) => w.id === item.wallet_id)?.network ===
                    "solana_devnet" &&
                    (
                      [
                        ["source_token_account", "Source USDC token account"],
                        [
                          "destination_token_account",
                          "Recipient USDC token account",
                        ],
                      ] as const
                    ).map(([field, label]) => (
                      <label key={field}>
                        {label}
                        <input
                          required
                          value={item[field]}
                          onChange={(e) => change(index, field, e.target.value)}
                        />
                      </label>
                    ))}
                  <label className="flex items-start gap-2 text-sm">
                    <input
                      type="checkbox"
                      checked={item.fee_sponsorship_requested}
                      onChange={(e) =>
                        setItems((all) =>
                          all.map((v, n) =>
                            n === index
                              ? {
                                  ...v,
                                  fee_sponsorship_requested: e.target.checked,
                                }
                              : v,
                          ),
                        )
                      }
                    />
                    Use approved company gas sponsorship (Solana Devnet only).
                  </label>
                  {items.length > 1 && (
                    <Button
                      type="button"
                      variant="outline"
                      onClick={() =>
                        setItems((all) => all.filter((_, n) => n !== index))
                      }
                    >
                      Remove recipient
                    </Button>
                  )}
                </fieldset>
              ))}
              <Button
                type="button"
                variant="outline"
                disabled={items.length >= 20}
                onClick={() => setItems((all) => [...all, emptyItem()])}
              >
                Add recipient
              </Button>
              <Button type="submit" disabled={busy}>
                Register batch for review
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </section>
  );
}
