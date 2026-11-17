import { useState } from "react";
import { createFileRoute } from "@tanstack/react-router";
import { contract } from "@/api/contract";
import { PublicHeader, PublicFooter } from "@/components/azums/public-chrome";
export const Route = createFileRoute("/docs")({ component: Docs });
function Docs() {
  const [search, setSearch] = useState("");
  const ops = Object.entries(contract.operations).filter(([id, op]) =>
    `${id} ${op.path} ${op.summary}`
      .toLowerCase()
      .includes(search.toLowerCase()),
  );
  return (
    <div>
      <PublicHeader />
      <main className="mx-auto max-w-5xl px-5 py-12">
        <div className="eyebrow">Developer documentation</div>
        <h1 className="mt-3 text-4xl font-semibold">
          Build against the actual Azums API.
        </h1>
        <p className="my-5 text-muted-foreground">
          Rust is the source of truth. Browser sessions require email
          verification, MFA, tenant permissions and CSRF protection. Server
          integrations use separately scoped sandbox API keys. All financial
          execution remains fixture-only.
        </p>
        <div className="flex flex-wrap gap-4">
          <a className="primary-link" href="/openapi.json">
            Download OpenAPI
          </a>
          <a className="secondary-link" href="/sdk/azums-sdk.zip">
            Download server SDK
          </a>
        </div>
        <section className="panel my-7 p-6">
          <h2 className="text-xl font-semibold">Amounts and outcomes</h2>
          <p className="my-3">
            Token values use asset-aware raw integer strings. USDC_SOL, USDT_SOL
            and USDC_BASE use six decimals: 1 token = 1000000 raw units. SaaS
            billing uses USD minor units: $1 = 100. Lamports and wei are
            separate units.
          </p>
          <p>
            Never infer settlement from HTTP success. Preserve original
            Idempotency-Key values, exact revisions, approvals, unknown outcomes
            and provider evidence. Native balances and payable destinations are
            unavailable.
          </p>
        </section>
        <label className="connected-form">
          Search {Object.keys(contract.operations).length} operations
          <input
            aria-label="Search API"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="wallets, payment-orders, recovery…"
          />
        </label>
        <p className="my-4">{ops.length} matching operations</p>
        {ops.map(([id, op]) => (
          <details className="panel mb-3 p-4" key={id}>
            <summary>
              <code>
                {op.method} {op.path}
              </code>
              <span className="block text-muted-foreground">{op.summary}</span>
            </summary>
            <p className="my-3">{op.description}</p>
            <h3>Request schema</h3>
            <pre>{JSON.stringify(op.request, null, 2)}</pre>
            <h3>Successful response schemas</h3>
            <pre>{JSON.stringify(op.responses, null, 2)}</pre>
          </details>
        ))}
        <p className="detail-note">
          LF-normalized schema SHA-256: {contract.sha256}. Envelope-only
          identity responses are decoded from the existing Rust handlers. The
          SDK is server-only; never paste credentials into public documentation.
        </p>
      </main>
      <PublicFooter />
    </div>
  );
}
