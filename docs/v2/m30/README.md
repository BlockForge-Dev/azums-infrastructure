# V2 M30 — Developer platform, public pages and consent-scoped support

Status: LOCAL DEVELOPER/SUPPORT ENGINEERING VERIFIED. Independent developer usability, hosted delivery, real providers, production support and full M30 remain open.

M30 connects the existing product consoles with a typed integration surface and honest public availability information. Roadmap criteria 94–96 require three independent developers to complete wallet/order/receive/payout-or-sweep/invoice workflows, finance/operator transaction visibility, and a website that distinguishes live, beta and roadmap capability. Automated fixtures do not satisfy the independent-developer study.

## Open the product

- Local public capability page: `http://127.0.0.1:18080/site`.
- Developer guide, searchable API reference and help center: `http://127.0.0.1:18080/developers`.
- Actual OpenAPI snapshot: `/openapi.json`; 209 tenant/API paths and 255 operations.
- Download the private, unpublished TypeScript SDK: `/sdk/azums-sdk.zip`.
- In the MFA workspace, open **Developer center** or **Support requests**. The separate sandbox uses port 18090.

The existing dashboard and hosted checkout remain at their original paths. The public pages are buildless, same-origin assets embedded by the Rust API, with the existing forest-green branding, responsive layouts and no external asset or analytics request. No hosted Site, production domain or external support channel is registered or deployed by this slice.

## Integrate with the actual contract

The server-side SDK exposes 148 scoped operations through `AzumsClient.request(operationId, input)`. Generated TypeScript request/response types come from the cumulative M30 OpenAPI snapshot; strict positive and negative type assertions cover network identity, string amounts, required idempotency and exclusion of human invoice closing. The runtime has no external package dependency. TypeScript 5.9.3 is a pinned development tool; the package stays private and unpublished.

Construct the client with an API origin, organization UUID and scoped sandbox API key read from your server's private configuration. HTTP is allowed only on loopback for local fixtures; remote origins require HTTPS. URL credentials, query strings, origin paths, unsafe path identifiers and browser construction are rejected. Credentials are private fields and redacted during serialization. Customer private signing keys, seeds and passwords are not SDK inputs.

Canonical creates require a caller-supplied stable idempotency key. A request sends once, follows no redirects and never retries automatically. Timeout covers headers and body delivery. An interrupted write raises `AzumsTransportError` with `outcomeMayBeUnknown=true`: retain the original key/resource, inspect original state and use the existing recovery contract. An HTTP response is not settlement. `AzumsError` retains sanitized status/code and the server-generated request ID, without raw request/response bodies. Human approval, treasury, billing writes and support consent remain separate MFA actions.

The public quickstart follows provisioned wallet → assigned destination → exact-asset order → retained collection → externally customer-approved payout or manual reviewed sweep → invoice read/export. Operator fixture injection, signer binding and customer-operated protocol approval are explicit prerequisites. The local journey scripts cover Solana USDC, Solana USDT and Base USDC; their elapsed time is automated-run timing, not developer onboarding time or a production benchmark.

The downloadable ZIP is reproducible from a fixed entry order/timestamp and normalized SDK text, including source, declarations, runtime, package manifest and compiler lockfile. Private local tooling, node_modules and type-test execution files are excluded. The served ZIP and browser download are checked against the repository bytes. See the [SDK guide](../../../sdk/typescript/README.md).

## Trace a transaction

`GET /v1/organizations/{org}/developer/overview` returns tenant-bound retained resource counts, not success or activation claims. It requires organization, wallet, order, collection, payout and billing read scopes; a partial service key cannot infer counts for another product. `GET /developer/transactions/{id}` links an original payout with retained M29 native-cost events, treasury proposal IDs and recovery case IDs. It requires `organization:read` and `payouts:read`; existing role, key, expiry and revocation rules still apply.

Lamports/wei and exact raw token amounts stay separate. Native costs may await reconciliation; an empty cost list is not proof of zero actual network fees. Treasury linkage does not certify actual treasury movement. This read-only view cannot sign, transfer, release holds, credit principal or rewrite fulfillment. It fails beyond a complete local bound of 100 linked cost, treasury or recovery records instead of silently truncating.

## Support with explicit consent

All seven roles can read tenant support metadata with `support:read`; owner, admin, developer, operator and finance MFA humans can open requests and append administrative actions. Scoped API keys are read-only. One new service-key read scope brings the total to 27; `support:write`, `billing:write` and `payouts:approve` are not service-key scopes.

Requests bind a wallet, order, payout, sweep, infrastructure invoice or recovery UUID to a minimal server-built source snapshot, its SHA-256, creator and server request ID. Stable create keys replay the original case and reject changed input. Notes are short and common credential patterns are rejected. There are no attachments, document uploads or private-key inputs; this is not a general data-loss-prevention guarantee.

Owner/admin MFA consent permits a case-specific immutable package download for 1–3600 seconds. Every export rechecks current caller authority, expiry, revocation and the grantor's current owner/admin membership and MFA setup. Consent cannot be extended or repurposed; revocation is terminal. The package has no raw signed envelope or signing key and grants no staff session, impersonation or financial authority. Revocation prevents another download; it cannot recall a file already downloaded or shared. Grant, revoke, export and administrative case actions append attributable support/audit events.

`OPEN`, `WAITING_CUSTOMER` and `CLOSED` are administrative states. Closing a case does not establish financial resolution or alter its source; a closed case cannot be reopened or receive new consent. Open a new case when needed. Original snapshots and consent packages remain immutable and are explicitly as-of, not current truth. Staff access, external email delivery and a response SLA remain disabled. An owner may share a package only through a separately approved channel; no message is sent by this milestone.

New migration 25 adds three support tables and retention/consent guards. Earlier migrations 1–24 remain exact bytes. No new worker, asset-signing key, customer custody, paid provider or production feature is added. Local bounds are 200 support requests, 200 consent records per case and 500 events per case, with complete-list failure beyond those bounds.

## Validate

```powershell
python tools/generate_v2_m30.py
node .local/dx/node_modules/typescript/lib/tsc.js -p sdk/typescript/tsconfig.json
node .local/dx/node_modules/typescript/lib/tsc.js --strict --target ES2022 --module NodeNext --moduleResolution NodeNext --noEmit sdk/typescript/src/typecheck_examples.ts
python tools/check_v2_m30_contract.py
node tools/check_v2_m30_sdk.mjs
python tools/check_v2_m30.py
python tools/check_v2_m30_schema.py
node tools/check_v2_m30_browser.cjs
```

Install the pinned SDK compiler with `npm ci --prefix sdk/typescript --ignore-scripts` and substitute its compiler path if the ignored local DX tool directory is absent. The public quickstart/help text, generated types and actual API wires are checked together. Browser checks cover keyboard focus, headings/labels/landmarks, mobile overflow, read-only auditor controls, tenant resets, original package downloads, consent revocation/actual expiry, CSP and absence of external requests. This targeted check is not a comprehensive accessibility certification.

## Observed local validation

84 Linux Rust unit tests pass and all 153 copied application, migration, contract, SDK and manifest inputs match the final test image by raw SHA-256. Seventeen M30 API groups, ten rendered public/MFA browser groups and seven SDK transport groups pass. Selected M07 IAM and M29 billing/recovery regressions bring the observed total to 77 SDK/API/browser groups. Actual wire schemas, immutable snapshot/export digests, exact ZIP download bytes, strict TypeScript type assertions, formatting, Clippy, refreshed Rust/npm audits and credential/key scans pass.

Both separate environments run the same checked M30 runtime: fourteen services and 25 exact-checksummed migrations each. Pre-activation archives have valid PostgreSQL catalogs; restore was not exercised. Public desktop/mobile and support screenshots were inspected. Local CI configuration is updated; a hosted CI run is not claimed.

Evidence: [API checks](../../../evidence/v2/m30/api-checks.json), [SDK transport checks](../../../evidence/v2/m30/sdk-checks.json), [actual journey/support wires](../../../evidence/v2/m30/developer-scenarios.json), [browser checks](../../../evidence/v2/m30/browser/browser-checks.json), [Linux source/tests](../../../evidence/v2/m30/rust-tests.json), [engineering checks](../../../evidence/v2/m30/engineering-checks.json) and [release binding](../../../evidence/v2/m30/release.json). The annotated local tag is `v2-m30-fixture-local-v0.1.0`; no remote publication or independent attestation is implied.

## Acceptance boundary

The [usability study protocol](usability-study.md) records zero independent participants. Three scripted asset journeys are engineering evidence only. The <90-minute target, independent accessibility review, deployed website/portal, customer support responders and hosted CI are not verified by local fixtures. Real signing, chain, risk, PSP, finance, legal and security gates remain open. See [support operations runbook](runbook.md).

Next engineering milestone: **M31 — independent signing, treasury, product and billing security assessment**. Preparation can be implemented locally; an internal test cannot become the required independent report.
