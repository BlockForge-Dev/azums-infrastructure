// In-memory request commitments survive form/page changes without storing payloads,
// signing material or credentials. The backend remains authoritative across reloads.
export class PendingRequests {
  private entries = new Map<string, string>();
  async fingerprint(
    org: string,
    operation: string,
    params: unknown,
    body: unknown,
  ): Promise<string> {
    const canonical = (v: unknown): unknown =>
      Array.isArray(v)
        ? v.map(canonical)
        : v !== null && typeof v === "object"
          ? Object.fromEntries(
              Object.entries(v)
                .sort(([a], [b]) => a.localeCompare(b))
                .map(([k, value]) => [k, canonical(value)]),
            )
          : v;
    const bytes = new TextEncoder().encode(
      JSON.stringify(canonical([org, operation, params, body])),
    );
    return Array.from(
      new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
      (b) => b.toString(16).padStart(2, "0"),
    ).join("");
  }
  original(fingerprint: string): string | undefined {
    return this.entries.get(fingerprint);
  }
  retain(fingerprint: string, identity: string) {
    this.entries.set(fingerprint, identity);
  }
}
