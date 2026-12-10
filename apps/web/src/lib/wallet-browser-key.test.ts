import { webcrypto } from "node:crypto";
import { afterEach, beforeEach, expect, it as test, vi } from "vitest";
import {
  createIndexedDbWalletKeyStore,
  ensureWalletBrowserKey,
  getWalletBrowserKey,
  restoreWalletBrowserKey,
  signWalletBody,
  type StoredWalletBrowserKey,
  type WalletBrowserKeyStore,
  type WalletBrowserKeyScope,
} from "./wallet-browser-key";

const scope: WalletBrowserKeyScope = {
  origin: "https://staging.getazums.com",
  userId: "11111111-1111-4111-8111-111111111111",
  organizationId: "22222222-2222-4222-8222-222222222222",
  enrollmentId: "33333333-3333-4333-8333-333333333333",
};
const phrase = "independent customer backup phrase";
// These new tests run the full 600k-iteration KDF on a shared local machine.
// Keep their resource bound explicit without weakening cryptographic work.
const it = (name: string, work: () => Promise<void>) =>
  test(name, work, 20_000);
class MemoryStore implements WalletBrowserKeyStore {
  records = new Map<string, StoredWalletBrowserKey>();
  async get(id: string) {
    const value = this.records.get(id);
    return value ? structuredClone(value) : undefined;
  }
  async insertIfAbsent(record: StoredWalletBrowserKey) {
    const existing = this.records.get(record.id);
    if (existing) return { record: structuredClone(existing), inserted: false };
    this.records.set(record.id, structuredClone(record));
    return { record: structuredClone(record), inserted: true };
  }
}
beforeEach(() => {
  vi.stubGlobal("crypto", webcrypto);
  vi.stubGlobal("location", { origin: scope.origin });
  vi.stubGlobal(
    "fetch",
    vi.fn(() => {
      throw Error("No network expected");
    }),
  );
});
afterEach(() => vi.unstubAllGlobals());

it("requires the actual browser origin and rejects empty scope identities", async () => {
  const store = new MemoryStore();
  vi.stubGlobal("location", undefined);
  await expect(
    ensureWalletBrowserKey(scope, phrase, { store }),
  ).rejects.toMatchObject({ code: "invalid_scope" });
  vi.stubGlobal("location", { origin: scope.origin });
  await expect(
    ensureWalletBrowserKey(
      { ...scope, enrollmentId: "00000000-0000-0000-0000-000000000000" },
      phrase,
      { store },
    ),
  ).rejects.toMatchObject({ code: "invalid_scope" });
  expect(store.records.size).toBe(0);
});

async function verify(publicKey: string, signature: string, body: string) {
  const key = await webcrypto.subtle.importKey(
    "raw",
    Buffer.from(publicKey, "hex"),
    { name: "ECDSA", namedCurve: "P-256" },
    false,
    ["verify"],
  );
  return webcrypto.subtle.verify(
    { name: "ECDSA", hash: "SHA-256" },
    key,
    Buffer.from(signature, "base64url"),
    new TextEncoder().encode(body),
  );
}

it("persists only a nonextractable private CryptoKey and encrypted backup before returning its public identity", async () => {
  const store = new MemoryStore();
  const result = await ensureWalletBrowserKey(scope, phrase, { store });
  expect(result.public_key).toMatch(/^04[0-9a-f]{128}$/);
  expect(result.compressed_public_key).toMatch(/^0[23][0-9a-f]{64}$/);
  expect(result.compressed_public_key.slice(2)).toBe(
    result.public_key.slice(2, 66),
  );
  expect(result.reused).toBe(false);
  expect(Object.keys(result).sort()).toEqual([
    "compressed_public_key",
    "encrypted_backup",
    "public_key",
    "reused",
  ]);
  const saved = Array.from(store.records.values())[0]!;
  expect(saved.privateKey.extractable).toBe(false);
  expect(saved.privateKey.usages).toEqual(["sign"]);
  await expect(
    webcrypto.subtle.exportKey(
      "pkcs8",
      saved.privateKey as webcrypto.CryptoKey,
    ),
  ).rejects.toThrow();
  const backup = JSON.parse(result.encrypted_backup);
  expect(backup.header).toMatchObject({
    version: 1,
    kdf: "PBKDF2-SHA256",
    cipher: "AES-256-GCM",
    iterations: 600000,
    scope,
    public_key: result.public_key,
  });
  expect(Buffer.from(backup.header.salt, "base64url")).toHaveLength(16);
  expect(Buffer.from(backup.header.iv, "base64url")).toHaveLength(12);
  expect(backup.ciphertext).toMatch(/^[A-Za-z0-9_-]+$/);
  expect(result.encrypted_backup).not.toContain(phrase);
  expect(fetch).not.toHaveBeenCalled();
});

it("reuses the same durable key and original backup after response loss without generating a replacement", async () => {
  const store = new MemoryStore();
  const first = await ensureWalletBrowserKey(scope, phrase, { store });
  const generate = vi.spyOn(webcrypto.subtle, "generateKey");
  const again = await ensureWalletBrowserKey(
    scope,
    "another phrase does not replace it",
    { store },
  );
  expect(again).toEqual({ ...first, reused: true });
  expect(generate).not.toHaveBeenCalled();
  expect(store.records.size).toBe(1);
  generate.mockRestore();
});

it("concurrent setup retains exactly one public identity and never replaces the winner", async () => {
  const store = new MemoryStore();
  const results = await Promise.all([
    ensureWalletBrowserKey(scope, phrase, { store }),
    ensureWalletBrowserKey(scope, "another independent phrase", { store }),
  ]);
  expect(results[0]!.public_key).toBe(results[1]!.public_key);
  expect(results[0]!.encrypted_backup).toBe(results[1]!.encrypted_backup);
  expect(results.filter((value) => value.reused)).toHaveLength(1);
  expect(store.records.size).toBe(1);
});

it("signs the exact original UTF8 bytes as canonical base64url raw64 without normalizing JSON", async () => {
  const store = new MemoryStore();
  await ensureWalletBrowserKey(scope, phrase, { store });
  const body =
    ' { "purpose" : "AZUMS_BROWSER_KEY_REGISTRATION_V1", "label":"naïve 😀" }\n';
  const result = await signWalletBody(scope, body, { store });
  expect(result.signature).toMatch(/^[A-Za-z0-9_-]{86}$/);
  expect(Buffer.from(result.signature, "base64url")).toHaveLength(64);
  expect(Buffer.from(result.signature, "base64url").toString("base64url")).toBe(
    result.signature,
  );
  expect(await verify(result.public_key, result.signature, body)).toBe(true);
  expect(
    await verify(
      result.public_key,
      result.signature,
      JSON.stringify(JSON.parse(body)),
    ),
  ).toBe(false);
  expect(fetch).not.toHaveBeenCalled();
});

it("restores the same private identity from an encrypted backup into a fresh browser store", async () => {
  const original = new MemoryStore();
  const result = await ensureWalletBrowserKey(scope, phrase, {
    store: original,
  });
  const recovered = new MemoryStore();
  const restored = await restoreWalletBrowserKey(
    scope,
    result.public_key,
    result.encrypted_backup,
    phrase,
    { store: recovered },
  );
  expect(restored.public_key).toBe(result.public_key);
  expect(restored.reused).toBe(false);
  expect(
    Array.from(recovered.records.values())[0]!.privateKey.extractable,
  ).toBe(false);
  const signed = await signWalletBody(scope, "restore proof", {
    store: recovered,
  });
  expect(
    await verify(result.public_key, signed.signature, "restore proof"),
  ).toBe(true);
});

it("rejects a wrong passphrase and damaged ciphertext without saving any replacement key", async () => {
  const original = new MemoryStore();
  const result = await ensureWalletBrowserKey(scope, phrase, {
    store: original,
  });
  const fresh = new MemoryStore();
  await expect(
    restoreWalletBrowserKey(
      scope,
      result.public_key,
      result.encrypted_backup,
      "wrong backup passphrase",
      { store: fresh },
    ),
  ).rejects.toMatchObject({ code: "backup_unlock_failed" });
  const damaged = JSON.parse(result.encrypted_backup);
  damaged.ciphertext =
    (damaged.ciphertext.startsWith("A") ? "B" : "A") +
    damaged.ciphertext.slice(1);
  await expect(
    restoreWalletBrowserKey(
      scope,
      result.public_key,
      JSON.stringify(damaged),
      phrase,
      { store: fresh },
    ),
  ).rejects.toMatchObject({ code: "backup_unlock_failed" });
  expect(fresh.records.size).toBe(0);
});

it("authenticates scope/public headers and rejects repackaging a backup for another account", async () => {
  const store = new MemoryStore();
  const result = await ensureWalletBrowserKey(scope, phrase, { store });
  const other = {
    ...scope,
    organizationId: "44444444-4444-4444-8444-444444444444",
  };
  const fresh = new MemoryStore();
  await expect(
    restoreWalletBrowserKey(
      other,
      result.public_key,
      result.encrypted_backup,
      phrase,
      { store: fresh },
    ),
  ).rejects.toMatchObject({ code: "backup_identity_mismatch" });
  const tampered = JSON.parse(result.encrypted_backup);
  tampered.header.scope = other;
  await expect(
    restoreWalletBrowserKey(
      other,
      result.public_key,
      JSON.stringify(tampered),
      phrase,
      { store: fresh },
    ),
  ).rejects.toMatchObject({ code: "backup_unlock_failed" });
  const publicOther = await ensureWalletBrowserKey(scope, phrase, {
    store: new MemoryStore(),
  });
  tampered.header.scope = scope;
  tampered.header.public_key = publicOther.public_key;
  await expect(
    restoreWalletBrowserKey(
      scope,
      publicOther.public_key,
      JSON.stringify(tampered),
      phrase,
      { store: fresh },
    ),
  ).rejects.toMatchObject({ code: "backup_unlock_failed" });
  expect(fresh.records.size).toBe(0);
});

it("never overwrites a different existing key during recovery", async () => {
  const first = await ensureWalletBrowserKey(scope, phrase, {
    store: new MemoryStore(),
  });
  const target = new MemoryStore();
  const other = await ensureWalletBrowserKey(scope, phrase, { store: target });
  await expect(
    restoreWalletBrowserKey(
      scope,
      first.public_key,
      first.encrypted_backup,
      phrase,
      { store: target },
    ),
  ).rejects.toMatchObject({ code: "key_conflict" });
  expect(
    (await getWalletBrowserKey(scope, { store: target }))!.public_key,
  ).toBe(other.public_key);
});

it("keeps keys isolated by current origin, user, organization and enrollment", async () => {
  const store = new MemoryStore();
  await ensureWalletBrowserKey(scope, phrase, { store });
  for (const field of ["userId", "organizationId", "enrollmentId"] as const) {
    const other = { ...scope, [field]: "55555555-5555-4555-8555-555555555555" };
    expect(await getWalletBrowserKey(other, { store })).toBeUndefined();
    await expect(
      signWalletBody(other, "body", { store }),
    ).rejects.toMatchObject({ code: "key_missing" });
  }
  await expect(
    getWalletBrowserKey(
      { ...scope, origin: "https://another.getazums.com" },
      { store },
    ),
  ).rejects.toMatchObject({ code: "invalid_scope" });
});

/** Minimal isolated IndexedDB event fixture, not a hosted-browser certification. */
function indexedFixture() {
  const records = new Map<string, StoredWalletBrowserKey>();
  const pending: {
    complete: () => void;
    abort: () => void;
    mode: IDBTransactionMode;
    durability: unknown;
  }[] = [];
  const db = {
    objectStoreNames: { contains: () => true },
    close: vi.fn(),
    onversionchange: null,
    transaction: (
      _table: string,
      mode: IDBTransactionMode,
      options?: unknown,
    ) => {
      let candidate: StoredWalletBrowserKey | undefined;
      const tx = {
        oncomplete: null as null | (() => void),
        onerror: null as null | (() => void),
        onabort: null as null | (() => void),
        objectStore: () => ({
          get: (id: string) => {
            const request = {
              result: records.get(id),
              onsuccess: null as null | (() => void),
            };
            queueMicrotask(() => request.onsuccess?.());
            return request;
          },
          add: (record: StoredWalletBrowserKey) => {
            candidate = structuredClone(record);
            return {};
          },
        }),
      };
      pending.push({
        mode,
        durability: options,
        complete: () => {
          if (candidate) records.set(candidate.id, candidate);
          tx.oncomplete?.();
        },
        abort: () => tx.onabort?.(),
      });
      return tx;
    },
  };
  const factory = {
    open: () => {
      const request = {
        result: db,
        onsuccess: null as null | (() => void),
        onerror: null,
        onblocked: null,
        onupgradeneeded: null,
      };
      queueMicrotask(() => request.onsuccess?.());
      return request;
    },
  } as unknown as IDBFactory;
  return { factory, pending, records };
}

it("awaits IndexedDB transaction completion rather than the earlier successful request", async () => {
  const original = new MemoryStore();
  await ensureWalletBrowserKey(scope, phrase, { store: original });
  const saved = Array.from(original.records.values())[0]!;
  const fixture = indexedFixture();
  const store = createIndexedDbWalletKeyStore(fixture.factory);
  let resolved = false;
  const insertion = store.insertIfAbsent(saved).then((value) => {
    resolved = true;
    return value;
  });
  await vi.waitFor(() => expect(fixture.pending).toHaveLength(1));
  expect(resolved).toBe(false);
  expect(fixture.records.size).toBe(0);
  expect(fixture.pending[0]!.durability).toEqual({ durability: "strict" });
  fixture.pending[0]!.complete();
  expect((await insertion).inserted).toBe(true);
  expect(resolved).toBe(true);
  const stored = Array.from(fixture.records.values())[0]!;
  expect(stored.privateKey.extractable).toBe(false);
  await expect(
    webcrypto.subtle.exportKey(
      "pkcs8",
      stored.privateKey as webcrypto.CryptoKey,
    ),
  ).rejects.toThrow();
  let readResolved = false;
  const reading = store.get(saved.id).then((value) => {
    readResolved = true;
    return value;
  });
  await vi.waitFor(() => expect(fixture.pending).toHaveLength(2));
  expect(readResolved).toBe(false);
  fixture.pending[1]!.complete();
  expect((await reading)!.publicKey).toBe(saved.publicKey);
});

it("holds an aborted IndexedDB write without reporting a durable key", async () => {
  const original = new MemoryStore();
  await ensureWalletBrowserKey(scope, phrase, { store: original });
  const saved = Array.from(original.records.values())[0]!;
  const fixture = indexedFixture();
  const store = createIndexedDbWalletKeyStore(fixture.factory);
  const insertion = store.insertIfAbsent(saved);
  const rejected = expect(insertion).rejects.toMatchObject({
    code: "storage_unavailable",
  });
  await vi.waitFor(() => expect(fixture.pending).toHaveLength(1));
  fixture.pending[0]!.abort();
  await rejected;
  expect(fixture.records.size).toBe(0);
});
