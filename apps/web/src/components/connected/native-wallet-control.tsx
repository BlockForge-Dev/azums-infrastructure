import { BrowserWalletRecovery } from "./browser-wallet-setup";
import { useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import {
  beginWalletOwnership,
  readWalletOwnership,
  proveWalletOwnership,
  walletAssertion,
  type WalletOwnership,
} from "@/api/native-wallets";
import { useSession, ErrorNotice } from "./session";
import { WalletBrowserKeyError } from "@/lib/wallet-browser-key";
import {
  browserWalletScope,
  signBrowserWalletRequest,
} from "./browser-wallet-helpers";

export function WalletControl({
  wallet,
  verified,
  onVerified,
}: {
  wallet: string;
  verified: boolean;
  onVerified: () => Promise<void>;
}) {
  const { org, session, pending } = useSession();
  const [open, setOpen] = useState(false),
    [value, setValue] = useState<WalletOwnership>(),
    [error, setError] = useState<unknown>(),
    [busy, setBusy] = useState(false),
    [requestIsCurrent, setRequestIsCurrent] = useState(false);
  const running = useRef(false);
  const recoveryRefreshPending = useRef(false);
  async function work(fn: () => Promise<void>) {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setError(undefined);
    try {
      await fn();
    } catch (e) {
      setError(e);
    } finally {
      running.current = false;
      setBusy(false);
      if (recoveryRefreshPending.current) {
        recoveryRefreshPending.current = false;
        afterRecovery();
      }
    }
  }
  function afterRecovery() {
    setError(undefined);
    setRequestIsCurrent(false);
    // Recovery is local. Refresh the original server request without creating
    // a replacement or asking the customer to sign automatically.
    if (running.current) {
      recoveryRefreshPending.current = true;
      return;
    }
    void work(async () => {
      setValue(await readWalletOwnership(org.id, wallet));
      setRequestIsCurrent(true);
    });
  }
  async function prepare() {
    await work(async () => {
      setRequestIsCurrent(false);
      let current = await readWalletOwnership(org.id, wallet);
      if (
        !current.ownership_verified &&
        (!current.request || !current.request.unexpired)
      ) {
        const fingerprint = await pending.fingerprint(
          org.id,
          "wallet-ownership",
          { wallet, previous: current.request?.id ?? null },
          {},
        );
        const key = pending.original(fingerprint) ?? crypto.randomUUID();
        pending.retain(fingerprint, key);
        current = await beginWalletOwnership(org.id, wallet, key);
      }
      setValue(current);
      setRequestIsCurrent(true);
    });
  }
  async function verify() {
    await work(async () => {
      if (
        !requestIsCurrent ||
        !value?.request ||
        value.request.consumed ||
        !value.request.unexpired
      )
        return;
      const original = value.request;
      const body =
        value.authorization_method === "browser_key"
          ? {
              request_id: original.id,
              proof: await signBrowserWalletRequest(
                browserWalletScope(
                  session.user.id,
                  org.id,
                  value.enrollment_id,
                ),
                original.original_body,
                value.browser_public_key!,
                value.credential_id,
              ),
            }
          : {
              request_id: original.id,
              assertion: await walletAssertion(
                original.original_body,
                value.credential_id,
                value.rp_id,
              ),
            };
      try {
        const result = await proveWalletOwnership(
          org.id,
          original.wallet_id,
          body,
        );
        setValue(result);
        await onVerified();
      } catch (e) {
        const current = await readWalletOwnership(org.id, wallet);
        setValue(current);
        if (current.ownership_verified) {
          await onVerified();
          return;
        }
        throw e;
      }
    });
  }
  return (
    <>
      <Button
        size="sm"
        variant="outline"
        disabled={verified}
        onClick={() => {
          setOpen(true);
          void prepare();
        }}
      >
        {verified ? "Control verified" : "Verify wallet control"}
      </Button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Verify your wallet control</DialogTitle>
            <DialogDescription>
              Use your own wallet key to confirm that you control this wallet.
              This check does not authorize a transfer or grant Azums signing
              permission.
            </DialogDescription>
          </DialogHeader>
          {error instanceof WalletBrowserKeyError &&
          error.code === "key_missing" ? (
            <div className="connected-alert" role="alert">
              <strong>
                Restore your original wallet key in this browser before
                verifying wallet control.
              </strong>
            </div>
          ) : (
            <ErrorNotice error={error} />
          )}
          {value?.authorization_method === "browser_key" &&
            value.browser_public_key && (
              <BrowserWalletRecovery
                enrollmentId={value.enrollment_id}
                publicKey={value.browser_public_key}
                onRestored={afterRecovery}
              />
            )}
          {busy ? (
            <p role="status">Checking wallet control...</p>
          ) : value?.ownership_verified ? (
            <>
              <p>
                {value.authorization_method === "browser_key"
                  ? "Your browser wallet control is verified."
                  : "Your wallet passkey control is verified."}
              </p>
              <Button onClick={() => setOpen(false)}>Done</Button>
            </>
          ) : requestIsCurrent &&
            value?.request?.unexpired &&
            !value.request.consumed ? (
            <Button onClick={() => void verify()}>
              {value.authorization_method === "browser_key"
                ? "Verify with my browser wallet key"
                : "Verify with my wallet passkey"}
            </Button>
          ) : (
            <Button onClick={() => void prepare()}>Prepare verification</Button>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}
