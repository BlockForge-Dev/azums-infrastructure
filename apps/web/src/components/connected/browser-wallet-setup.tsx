import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  checkedBrowserRegistration,
  enrollmentSchema,
  nativeWalletApi,
  type WalletEnrollment,
} from "@/api/native-wallets";
import {
  ensureWalletBrowserKey,
  getWalletBrowserKey,
  restoreWalletBrowserKey,
  signWalletBody,
} from "@/lib/wallet-browser-key";
import {
  browserWalletScope,
  downloadWalletBackup,
} from "./browser-wallet-helpers";
import { useSession, ErrorNotice } from "./session";

const setupStatus: Record<WalletEnrollment["state"], string> = {
  awaiting_credential: "Wallet key confirmation needed",
  awaiting_manual_approval: "Wallet setup pending",
  dispatching: "Setting up your wallet",
  unknown_outcome: "Checking your setup",
  connected: "Wallet created",
  expired: "Setup expired",
  cancelled_authorization: "Setup canceled",
  quarantined: "Setup under review",
};

/** Local-only recovery: the file and passphrase never enter an API request. */
export function BrowserWalletRecovery({
  enrollmentId,
  publicKey,
  onRestored,
}: {
  enrollmentId: string;
  publicKey: string;
  onRestored?: () => void;
}) {
  const { org, session } = useSession();
  const [file, setFile] = useState<File>();
  const [passphrase, setPassphrase] = useState("");
  const [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>(),
    [restored, setRestored] = useState(false);
  return (
    <section className="grid gap-3 rounded-xl border p-4">
      <strong>Restore your browser wallet key</strong>
      <p className="text-sm text-muted-foreground">
        Unlock your encrypted backup locally. Your wallet address and provider
        account stay the same.
      </p>
      <label>
        Encrypted wallet backup
        <input
          aria-label="Encrypted wallet backup"
          type="file"
          accept="application/json,.json"
          onChange={(e) => setFile(e.target.files?.[0])}
        />
      </label>
      <label>
        Backup passphrase
        <input
          className="mt-1 block w-full rounded-lg border bg-transparent px-3 py-2"
          type="password"
          autoComplete="off"
          value={passphrase}
          onChange={(e) => setPassphrase(e.target.value)}
        />
      </label>
      <ErrorNotice error={error} />
      <Button
        variant="outline"
        disabled={busy || !file || !passphrase}
        onClick={() =>
          void (async () => {
            setBusy(true);
            setError(undefined);
            try {
              if (!file || file.size > 65536)
                throw Error("Choose a valid encrypted wallet backup.");
              await restoreWalletBrowserKey(
                browserWalletScope(session.user.id, org.id, enrollmentId),
                publicKey,
                await file.text(),
                passphrase,
              );
              setPassphrase("");
              setRestored(true);
              onRestored?.();
            } catch (e) {
              setError(e);
            } finally {
              setBusy(false);
            }
          })()
        }
      >
        {busy ? "Restoring key…" : "Restore in this browser"}
      </Button>
      {restored && (
        <p role="status">
          Your original wallet key is available in this browser.
        </p>
      )}
    </section>
  );
}

export function BrowserWalletSetup({
  enrollmentId,
  enrollmentStatus,
  available,
  scaledAvailable = false,
  onSelected,
  onDone,
  onRestart,
}: {
  enrollmentId?: string | undefined;
  enrollmentStatus?: WalletEnrollment | undefined;
  available: boolean;
  scaledAvailable?: boolean;
  onSelected: (id: string, status: WalletEnrollment) => void;
  onDone: () => Promise<void>;
  onRestart?: () => void;
}) {
  const { org, session } = useSession();
  const storage = `azums-browser-wallet-draft:${session.user.id}:${org.id}`;
  const [id, setId] = useState(
    () =>
      enrollmentId || sessionStorage.getItem(storage) || crypto.randomUUID(),
  );
  const [reference, setReference] = useState(
    () =>
      sessionStorage.getItem(`${storage}:reference:${id}`) ??
      `business_wallet_${id.slice(0, 8)}`,
  );
  const [passphrase, setPassphrase] = useState(""),
    [confirmation, setConfirmation] = useState("");
  const [backup, setBackup] = useState<string>(),
    [publicKey, setPublicKey] = useState<string>();
  const [keyLoaded, setKeyLoaded] = useState(false);
  const [downloaded, setDownloaded] = useState(false),
    [acknowledged, setAcknowledged] = useState(false);
  const [value, setValue] = useState<WalletEnrollment>(),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<unknown>();
  const lock = useRef(false);
  const scope = () => browserWalletScope(session.user.id, org.id, id);
  const methodKey = `${storage}:method:${id}`;
  const referenceKey = `${storage}:reference:${id}`;
  function originalMethod(current?: WalletEnrollment) {
    const saved = sessionStorage.getItem(methodKey);
    if (saved === "scaled_browser") return saved;
    if (saved === "legacy") return undefined;
    if (saved !== null) throw Error("Refresh the original wallet setup.");
    return enrollmentId ? current?.provisioning_method : undefined;
  }
  async function work(fn: () => Promise<void>) {
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    setError(undefined);
    try {
      await fn();
    } catch (e) {
      setError(e);
    } finally {
      lock.current = false;
      setBusy(false);
    }
  }
  useEffect(() => {
    if (enrollmentId) setId(enrollmentId);
  }, [enrollmentId]);
  useEffect(() => {
    if (enrollmentStatus?.id === id) setValue(enrollmentStatus);
  }, [enrollmentStatus, id]);
  useEffect(() => {
    let active = true;
    void getWalletBrowserKey(browserWalletScope(session.user.id, org.id, id))
      .then((key) => {
        if (active && key) {
          setPublicKey(key.public_key);
          setBackup(key.encrypted_backup);
        }
      })
      .catch((e) => {
        if (active) setError(e);
      })
      .finally(() => {
        if (active) setKeyLoaded(true);
      });
    return () => {
      active = false;
    };
  }, [id, org.id, session.user.id]);
  useEffect(() => {
    if (!enrollmentId || enrollmentStatus?.id === enrollmentId) return;
    let active = true;
    const controller = new AbortController();
    void nativeWalletApi(
      org.id,
      `wallet-enrollments/${enrollmentId}`,
      enrollmentSchema,
      undefined,
      undefined,
      controller.signal,
    )
      .then((v) => {
        if (active) setValue(v);
      })
      .catch((e) => {
        if (active) setError(e);
      });
    return () => {
      active = false;
      controller.abort();
    };
  }, [enrollmentId, enrollmentStatus?.id, org.id]);
  function expectOriginal(current: WalletEnrollment, expectedPublic: string) {
    if (
      current.id !== id ||
      current.browser_public_key !== expectedPublic ||
      current.authorization_method !== "browser_key" ||
      current.provisioning_method !== originalMethod(current) ||
      (current.provisioning_method === "scaled_browser" &&
        current.customer_reference !==
          (sessionStorage.getItem(referenceKey) ?? current.customer_reference))
    )
      throw Error("The original wallet setup does not match this browser key.");
    return current;
  }
  function readOriginal() {
    return nativeWalletApi(
      org.id,
      `wallet-enrollments/${id}`,
      enrollmentSchema,
    );
  }
  async function register(current: WalletEnrollment) {
    const key = await getWalletBrowserKey(scope());
    if (key) expectOriginal(current, key.public_key);
    setValue(current);
    if (current.state !== "awaiting_credential" || !current.unexpired)
      return current;
    if (!key)
      throw Error("Restore your encrypted backup in this browser first.");
    const original = checkedBrowserRegistration(
      current,
      {
        ...scope(),
        ...(current.provisioning_method && {
          provisioningMethod: current.provisioning_method,
          customerReference:
            sessionStorage.getItem(referenceKey) ?? current.customer_reference,
        }),
      },
      key.public_key,
    );
    const recordName = `${storage}:public-proof:${id}`;
    const retained = sessionStorage.getItem(recordName);
    const saved = retained
      ? JSON.parse(retained)
      : { original, proof: await signWalletBody(scope(), original) };
    if (
      saved.original !== original ||
      saved.proof.public_key !== key.public_key
    )
      throw Error(
        "Inspect the original wallet registration before continuing.",
      );
    sessionStorage.setItem(recordName, JSON.stringify(saved));
    let result: WalletEnrollment;
    try {
      result = await nativeWalletApi(
        org.id,
        `wallet-enrollments/${id}/credential`,
        enrollmentSchema,
        saved.proof,
      );
    } catch (submissionError) {
      const observed = await readOriginal().catch(() => undefined);
      if (!observed || observed.state === "awaiting_credential")
        throw submissionError;
      result = observed;
    }
    expectOriginal(result, key.public_key);
    setValue(result);
    if (result.state !== "awaiting_credential")
      sessionStorage.removeItem(recordName);
    return result;
  }
  async function prepareKey() {
    await work(async () => {
      if (!/^[A-Za-z0-9_-]{2,80}$/.test(reference))
        throw Error(
          "Use 2 to 80 letters, numbers, underscores or hyphens for the wallet reference.",
        );
      if (passphrase !== confirmation || passphrase.length < 12)
        throw Error(
          "Use a matching backup passphrase of at least 12 characters.",
        );
      if (!sessionStorage.getItem(methodKey))
        sessionStorage.setItem(
          methodKey,
          scaledAvailable ? "scaled_browser" : "legacy",
        );
      sessionStorage.setItem(storage, id);
      const saved = await ensureWalletBrowserKey(scope(), passphrase);
      sessionStorage.setItem(referenceKey, reference);
      setPublicKey(saved.public_key);
      setBackup(saved.encrypted_backup);
      setPassphrase("");
      setConfirmation("");
    });
  }
  async function begin() {
    await work(async () => {
      if (!publicKey || !backup || !downloaded || !acknowledged)
        throw Error("Save your encrypted backup before creating the wallet.");
      const provisioningMethod = originalMethod();
      sessionStorage.setItem(methodKey, provisioningMethod ?? "legacy");
      sessionStorage.setItem(storage, id);
      let result: WalletEnrollment;
      try {
        result = await nativeWalletApi(
          org.id,
          "wallet-enrollments",
          enrollmentSchema,
          {
            customer_reference: reference,
            authorization_method: "browser_key",
            browser_public_key: publicKey,
            enrollment_id: id,
            ...(provisioningMethod && {
              provisioning_method: provisioningMethod,
            }),
          },
          `browser_wallet_${id.replaceAll("-", "")}`,
        );
      } catch (submissionError) {
        const observed = await readOriginal().catch(() => undefined);
        if (!observed) throw submissionError;
        result = observed;
      }
      const registered = await register(expectOriginal(result, publicKey));
      onSelected(id, registered);
    });
  }
  async function complete() {
    await work(async () => {
      const current = await readOriginal();
      const registered = await register(current);
      onSelected(id, registered);
    });
  }
  async function check() {
    await work(async () => {
      const result = await readOriginal();
      setValue(result);
      onSelected(id, result);
    });
  }
  return (
    <section className="grid gap-4">
      <p>
        Your signing key stays in this browser. Azums receives only your public
        key and approvals for the exact requests you review.
      </p>
      <ErrorNotice error={error} />
      {!keyLoaded && !value && available && (
        <p role="status">Checking this browser for a saved wallet key…</p>
      )}
      {!value && !enrollmentId && keyLoaded && available && (
        <>
          <label>
            Wallet reference
            <input
              className="mt-1 block w-full rounded-lg border bg-transparent px-3 py-2"
              value={reference}
              disabled={!!publicKey || busy}
              onChange={(e) => setReference(e.target.value)}
              minLength={2}
              maxLength={80}
              pattern="[A-Za-z0-9_-]+"
            />
          </label>
          {!publicKey && (
            <>
              <label>
                Backup passphrase
                <input
                  className="mt-1 block w-full rounded-lg border bg-transparent px-3 py-2"
                  type="password"
                  autoComplete="new-password"
                  value={passphrase}
                  onChange={(e) => setPassphrase(e.target.value)}
                />
              </label>
              <label>
                Confirm backup passphrase
                <input
                  className="mt-1 block w-full rounded-lg border bg-transparent px-3 py-2"
                  type="password"
                  autoComplete="new-password"
                  value={confirmation}
                  onChange={(e) => setConfirmation(e.target.value)}
                />
              </label>
              <Button
                disabled={
                  busy ||
                  !available ||
                  passphrase.length < 12 ||
                  passphrase !== confirmation
                }
                onClick={() => void prepareKey()}
              >
                Prepare browser wallet key
              </Button>
            </>
          )}
          {backup && (
            <>
              <Button
                variant="outline"
                disabled={busy}
                onClick={() =>
                  void work(async () => {
                    await downloadWalletBackup(id, backup);
                    setDownloaded(true);
                  })
                }
              >
                Download encrypted wallet backup
              </Button>
              <label className="flex gap-2">
                <input
                  type="checkbox"
                  checked={acknowledged}
                  onChange={(e) => setAcknowledged(e.target.checked)}
                />
                I saved the encrypted backup and can remember its passphrase.
              </label>
              <p className="text-sm text-muted-foreground">
                Clearing browser data removes your local key. Keep your backup
                and passphrase separately; Azums cannot recover either for you.
              </p>
              <Button
                disabled={busy || !available || !downloaded || !acknowledged}
                onClick={() => void begin()}
              >
                Create customer-owned wallet
              </Button>
            </>
          )}
        </>
      )}
      {!available && !value && (
        <p>
          New wallet creation is unavailable for this workspace. Existing wallet
          records and recovery remain accessible.
        </p>
      )}
      {value && (
        <>
          <p>
            <strong>{value.customer_reference}</strong> ·{" "}
            {value.provisioning_method === "scaled_browser" &&
            value.state === "awaiting_manual_approval"
              ? "Wallet setup queued"
              : setupStatus[value.state]}
          </p>
          {value.state === "awaiting_credential" && value.unexpired && (
            <Button
              disabled={busy || !available}
              onClick={() => void complete()}
            >
              Resume wallet setup
            </Button>
          )}
          {value.state === "awaiting_manual_approval" && (
            <p role="status">
              {value.provisioning_method === "scaled_browser"
                ? "Azums will set up your wallet in the background. You can close this window and return later."
                : "Your wallet key is registered. Azums is waiting for wallet setup to finish. You can close this window and return later."}
            </p>
          )}
          {value.state === "dispatching" && (
            <p role="status">Your wallet is being set up.</p>
          )}
          {value.state === "unknown_outcome" && (
            <p role="status">
              Azums is checking the original wallet request. You can return here
              for its status.
            </p>
          )}
          <Button
            variant="outline"
            disabled={busy}
            onClick={() => void check()}
          >
            Refresh setup status
          </Button>
          {keyLoaded && !publicKey && value.browser_public_key && (
            <BrowserWalletRecovery
              enrollmentId={value.id}
              publicKey={value.browser_public_key}
              onRestored={() =>
                void getWalletBrowserKey(scope())
                  .then((k) => {
                    if (k) {
                      setPublicKey(k.public_key);
                      setBackup(k.encrypted_backup);
                    }
                  })
                  .catch(setError)
              }
            />
          )}
          {value.state === "connected" && (
            <Button
              disabled={busy}
              onClick={() =>
                void work(async () => {
                  if (sessionStorage.getItem(storage) === id)
                    sessionStorage.removeItem(storage);
                  await onDone();
                })
              }
            >
              View connected wallets
            </Button>
          )}
          {value.state === "expired" &&
            value.dispatch_attempts === 0 &&
            value.credential_id === null &&
            value.provider_suborganization === null &&
            value.provider_wallet === null &&
            onRestart && (
              <Button
                variant="outline"
                disabled={busy}
                onClick={() => {
                  sessionStorage.removeItem(storage);
                  onRestart();
                }}
              >
                Start a new unused setup
              </Button>
            )}
          {value.state === "expired" && (
            <p>
              This request and its browser key were saved. You can start again
              when Azums confirms the original request was unused.
            </p>
          )}
        </>
      )}
    </section>
  );
}
