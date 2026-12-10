/** Customer-held browser signing keys. No network, server secrets or localStorage. */
export type WalletBrowserKeyScope = {
  origin: string;
  userId: string;
  organizationId: string;
  enrollmentId: string;
};

export type StoredWalletBrowserKey = {
  id: string;
  version: 1;
  scope: WalletBrowserKeyScope;
  publicKey: string;
  privateKey: CryptoKey;
  encryptedBackup: string;
};

export interface WalletBrowserKeyStore {
  get(id: string): Promise<StoredWalletBrowserKey | undefined>;
  /** Atomically retain the existing record or insert this one; never replace. */
  insertIfAbsent(
    record: StoredWalletBrowserKey,
  ): Promise<{ record: StoredWalletBrowserKey; inserted: boolean }>;
}

type Options = { store?: WalletBrowserKeyStore };
export type WalletBrowserKeyPublic = {
  public_key: string;
  compressed_public_key: string;
  encrypted_backup: string;
  reused: boolean;
};

export class WalletBrowserKeyError extends Error {
  constructor(
    public readonly code: string,
    message: string,
  ) {
    super(message);
    this.name = "WalletBrowserKeyError";
  }
}

const VERSION = 1;
const ITERATIONS = 600_000;
const DB = "azums-customer-wallet-keys-v1";
const TABLE = "keys";
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const PUBLIC = /^04[0-9a-f]{128}$/;
const encoder = new TextEncoder();

function fail(code: string, message: string): never {
  throw new WalletBrowserKeyError(code, message);
}

function checkedScope(value: WalletBrowserKeyScope): WalletBrowserKeyScope {
  let url: URL;
  try {
    url = new URL(value.origin);
  } catch {
    return fail(
      "invalid_scope",
      "This wallet belongs to another browser or account.",
    );
  }
  if (
    url.origin !== value.origin ||
    value.origin.length > 2048 ||
    !(
      url.protocol === "https:" ||
      (url.protocol === "http:" &&
        ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname))
    ) ||
    globalThis.location?.origin !== value.origin ||
    ![value.userId, value.organizationId, value.enrollmentId].every(
      (v) => UUID.test(v) && v !== "00000000-0000-0000-0000-000000000000",
    )
  )
    return fail(
      "invalid_scope",
      "This wallet belongs to another browser or account.",
    );
  return {
    origin: value.origin,
    userId: value.userId,
    organizationId: value.organizationId,
    enrollmentId: value.enrollmentId,
  };
}

function scopeId(scope: WalletBrowserKeyScope) {
  return JSON.stringify([
    VERSION,
    scope.origin,
    scope.userId,
    scope.organizationId,
    scope.enrollmentId,
  ]);
}

function cryptoApi(): Crypto {
  if (!globalThis.crypto?.subtle || !globalThis.crypto.getRandomValues)
    return fail(
      "crypto_unavailable",
      "Open your wallet in a secure browser to continue.",
    );
  return globalThis.crypto;
}

function hex(bytes: ArrayBuffer) {
  return Array.from(new Uint8Array(bytes), (v) =>
    v.toString(16).padStart(2, "0"),
  ).join("");
}

function unhex(value: string): Uint8Array<ArrayBuffer> {
  if (!PUBLIC.test(value))
    return fail("invalid_key", "The wallet's public identity is invalid.");
  return Uint8Array.from(value.match(/../g)!, (byte) =>
    Number.parseInt(byte, 16),
  );
}

function compressed(publicKey: string) {
  unhex(publicKey);
  return (
    (Number.parseInt(publicKey.slice(-2), 16) % 2 ? "03" : "02") +
    publicKey.slice(2, 66)
  );
}

function base64url(bytes: Uint8Array<ArrayBuffer>) {
  return btoa(String.fromCharCode(...bytes))
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
}

function unbase64url(
  text: unknown,
  min: number,
  max: number,
): Uint8Array<ArrayBuffer> {
  if (
    typeof text !== "string" ||
    text.length > max * 2 ||
    !/^[A-Za-z0-9_-]+$/.test(text)
  )
    return fail("invalid_backup", "This wallet backup is invalid.");
  let bytes: Uint8Array<ArrayBuffer>;
  try {
    bytes = Uint8Array.from(
      atob(
        text.replace(/-/g, "+").replace(/_/g, "/") +
          "=".repeat((4 - (text.length % 4)) % 4),
      ),
      (c) => c.charCodeAt(0),
    );
  } catch {
    return fail("invalid_backup", "This wallet backup is invalid.");
  }
  if (bytes.length < min || bytes.length > max || base64url(bytes) !== text)
    return fail("invalid_backup", "This wallet backup is invalid.");
  return bytes;
}

type BackupHeader = {
  kind: "AZUMS_BROWSER_WALLET_KEY_BACKUP";
  version: 1;
  cipher: "AES-256-GCM";
  kdf: "PBKDF2-SHA256";
  iterations: 600000;
  scope: WalletBrowserKeyScope;
  public_key: string;
  salt: string;
  iv: string;
};

function keysExactly(
  value: unknown,
  names: string[],
): value is Record<string, unknown> {
  return (
    !!value &&
    typeof value === "object" &&
    !Array.isArray(value) &&
    Object.keys(value).sort().join("|") === names.slice().sort().join("|")
  );
}

function header(
  scope: WalletBrowserKeyScope,
  publicKey: string,
  salt: string,
  iv: string,
): BackupHeader {
  return {
    kind: "AZUMS_BROWSER_WALLET_KEY_BACKUP",
    version: VERSION,
    cipher: "AES-256-GCM",
    kdf: "PBKDF2-SHA256",
    iterations: ITERATIONS,
    scope,
    public_key: publicKey,
    salt,
    iv,
  };
}

function decodeBackup(
  text: string,
  scope: WalletBrowserKeyScope,
  publicKey: string,
) {
  let value: unknown;
  try {
    if (text.length > 16_384) throw Error();
    value = JSON.parse(text);
  } catch {
    return fail("invalid_backup", "This wallet backup is invalid.");
  }
  if (
    !keysExactly(value, ["header", "ciphertext"]) ||
    !keysExactly(value["header"], [
      "kind",
      "version",
      "cipher",
      "kdf",
      "iterations",
      "scope",
      "public_key",
      "salt",
      "iv",
    ])
  )
    return fail("invalid_backup", "This wallet backup is invalid.");
  const raw = value["header"];
  if (
    !keysExactly(raw["scope"], [
      "origin",
      "userId",
      "organizationId",
      "enrollmentId",
    ]) ||
    raw["kind"] !== "AZUMS_BROWSER_WALLET_KEY_BACKUP" ||
    raw["version"] !== VERSION ||
    raw["cipher"] !== "AES-256-GCM" ||
    raw["kdf"] !== "PBKDF2-SHA256" ||
    raw["iterations"] !== ITERATIONS
  )
    return fail("invalid_backup", "This wallet backup is invalid.");
  const saved = raw["scope"];
  if (
    saved["origin"] !== scope.origin ||
    saved["userId"] !== scope.userId ||
    saved["organizationId"] !== scope.organizationId ||
    saved["enrollmentId"] !== scope.enrollmentId ||
    raw["public_key"] !== publicKey
  )
    return fail(
      "backup_identity_mismatch",
      "Choose the backup for this wallet and account.",
    );
  const salt = unbase64url(raw["salt"], 16, 16);
  const iv = unbase64url(raw["iv"], 12, 12);
  return {
    header: header(scope, publicKey, base64url(salt), base64url(iv)),
    salt,
    iv,
    ciphertext: unbase64url(value["ciphertext"], 32, 4096),
  };
}

async function backupKey(passphrase: string, salt: Uint8Array<ArrayBuffer>) {
  if (
    typeof passphrase !== "string" ||
    passphrase.length < 12 ||
    encoder.encode(passphrase).length > 1024
  )
    return fail(
      "invalid_passphrase",
      "Use a backup passphrase of at least 12 characters.",
    );
  const bytes = encoder.encode(passphrase);
  try {
    const material = await cryptoApi().subtle.importKey(
      "raw",
      bytes,
      "PBKDF2",
      false,
      ["deriveKey"],
    );
    return await cryptoApi().subtle.deriveKey(
      { name: "PBKDF2", hash: "SHA-256", salt, iterations: ITERATIONS },
      material,
      { name: "AES-GCM", length: 256 },
      false,
      ["encrypt", "decrypt"],
    );
  } finally {
    bytes.fill(0);
  }
}

async function matches(privateKey: CryptoKey, publicKey: string) {
  if (
    privateKey?.type !== "private" ||
    privateKey.extractable !== false ||
    privateKey.algorithm?.name !== "ECDSA" ||
    (privateKey.algorithm as EcKeyAlgorithm).namedCurve !== "P-256" ||
    privateKey.usages?.length !== 1 ||
    privateKey.usages[0] !== "sign"
  )
    return fail(
      "invalid_stored_key",
      "Restore the matching encrypted wallet backup to continue.",
    );
  try {
    const challenge = encoder.encode(
      "AZUMS_LOCAL_BROWSER_KEY_MATCH_V1:" +
        base64url(cryptoApi().getRandomValues(new Uint8Array(16))),
    );
    const signature = await cryptoApi().subtle.sign(
      { name: "ECDSA", hash: "SHA-256" },
      privateKey,
      challenge,
    );
    const publicCrypto = await cryptoApi().subtle.importKey(
      "raw",
      unhex(publicKey),
      { name: "ECDSA", namedCurve: "P-256" },
      false,
      ["verify"],
    );
    if (
      !(await cryptoApi().subtle.verify(
        { name: "ECDSA", hash: "SHA-256" },
        publicCrypto,
        signature,
        challenge,
      ))
    )
      throw Error();
  } catch {
    return fail(
      "invalid_stored_key",
      "Restore the matching encrypted wallet backup to continue.",
    );
  }
}

async function checkedRecord(
  record: StoredWalletBrowserKey,
  scope: WalletBrowserKeyScope,
) {
  if (
    record.version !== VERSION ||
    record.id !== scopeId(scope) ||
    !record.scope ||
    typeof record.encryptedBackup !== "string" ||
    scopeId(record.scope) !== scopeId(scope)
  )
    return fail(
      "invalid_stored_key",
      "Restore the matching encrypted wallet backup to continue.",
    );
  unhex(record.publicKey);
  decodeBackup(record.encryptedBackup, scope, record.publicKey);
  await matches(record.privateKey, record.publicKey);
  return record;
}

function publicRecord(
  record: StoredWalletBrowserKey,
  reused: boolean,
): WalletBrowserKeyPublic {
  return {
    public_key: record.publicKey,
    compressed_public_key: compressed(record.publicKey),
    encrypted_backup: record.encryptedBackup,
    reused,
  };
}

/** Injectable factory supports an isolated transaction fixture without adding a dependency. */
export function createIndexedDbWalletKeyStore(
  factory?: IDBFactory,
): WalletBrowserKeyStore {
  let opened: Promise<IDBDatabase> | undefined;
  function database() {
    const indexed = factory ?? globalThis.indexedDB;
    if (!indexed)
      return Promise.reject(
        new WalletBrowserKeyError(
          "storage_unavailable",
          "This browser cannot securely save your wallet key.",
        ),
      );
    if (!opened)
      opened = new Promise<IDBDatabase>((resolve, reject) => {
        const request = indexed.open(DB, VERSION);
        let failedBeforeOpen = false;
        const failed = () => {
          failedBeforeOpen = true;
          opened = undefined;
          reject(
            new WalletBrowserKeyError(
              "storage_unavailable",
              "This browser could not save your wallet key.",
            ),
          );
        };
        request.onerror = failed;
        request.onblocked = failed;
        request.onupgradeneeded = () => {
          if (!request.result.objectStoreNames.contains(TABLE))
            request.result.createObjectStore(TABLE, { keyPath: "id" });
        };
        request.onsuccess = () => {
          const db = request.result;
          if (failedBeforeOpen) {
            db.close();
            return;
          }
          db.onversionchange = () => {
            db.close();
            opened = undefined;
          };
          resolve(db);
        };
      });
    return opened;
  }
  async function transaction<T>(
    mode: IDBTransactionMode,
    action: (store: IDBObjectStore, select: (value: T) => void) => void,
  ): Promise<T> {
    try {
      const db = await database();
      return await new Promise<T>((resolve, reject) => {
        const tx =
          mode === "readwrite"
            ? db.transaction(TABLE, mode, { durability: "strict" })
            : db.transaction(TABLE, mode);
        let value: T;
        tx.oncomplete = () => resolve(value);
        tx.onerror = tx.onabort = () =>
          reject(
            new WalletBrowserKeyError(
              "storage_unavailable",
              "This browser could not save your wallet key. Your original key has not been replaced.",
            ),
          );
        action(tx.objectStore(TABLE), (selected) => {
          value = selected;
        });
      });
    } catch (error) {
      if (error instanceof WalletBrowserKeyError) throw error;
      return fail(
        "storage_unavailable",
        "This browser could not save your wallet key.",
      );
    }
  }
  return {
    get: (id) =>
      transaction<StoredWalletBrowserKey | undefined>(
        "readonly",
        (store, select) => {
          const request = store.get(id);
          request.onsuccess = () =>
            select(request.result as StoredWalletBrowserKey | undefined);
        },
      ),
    insertIfAbsent: (record) =>
      transaction<{ record: StoredWalletBrowserKey; inserted: boolean }>(
        "readwrite",
        (store, select) => {
          const request = store.get(record.id);
          request.onsuccess = () => {
            const existing = request.result as
              StoredWalletBrowserKey | undefined;
            if (existing) select({ record: existing, inserted: false });
            else {
              store.add(record);
              select({ record, inserted: true });
            }
          };
        },
      ),
  };
}

let defaultStore: WalletBrowserKeyStore | undefined;
function storage(options?: Options) {
  return options?.store ?? (defaultStore ??= createIndexedDbWalletKeyStore());
}

export async function getWalletBrowserKey(
  scope: WalletBrowserKeyScope,
  options?: Options,
): Promise<WalletBrowserKeyPublic | undefined> {
  const checked = checkedScope(scope);
  const record = await storage(options).get(scopeId(checked));
  return record
    ? publicRecord(await checkedRecord(record, checked), true)
    : undefined;
}

/**
 * Persist the nonextractable key and its encrypted backup before registration.
 * A reused key retains its ORIGINAL backup/passphrase; this does not rotate it.
 */
export async function ensureWalletBrowserKey(
  scope: WalletBrowserKeyScope,
  passphrase: string,
  options?: Options,
): Promise<WalletBrowserKeyPublic> {
  const checked = checkedScope(scope);
  const store = storage(options);
  const existing = await store.get(scopeId(checked));
  if (existing)
    return publicRecord(await checkedRecord(existing, checked), true);
  let bytes: Uint8Array<ArrayBuffer> | undefined;
  try {
    const generated = await cryptoApi().subtle.generateKey(
      { name: "ECDSA", namedCurve: "P-256" },
      true,
      ["sign", "verify"],
    );
    const publicKey = hex(
      await cryptoApi().subtle.exportKey("raw", generated.publicKey),
    );
    bytes = new Uint8Array(
      await cryptoApi().subtle.exportKey("pkcs8", generated.privateKey),
    );
    const salt = cryptoApi().getRandomValues(new Uint8Array(16));
    const iv = cryptoApi().getRandomValues(new Uint8Array(12));
    const metadata = header(checked, publicKey, base64url(salt), base64url(iv));
    const aes = await backupKey(passphrase, salt);
    const ciphertext = await cryptoApi().subtle.encrypt(
      {
        name: "AES-GCM",
        iv,
        additionalData: encoder.encode(JSON.stringify(metadata)),
        tagLength: 128,
      },
      aes,
      bytes,
    );
    const privateKey = await cryptoApi().subtle.importKey(
      "pkcs8",
      bytes,
      { name: "ECDSA", namedCurve: "P-256" },
      false,
      ["sign"],
    );
    const candidate: StoredWalletBrowserKey = {
      id: scopeId(checked),
      version: VERSION,
      scope: checked,
      publicKey,
      privateKey,
      encryptedBackup: JSON.stringify({
        header: metadata,
        ciphertext: base64url(new Uint8Array(ciphertext)),
      }),
    };
    const winner = await store.insertIfAbsent(candidate);
    return publicRecord(
      await checkedRecord(winner.record, checked),
      !winner.inserted,
    );
  } catch (error) {
    if (error instanceof WalletBrowserKeyError) throw error;
    return fail(
      "key_creation_failed",
      "Your wallet key could not be saved. Check this browser before starting another setup.",
    );
  } finally {
    bytes?.fill(0);
  }
}

/** The caller must validate the server's request/scope before asking for this signature. */
export async function signWalletBody(
  scope: WalletBrowserKeyScope,
  originalBody: string,
  options?: Options,
): Promise<{ public_key: string; signature: string }> {
  const checked = checkedScope(scope);
  const record = await storage(options).get(scopeId(checked));
  if (!record)
    return fail(
      "key_missing",
      "Restore your encrypted wallet backup in this browser to continue.",
    );
  await checkedRecord(record, checked);
  if (
    typeof originalBody !== "string" ||
    !originalBody.length ||
    encoder.encode(originalBody).length > 32768
  )
    return fail(
      "invalid_request",
      "This wallet request is invalid. Refresh it before continuing.",
    );
  try {
    const raw = new Uint8Array(
      await cryptoApi().subtle.sign(
        { name: "ECDSA", hash: "SHA-256" },
        record.privateKey,
        encoder.encode(originalBody),
      ),
    );
    if (raw.length !== 64) throw Error();
    return { public_key: record.publicKey, signature: base64url(raw) };
  } catch {
    return fail(
      "signing_failed",
      "Your browser could not approve this wallet request.",
    );
  }
}

export async function restoreWalletBrowserKey(
  scope: WalletBrowserKeyScope,
  expectedPublicKey: string,
  encryptedBackup: string,
  passphrase: string,
  options?: Options,
): Promise<WalletBrowserKeyPublic> {
  const checked = checkedScope(scope);
  unhex(expectedPublicKey);
  const backup = decodeBackup(encryptedBackup, checked, expectedPublicKey);
  const store = storage(options);
  const existing = await store.get(scopeId(checked));
  if (existing && existing.publicKey !== expectedPublicKey)
    return fail(
      "key_conflict",
      "This browser already holds a different wallet key. It has not been replaced.",
    );
  let bytes: Uint8Array<ArrayBuffer> | undefined;
  try {
    const aes = await backupKey(passphrase, backup.salt);
    bytes = new Uint8Array(
      await cryptoApi().subtle.decrypt(
        {
          name: "AES-GCM",
          iv: backup.iv,
          additionalData: encoder.encode(JSON.stringify(backup.header)),
          tagLength: 128,
        },
        aes,
        backup.ciphertext,
      ),
    );
    const privateKey = await cryptoApi().subtle.importKey(
      "pkcs8",
      bytes,
      { name: "ECDSA", namedCurve: "P-256" },
      false,
      ["sign"],
    );
    await matches(privateKey, expectedPublicKey);
    const candidate: StoredWalletBrowserKey = {
      id: scopeId(checked),
      version: VERSION,
      scope: checked,
      publicKey: expectedPublicKey,
      privateKey,
      encryptedBackup,
    };
    const winner = await store.insertIfAbsent(candidate);
    if (winner.record.publicKey !== expectedPublicKey)
      return fail(
        "key_conflict",
        "This browser already holds a different wallet key. It has not been replaced.",
      );
    return publicRecord(
      await checkedRecord(winner.record, checked),
      !winner.inserted,
    );
  } catch (error) {
    if (error instanceof WalletBrowserKeyError) throw error;
    return fail(
      "backup_unlock_failed",
      "Could not unlock this backup. Check the passphrase and file.",
    );
  } finally {
    bytes?.fill(0);
  }
}
