import { useRef, useState, type FormEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus, RefreshCw } from "lucide-react";
import { nativeCall } from "@/api/native-financial";
import { nativeWalletApi, walletList } from "@/api/native-wallets";
import { formatUnits } from "@/api/amounts";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { EmptyState } from "./design-primitives";
import { useSession, ErrorNotice } from "./session";

export function NativeBaseAccounts() {
  const { org, session, pending } = useSession();
  const cache = useQueryClient();
  const lock = useRef(false);
  const [open, setOpen] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const root = [
    session.user.id,
    org.environment,
    org.id,
    [...org.permissions].sort().join(","),
    "native-base-accounts",
  ];
  const canRead = org.permissions.includes("payouts:read");
  const canRegister = [
    "payouts:read",
    "payouts:write",
    "payouts:approve",
    "wallets:read",
  ].every((s) => org.permissions.includes(s));
  const accounts = useQuery({
    queryKey: root,
    enabled: canRead && org.environment === "staging",
    retry: false,
    queryFn: ({ signal }) =>
      nativeCall(
        "get_v1_organizations_org_native_gas_base-accounts",
        { org: org.id },
        { signal },
      ),
  });
  const wallets = useQuery({
    queryKey: [...root, "wallets"],
    enabled: open && canRegister,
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
  const data =
    !accounts.error && canRead && accounts.data?.environment === org.environment
      ? accounts.data
      : undefined;
  const sources =
    (!wallets.error && wallets.data?.environment === org.environment
      ? wallets.data
      : undefined
    )?.wallets.filter(
      (w) =>
        w.network === "base_sepolia" &&
        w.state === "connected" &&
        w.ownership_verified,
    ) ?? [];
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    setError(undefined);
    const form = event.currentTarget,
      fields = new FormData(form);
    try {
      if (!data?.registration_available || !canRegister)
        throw new Error("Account verification is unavailable.");
      const body = {
        wallet_id: String(fields.get("wallet") ?? ""),
        address: String(fields.get("address") ?? "")
          .trim()
          .toLowerCase(),
        salt: String(fields.get("salt") ?? "").trim(),
      };
      const fingerprint = await pending.fingerprint(
        org.id,
        "native-base-account-registration",
        {},
        body,
      );
      const key = pending.original(fingerprint) ?? crypto.randomUUID();
      pending.retain(fingerprint, key);
      await nativeCall(
        "post_v1_organizations_org_native_gas_base-accounts",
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
    <div className="space-y-4">
      <p className="text-sm text-muted-foreground">
        Review an existing LightAccount controlled by your Base wallet. Balances
        show the last observation. Registration does not authorize a payment or
        activate gas coverage.
      </p>
      <div className="flex flex-wrap gap-2">
        <Button
          variant="outline"
          disabled={!canRead}
          onClick={() => void accounts.refetch()}
        >
          <RefreshCw size={16} />
          Refresh accounts
        </Button>
        {canRegister && (
          <Button
            onClick={() => {
              setError(undefined);
              setOpen(true);
            }}
          >
            <Plus size={16} />
            Register existing account
          </Button>
        )}
      </div>
      <ErrorNotice error={error ?? accounts.error} />
      {!canRead ? (
        <p>You do not have access to these accounts.</p>
      ) : accounts.isPending ? (
        <p role="status">Loading Base accounts…</p>
      ) : data && !data.accounts.length ? (
        <EmptyState
          title="No Base smart accounts"
          description="Existing customer-controlled accounts will appear here after verification."
        />
      ) : data ? (
        <div className="table-scroll">
          <table className="data-table">
            <thead>
              <tr>
                <th>Account</th>
                <th>Owner wallet</th>
                <th>Observed USDC</th>
                <th>Verification</th>
                <th>Last observed</th>
              </tr>
            </thead>
            <tbody>
              {data.accounts.map((a) => (
                <tr key={a.id}>
                  <td className="break-all font-mono">{a.address}</td>
                  <td className="break-all font-mono">{a.owner_address}</td>
                  <td>
                    {a.usdc_raw === null
                      ? "Not observed"
                      : `${formatUnits(a.usdc_raw, a.decimals)} USDC`}
                  </td>
                  <td>
                    {a.observation_status === "observed"
                      ? "Recently observed"
                      : a.observation_status === "review"
                        ? "Needs review"
                        : a.observation_status === "stale"
                          ? "Historical observation"
                          : "Not observed"}
                  </td>
                  <td>
                    {a.observed_at_epoch === null
                      ? "Not observed"
                      : new Date(a.observed_at_epoch * 1000).toLocaleString()}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : null}
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Register an existing Base account</DialogTitle>
            <DialogDescription>
              Choose the wallet that owns this LightAccount v2. This verifies
              its current account details.
            </DialogDescription>
          </DialogHeader>
          <ErrorNotice error={error ?? wallets.error} />
          {!data?.registration_available ? (
            <p>Account verification is not available for this workspace yet.</p>
          ) : (
            <form
              className="grid gap-3"
              onSubmit={(event) => void submit(event)}
            >
              <label className="grid gap-2">
                Owner wallet
                <select name="wallet" required defaultValue="">
                  <option value="">Select a verified Base wallet</option>
                  {sources.map((w) => (
                    <option key={w.id} value={w.id}>
                      {w.customer_reference} · {w.address}
                    </option>
                  ))}
                </select>
              </label>
              {wallets.isPending ? (
                <p role="status">Loading owner wallets…</p>
              ) : !sources.length ? (
                <p>
                  Verify ownership of a connected Base wallet before registering
                  its account.
                </p>
              ) : null}
              <label className="grid gap-2">
                Existing account address
                <input
                  name="address"
                  required
                  autoComplete="off"
                  pattern="0x[a-fA-F0-9]{40}"
                  placeholder="0x…"
                />
              </label>
              <label className="grid gap-2">
                Account salt
                <input
                  name="salt"
                  required
                  inputMode="numeric"
                  defaultValue="0"
                  pattern="0|[1-9][0-9]*"
                />
                <span className="text-xs text-muted-foreground">
                  Use the salt used when creating this account, usually 0.
                </span>
              </label>
              <Button type="submit" disabled={busy || !sources.length}>
                {busy ? "Verifying…" : "Verify account"}
              </Button>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
