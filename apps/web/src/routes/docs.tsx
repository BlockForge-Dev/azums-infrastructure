import { useState } from "react";
import { createFileRoute } from "@tanstack/react-router";
import contract from "../../../../docs/contracts/real-service.openapi.json";
import { PublicHeader, PublicFooter } from "@/components/azums/public-chrome";
export const Route = createFileRoute("/docs")({ component: Docs });
function Docs() {
  const [search, setSearch] = useState("");
  const operations = Object.entries(contract.paths)
    .flatMap(([path, methods]) =>
      Object.entries(methods).map(([method, definition]) => ({
        path,
        method,
        definition,
      })),
    )
    .filter((op) =>
      `${op.path} ${op.method}`.toLowerCase().includes(search.toLowerCase()),
    );
  return (
    <>
      <PublicHeader />
      <main className="mx-auto max-w-5xl px-5 py-12">
        <div className="eyebrow">Developer documentation</div>
        <h1 className="mt-3 text-4xl font-semibold">
          Build against the actual Azums API.
        </h1>
        <p className="my-5">
          Identity and commercial payments use the existing Rust backend and
          PostgreSQL. Wallets, stablecoin checkout, payouts and other financial
          products remain unavailable until genuine providers are connected.
        </p>
        <a
          className="primary-link"
          href="https://app.getazums.com/openapi.json"
        >
          Download current OpenAPI
        </a>
        <section className="panel my-7 p-6">
          <h2>Authentication and payment authority</h2>
          <p>
            Browser sessions require verified email, MFA, tenant permissions and
            secure host-only cookies. Mutations require the exact application
            Origin and X-Azums-CSRF: 1. Production and staging have separate
            data and credentials.
          </p>
          <p>
            Plan purchases require an owner, admin or finance MFA session.
            Supply only the approved plan identifier, catalogue version and
            original Idempotency-Key. Paystack redirects and webhook
            notifications never grant access without server verification.
          </p>
          <p>
            Money is represented as exact integer strings. Plan prices use
            currency minor units, with 100 minor units per major unit for the
            supported currencies. Tokens, when connected, use their own asset
            decimals. Never convert financial values through floating point.
          </p>
          <p>
            Preserve the original request after an uncertain result. No
            automatic recurring charges are enabled in this integration.
          </p>
        </section>
        <label className="connected-form">
          Search API
          <input
            aria-label="Search API"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="billing, organizations, auth"
          />
        </label>
        <p className="my-4">{operations.length} operations</p>
        {operations.map((op) => (
          <details className="panel mb-3 p-4" key={op.method + op.path}>
            <summary>
              <code>
                {op.method.toUpperCase()} {op.path}
              </code>
            </summary>
            <pre>{JSON.stringify(op.definition, null, 2)}</pre>
          </details>
        ))}
      </main>
      <PublicFooter />
    </>
  );
}
