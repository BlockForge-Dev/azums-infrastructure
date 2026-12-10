import { useRef, useState, type FormEvent } from "react";
import { useQuery } from "@tanstack/react-query";
import { nativeCall, usdcRaw } from "@/api/native-financial";
import { nativeWalletApi, walletList } from "@/api/native-wallets";
import { parseUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { ErrorNotice, useSession } from "./session";

export function NativeCrossChainCreate({
  refresh,
}: {
  refresh: () => Promise<unknown>;
}) {
  const { org, session, pending } = useSession();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>();
  const active = useRef(false);
  const wallets = useQuery({
    queryKey: [session.user.id, org.environment, org.id, "cross-chain-wallets"],
    enabled: open && org.permissions.includes("wallets:read"),
    retry: false,
    queryFn: ({ signal }) =>
      nativeWalletApi(
        org.id,
        "wallets",
        walletList,
        undefined,
        undefined,
        signal,
      ),
  });
  const connected =
    wallets.data?.wallets.filter(
      (w) => w.state === "connected" && w.ownership_verified,
    ) ?? [];
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (active.current) return;
    active.current = true;
    setBusy(true);
    setError(undefined);
    const form = e.currentTarget,
      data = new FormData(form);
    const value = (key: string) => String(data.get(key) ?? "").trim();
    try {
      const lamports = (key: string) => {
        const raw = BigInt(parseUnits(value(key), 9));
        if (raw < 1n || raw > 10_000_000n)
          throw Error("Review the source SOL budget.");
        return Number(raw);
      };
      if (data.get("destination-risk") !== "on")
        throw Error("Review and acknowledge destination fees.");
      const body = {
        source_wallet_id: value("source"),
        destination_wallet_id: value("destination"),
        merchant_reference: value("reference"),
        source_token_account: value("token"),
        amount_raw: usdcRaw(value("amount")),
        max_protocol_fee_raw: parseUnits(value("protocol-fee"), 6),
        source_network_fee_budget_lamports: lamports("network-fee"),
        source_event_rent_budget_lamports: lamports("event-rent"),
        destination_fee_budget_wei: parseUnits(value("destination-fee"), 18),
        destination_fee_risk_acknowledged: true as const,
      };
      const fingerprint = await pending.fingerprint(
        org.id,
        "create-native-cross-chain",
        {},
        body,
      );
      const key = pending.original(fingerprint) ?? crypto.randomUUID();
      pending.retain(fingerprint, key);
      await nativeCall(
        "post_v1_organizations_org_native_cross-chain",
        { org: org.id },
        { body, key },
      );
      form.reset();
      setOpen(false);
      await refresh();
    } catch (cause) {
      setError(cause);
    } finally {
      active.current = false;
      setBusy(false);
    }
  }
  return (
    <>
      <Button onClick={() => setOpen(true)}>Prepare transfer</Button>
      <Dialog
        open={open}
        onOpenChange={(value) => {
          if (!active.current) setOpen(value);
        }}
      >
        <DialogContent className="max-h-[90vh] overflow-y-auto">
          <DialogHeader>
            <DialogTitle>Prepare USDC transfer</DialogTitle>
            <DialogDescription>
              Solana Devnet to Base Sepolia. Both wallets must be yours.
              Preparing reserves the approved amounts; your passkey approves the
              original burn separately.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error ?? wallets.error} />
          {wallets.isPending ? (
            <p role="status">Loading your walletsâ€¦</p>
          ) : (
            <form onSubmit={(e) => void submit(e)} className="grid gap-4">
              <label className="grid gap-2 text-sm">
                Source wallet
                <select name="source" required disabled={busy}>
                  <option value="">Choose Solana wallet</option>
                  {connected
                    .filter((w) => w.network === "solana_devnet")
                    .map((w) => (
                      <option key={w.id} value={w.id}>
                        {w.customer_reference} Â· {w.address}
                      </option>
                    ))}
                </select>
              </label>
              <label className="grid gap-2 text-sm">
                Destination wallet
                <select name="destination" required disabled={busy}>
                  <option value="">Choose Base wallet</option>
                  {connected
                    .filter((w) => w.network === "base_sepolia")
                    .map((w) => (
                      <option key={w.id} value={w.id}>
                        {w.customer_reference} Â· {w.address}
                      </option>
                    ))}
                </select>
              </label>
              <label className="grid gap-2 text-sm">
                Reference
                <input
                  name="reference"
                  maxLength={80}
                  required
                  disabled={busy}
                />
              </label>
              <label className="grid gap-2 text-sm">
                Source USDC token account
                <input
                  name="token"
                  required
                  autoComplete="off"
                  disabled={busy}
                />
              </label>
              <label className="grid gap-2 text-sm">
                USDC amount
                <input
                  name="amount"
                  inputMode="decimal"
                  required
                  disabled={busy}
                />
              </label>
              <label className="grid gap-2 text-sm">
                Maximum protocol fee (USDC)
                <input
                  name="protocol-fee"
                  inputMode="decimal"
                  required
                  disabled={busy}
                />
              </label>
              <label className="grid gap-2 text-sm">
                Network fee budget (SOL)
                <input
                  name="network-fee"
                  inputMode="decimal"
                  required
                  disabled={busy}
                />
              </label>
              <label className="grid gap-2 text-sm">
                Event account rent budget (SOL)
                <input
                  name="event-rent"
                  inputMode="decimal"
                  required
                  disabled={busy}
                />
              </label>
              <label className="grid gap-2 text-sm">
                Destination fee budget (ETH)
                <input
                  name="destination-fee"
                  inputMode="decimal"
                  required
                  disabled={busy}
                />
              </label>
              <label className="flex items-start gap-2 text-sm">
                <input
                  type="checkbox"
                  name="destination-risk"
                  required
                  disabled={busy}
                />
                I understand destination fees can change after the burn. The
                destination budget is separate; preparing does not guarantee
                future mint fees.
              </label>
              <Button type="submit" disabled={busy}>
                {busy
                  ? "Preparing original transferâ€¦"
                  : "Prepare original transfer"}
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}
