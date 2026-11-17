# Azums frontend integration plan

> Implementation update, 17 November 2026: the user authorized integration. This document retains the pre-integration audit/design snapshot; see [current implementation and acceptance status](frontend-integration-status.md).

**REVIEW REQUIRED - design only, 17 November 2026. Do not import/merge the frontend, modify Rust or execute financial mutations until this packet is reviewed.**

This plan implements one platform: one Rust authorization/financial authority, one existing PostgreSQL system and one customer experience. React/Start is a presentation service, not a second payment engine, auth provider or database. See the [audit](frontend-integration-audit.md), [mapping](frontend-api-mapping.md) and [risks](frontend-security-risks.md).

## Proposed deployment arrangement

Recommend a **separate TanStack Start Node renderer behind the same-origin reverse proxy as Rust**. Private product pages initially load authorized data in the browser, reducing SSR credential/cache complexity. Public website/docs can use SSR. A Node-target build and all 16 original routes were verified in isolation; no service is currently integrated or deployed.

```mermaid
flowchart LR
  B[Browser: one approved origin] --> G[Reverse proxy]
  G -->|UI routes and hashed assets| N[TanStack Start Node renderer]
  G -->|/v1, OpenAPI and SDK: unchanged paths| R[Existing Rust / Axum]
  R --> P[(Existing PostgreSQL)]
  R --> W[Existing workers / fixture adapters]
```

The Node renderer has no database credentials or financial engine. Initial private-data calls go browser -> gateway -> Rust. Any later SSR reads use a fixed trusted internal API origin and request-scoped cookies, never a shared service credential.

### Local topology after approval

Retain public loopback origin `http://127.0.0.1:18080`, which Rust already permits. Let the gateway bind that port and move only the API's published host port to another verified-free loopback port, for example 18083; keep its internal container port, image, database, volumes and configured browser Origin unchanged. Run Start privately on an available loopback port, for example 18150. These are proposed allocations, not current provisioning or authorization to restart services.

An alternative new gateway port requires an explicit matching loopback AZUMS_BROWSER_ORIGIN configuration and a tested rollback. Never strip or fabricate Origin to work around rejection. Cookies are host-scoped, not port-scoped: local/sandbox require distinct backend-selected cookie names and trusted local processes. Their gateways, upstreams, credentials and data contexts stay physically separate; a Sandbox badge is insufficient.

### Route ownership

| Path | Owner / behavior after approved rollout |
| --- | --- |
| /app and /app/* | React authenticated customer routes; add real auth and setup/support/team/batch/control surfaces. |
| /auth/* (proposed UI routes) | React forms calling unchanged /v1/auth/*; no new identity provider. |
| /site, /docs | Public React presentation; no global PreviewProvider or tenant-state hydration. |
| /developers | Preserve public docs compatibility; alias/redirect to /docs when the replacement is ready. It must not expose private key management. |
| /checkout/{token} | Canonical public payer URL returned by Rust. Explicit public layout, no console-auth inheritance. |
| /pay/{token} | Optional compatibility alias to the canonical payer URL; only backend-issued token, not fixture slug. |
| /v1/* | Rust, unchanged method/body/status/headers. API 404/401/403 must never become a React fallback page. |
| /openapi.json, /sdk/{name} | Existing Rust contract/SDK downloads; preserve exact bytes. |
| /assets/app.*, checkout.*, public.css, website.js, developer.js | Explicit legacy Rust asset paths during rollback/coexistence; other hashed React assets to Start. Test collisions and deep-link reloads. |
| /health/live, /health/ready, /v1/system | Existing read-only Rust endpoints; restrict external operational detail as part of hosted review. |
| /jobs, /diagnostics/*, operator interfaces | Keep restricted; never route bootstrap credentials into the browser. |
| / | During migration retain legacy rollback entry; final approved redirect to /app or sign-in/site, with compatibility for existing quickstart links. |

Organize one root router into public and authenticated layouts, with private pages under /app. Do not globally set router basepath=/app and accidentally relocate public payer/site/docs routes. Replace the current pathname-based shell check with explicit route layouts. Any non-nested compatibility routes must be generated normally, not edited in routeTree.gen.ts by hand.

### Hosted arrangement is blocked, not already configured

The current Rust Config accepts only explicit loopback HTTP browser origins and local/sandbox environments. Its local cookies lack Secure; staging/production manifests are disabled. A public HTTPS hostname therefore requires a separately reviewed deployment/security change: exact approved origins, Secure host-only cookie behavior, trusted proxy/client-IP handling, TLS, body limits, cache policy, environment separation and rollback. Do not forward a fabricated loopback Origin or disable the backend check.

A proxy also changes ConnectInfo peer identity: current auth/public-checkout per-peer limits can aggregate behind it. Do not trust arbitrary X-Forwarded-For or disable quotas; approve and test the trust/rate-limiting design before external exposure. The Node renderer receives no SQL, signing, bootstrap or PSP-MAC credentials.

| Alternative | Assessment |
| --- | --- |
| Node Start + same-origin gateway | Recommended; Node build/render proven; retains SSR and one backend. Add a reviewed production start command for .output/server/index.mjs after approval. |
| Cloudflare Worker renderer | Default export build passes, but needs a separate edge-to-private-API/origin/session review. Existing Cloudflare ownership alone establishes none of that. |
| Static SPA served by gateway/Rust | Possible redesign using Start SPA mode, but export is not a drop-in static bundle. Requires build/fallback/auth/public-page/CSP work, and Rust embedding would require approved backend asset changes. Not the initial approach. |

Framework guidance checked on 17 November 2026: [Start hosting](https://tanstack.com/start/latest/docs/framework/react/guide/hosting), [SPA mode](https://tanstack.com/start/latest/docs/framework/react/guide/spa-mode), [routing/layouts](https://tanstack.com/router/latest/docs/routing/routing-concepts). These describe possibilities; the local Node build is the evidence for this export. No configuration was deployed.

## Typed frontend client design - to implement after review

Proposed location: apps/web/src/api/. No client .ts file is added by this deliverable.

1. Generate operation names, inline/named request/response types and metadata from the actual 255-operation M30 OpenAPI. Pin/review generation tooling and keep regeneration reproducible. Preserve operation IDs, status codes, literal null/false capabilities, asset/version and exact numeric-string bounds.
2. Separate session-auth browser transport, anonymous checkout reads and public documentation downloads. The server SDK is not a browser adapter and does not cover all operations. Never embed its API key or bypass its browser restriction.
3. Add runtime decoding for responses, especially the 33 Envelope-only success descriptions. Derive their exact shapes from Rust handlers and retained actual wires. Submit schema-documentation refinement separately for review; no new endpoint or changed financial semantics is implied.
4. Keep wire models distinct from view models. Map snake_case and labels explicitly; retain raw state, revision, provenance, completeness, stale/unknown flags and nullability. No mock-state casts or universal amountMinor field.
5. Maintain an explicit allowed operation list per screen/action. Callback, operator and production-activation operations are not UI payment controls. A TypeScript capability is not a grant of backend authority.

A wallet create adapter must send the actual customer_reference/network_id/binding_id/fixture_scenario shape with Idempotency-Key, then inspect the returned wallet_id and persisted state. It must not serialize the mock's name/network/asset object. An order adapter submits exact decimal amount; a payout submits raw token amount plus a separate native fee ceiling. A fixture provider recipient is not an arbitrary address.

### Session, query and transport policy

- First GET /v1/auth/me with same-origin credentials. Handle anonymous, unverified email, unenrolled/unverified MFA, no organization, suspended organization and active membership distinctly. Login/password success is not completed MFA.
- Use existing register/login/email/MFA/invitation endpoints and Rust Set-Cookie rotations. Keep password, TOTP seed, recovery codes and issued keys transient and out of storage, SSR hydration, error reports and logs. Real mail delivery remains a separate provider gap; do not claim Zoho integration exists.
- Private requests use a fixed same-origin /v1 URL, credentials=same-origin, cache=no-store and redirect=error. Mutations send Content-Type JSON, X-Azums-CSRF: 1, fixed sandbox environment header where used, and per-operation idempotency/revision fields. Never add a service Authorization header to override the human principal.
- Public checkout uses credentials=omit and no tenant headers or customer-session state. Its token is a read capability; apply no-store/no-referrer, redact it from access/error/telemetry logs and avoid third-party assets on payer pages.
- Key queries by principal, physical environment, org UUID, operation/parameters and asset version. Cancel and clear relevant caches on logout/tenant switch. Reject late responses for a previous context. Cancellation cannot prove a financial request had no effect; retain its original identity separately.
- Use per-request QueryClient for SSR, as the export already starts to do. Do not share tenant caches/last errors globally. Initially keep private financial data client-loaded; any SSR forwarding/hydration needs specific tests for request isolation and secret exclusion.
- Classify errors by HTTP status and safe code/request_id/Retry-After. 401 re-authenticates; 403 stops the forbidden action; 404 avoids foreign-object disclosure; 409 refreshes revision without automatic resubmission; 402 preserves recovery/exports while blocking new paid intents; 422 shows bounded validation; 429 honors backoff; transport/5xx after a mutation may mean unknown outcome.
- Disable automatic mutation retries, background reconciliation, fresh-key retries and optimistic financial success. Original identity lookup is an explicit supported action. GET retries may be bounded for transient errors, never an unbounded poll loop or repeated 401/403/404.
- Render loading, empty, unavailable, denied, stale, partial, action-required and unknown states separately. Do not use the last mock value as a failed-fetch fallback. Poll only needed pages with backend limits and server time in mind.

[Start CSRF](https://tanstack.com/start/latest/docs/framework/react/guide/middleware) protects Start server functions, not automatically the Rust API. Preserve both boundaries. [Query SSR guidance](https://tanstack.com/start/latest/docs/framework/react/guide/tanstack-query) requires request-scoped cache handling; it does not certify this application's tenant isolation.

### Exact amount design

Use distinct types for token raw amount + asset/version, token decimal input, USD minor amount, lamports and wei. BigInt is for calculations; JSON carries strings. Parse decimal strings with scale from validated registry/snapshotted metadata: validate canonical input, reject excess precision/exponents/negative or zero values when the operation forbids them, multiply the whole part by 10^decimals and right-pad the fraction. Never round silently or multiply a float.

Examples: token 1 -> raw 1000000; 0.000001 -> raw 1; raw 1000000 -> 1.000000 tokens. USD minor 1000000 -> $10,000.00. SOL lamports and ETH wei must not pass through either token or USD formatters. Render unknown balances as unavailable, not 0. Keep USDC and USDT separate; no USD portfolio total without authoritative valuation. Bounded BPS/chart coordinates can be numbers, but financial tooltips/confirmations use exact source strings.

Test maximum schema/registry limits, values beyond 2^53, one microtoken, empty/invalid/grouped input, changed asset/version and mixed units. The backend's POST O/registry/convert can independently confirm token conversions; it is not an FX or balance service.

## Implementation phases and module acceptance

All unchecked items below are **future integration acceptance**, not results of the mock/baseline checks. The review gate precedes FE-1. Each slice requires its API/permission evidence before enabling any real backend mutation, which remains synthetic-only during integration.

### FE-0 - Approval and containment

- [ ] Review all four documents, the /app URL plan and topology; approve explicit first-slice scope.
- [ ] Keep original ZIP/source, Rust runtime, migrations and original volumes untouched; preserve existing source/release bindings.
- [ ] Create an isolated frontend branch and locked apps/web import after approval; no replacement auth/database or production path.
- [ ] Connected mode cannot import/activate the mock adapter; demo mode, if retained, is explicit, read-only, isolated and visibly synthetic.
- [ ] Set no live enablement, signing/provider secrets or PSP credentials in the renderer/browser. Record unavailable capabilities instead of hiding them.

### FE-1 - Authentication, tenancy and Overview

- [ ] Real login/email/MFA/enrollment/recovery/invitation/logout flows use Rust cookies and session rotations; unauthorized routes disclose no tenant data.
- [ ] Membership/role/permission and organization status come from /auth/me and O; tenant/environment switching clears caches and rejects late responses.
- [ ] Tampered org IDs, revoked membership/key, expired session, CSRF/Origin failures and cross-tenant object reads/writes are denied by Rust.
- [ ] Overview uses scoped backend counts; restricted overview 403 never falls back to broader data or an elevated service key.
- [ ] No invented balance, USD valuation, fixed chart totals or synthetic transaction table appears in connected mode.

### FE-2 - Wallet provisioning and balances

- [ ] Registry identities, signer bindings, capabilities and exact wallet request/response are connected first; customer references stay opaque.
- [ ] Supported provisioning, changed-key conflicts, duplicate mapping, revoked binding, provider outage and original-ID reconciliation preserve queued/unknown states and dispatch count.
- [ ] No customer/private key is generated or uploaded to Azums; connection/approval proofs follow the existing external helper boundary.
- [ ] Wallets and asset positions are distinct; null address and absent balances display unavailable with no fake zero or receiving instruction.
- [ ] **Real balances/addresses remain BLOCKED** until separately approved backend/provider capability exists; this acceptance is not satisfied by fixture provisioning.

### FE-3 - Collections and merchant order management

- [ ] Select/create deposit destination and source stream, register collection, and display movements/unmatched/backfill/source state correctly.
- [ ] Replace the mock invoice form with an approved registration/order/obligation workflow; keep merchant obligations separate from Azums billing.
- [ ] Orders pin asset/version/brand, use exact decimal input and backend expiry; duplicate requests do not create a second order or meter unit.
- [ ] Partial, overpaid, expired, late, wrong-asset, invalidated/review and stale projections remain distinct; no local paid/credited mutation.
- [ ] Webhook state is authoritative and original event identities remain stable through replay. Link toggles remain disabled without a counterpart.

### FE-4 - Payouts and batch transfers

- [ ] Input comes from actual PayoutInput, registry and capabilities, with token raw amount, fixture recipient, native cap and stable idempotency.
- [ ] Human approval, revision/TTL, exact customer proof and separate provider/fee signatures remain distinct backend steps. A browser approval never creates a signature.
- [ ] Test insufficient/expired policy, wrong signer/asset/recipient, tampered proof, revoked authority, limits and creator/approver policy assumptions.
- [ ] Duplicate admissions, lost acknowledgement and unknown outcomes preserve original attempts/holds; no automatic new-key retry or optimistic settled label.
- [ ] Batch creation enforces 50-item/32-KiB limits, independent children, partial success and safe unsigned retry. Generic reject is unavailable unless separately approved.

### FE-5 - Treasury, gas sponsorship and CCTP

- [ ] Treasury registration/ownership challenge, confirmations/rules/proposals/attach/release and original payout links are usable by authorized owners/admins.
- [ ] Preserve MANUAL_SWEEP_ONLY; no automatic delegation, principal ownership or portfolio balance claims.
- [ ] Separate Solana lamports and Base wei/account eligibility; native daily budgets, held/spent/low-water/expiry and global-family halt use exact schemas.
- [ ] Expired policies and unknown actual funding stay visible; UI never renews a policy implicitly or translates monthly USD budgets into native limits.
- [ ] CCTP supports USDC only; source quote/payout approval, attestation, destination mint approval/signature and final recipient verification are distinct.
- [ ] Timeout/reorg/unknown source or mint never causes another burn/mint; EOA gasless, real funding and native execution claims remain disabled.

### FE-6 - Compliance, Verified Outcomes and recovery

- [ ] Backend KYB/risk capabilities and exact dispositions drive UI; independent review cannot clear blocked/unavailable cases or bypass dispatch holds.
- [ ] Outcome allocation/partial/overpayment/late policies, customer acknowledgements, disputes and receipts retain their separate trust dimensions.
- [ ] A customer assertion, signature/digest or displayed evidence checkbox alone cannot prove native settlement or invoice fulfillment.
- [ ] Recovery actions carry expected revision, owner/assignment/source identity and audit note; lookup/replay require source-specific permission.
- [ ] Case resolution is not financial success; no new payout/sweep/CCTP attempt or wallet-key guardian scheme is introduced.

### FE-7 - Billing, subscriptions, API keys and webhooks

- [ ] Catalog/subscription versions, canonical usage, quotas, native costs, exact preview/invoice/credit/tax/ledger/exports match backend records, not client calculations alone.
- [ ] Reconstruct invoice totals and idempotent/concurrent usage accounting; preserve paid history, disputes and recovery/export access during dunning.
- [ ] Collection is asynchronous; callback authentication remains exclusively backend/provider. Unknown/declined/callback-lost/duplicate evidence never becomes client-paid state.
- [ ] Keys are server-issued once, exact scopes/expiry, metadata-only lists, actual revocation/rotation and developer ownership constraints; no secret in storage/SSR/telemetry.
- [ ] Webhook registration/control/replay is fixture-compatible and revision-bound; arbitrary URLs/send-test remain unavailable. Replay preserves event identity and cannot repeat a financial operation.
- [ ] No real PSP/card/payment method or commercial tariff is represented as connected/approved.

### FE-8 - Public website, docs and payer checkout

- [ ] Public copy describes supported asset/path availability honestly; no blanket Base USDT, live CCTP, automatic sweep, certified non-custody or 100% proof claims.
- [ ] Docs/examples match actual organization-scoped methods, bodies, scopes, units and response semantics; preserve OpenAPI/SDK compatibility links.
- [ ] Canonical backend-issued payer tokens resolve without console/session data. Unknown/malformed tokens and inactive-organization links return the documented unavailable behavior; a valid public token works independently of the viewer's console organization. Privacy headers remain correct.
- [ ] Backend time/expiry, pinned merchant/asset, exact remaining/partial/late/overpaid values and stale/review state drive the page; payer click only refreshes.
- [ ] While the current contract returns null/false, display no destination, QR or wallet-send controls. **Genuine payable checkout remains BLOCKED.**
- [ ] If a future approved backend supplies a genuine destination/payment payload, use an actual QR encoder and independently decode/verify network, asset, destination and exact amount. Never use the exported SVG pattern or sample addresses.
- [ ] Public assets have no tenant hydration, cookie/key exposure, token-bearing telemetry or automatic financial mutation.

## Separate restricted internal admin proposal

Propose a distinct private admin application/layout and ingress boundary only after backend staff authority is designed and approved. Reuse Rust identity authority; do not add an auth provider, give Node SQL credentials, or equate tenant admin with platform staff. Network restriction is additional defense, not a substitute for staff RBAC/MFA/audit.

| Area | Existing backend capability | Missing/separate approval |
| --- | --- | --- |
| Organization administration | Current user's memberships, tenant onboarding/team/invitations/status reads; activation always denied | Cross-tenant organization list, suspend/restore, real KYB decisions, staff grants and audited delegated access |
| Incidents | M32 local observe/quarantine/resume/backup/restore and unsigned revision-fenced incident records | Staff incident API, responder authority, durable global financial-write fence and production control model |
| Support | Tenant MFA cases, owner/admin consent, expiring/revocable source export; no impersonation | Staff session/read model and consent enforcement across tenants; no universal export token |
| Compliance | Tenant fixture screenings and independent review; KYB fixture submission | Real vendor/legal approval, staff review authority and cross-tenant access policy |
| Health | Read-only live/ready/system and local operational observations | Authenticated infrastructure telemetry/alert/provider health API and approved disclosures |
| Billing disputes | Tenant owner/admin/finance disputes/credits/collection lookup and immutable ledger | Staff adjudication authority, cross-tenant access, real PSP/bank reconciliation and approval separation |
| Financial exceptions | Original-identity tenant recovery and evidence | No staff mark-paid, force-finalize, bypass-limit, customer-key signing or blindly retry-unknown permission |

Do not wrap operator shell/SQL commands as web endpoints. Existing CLI process authority and a typed actor string are not a staff security model. Until approved APIs exist, the admin interface can be a non-operational design with unavailable states, not fabricated privileged controls.

## Release, test and rollback gates

The audit above records the pre-integration plan. Subsequent implementation and restricted hosted-sandbox evidence are documented in [hosted-sandbox-integration.md](hosted-sandbox-integration.md). Keep executed checks, historical fixture evidence and remaining provider/commercial launch gates distinct.

After review, use dedicated synthetic test identities/cohorts and approved fixture endpoints, without resetting existing volumes. Run Rust tests, generated-contract checks, frontend type/build/lint, endpoint/body/permission tests, browser isolation tests, exact-unit tests and sandbox scenarios per slice. Current baselines are in the audit; new integrated scenarios are **not yet executed**.

The reviewer should see explicit proof for two tenants, all seven roles, both physical environments, revoked/expired credentials, original-identity unknown recovery, exact token/billing amounts, partial checkout and invoice totals. Do not certify absent balances or payable checkout with mocks. Existing 259 formatting errors/eight warnings require an approved frontend-only cleanup before the new gate is green.

Roll back frontend/gateway routing to the retained Rust-served UI and stop the new renderer. Never restore/rewind the financial database to roll back a UI; retain admitted original instructions, idempotency keys, reservations, callbacks and recovery records. Re-check original services and migration checksums. Final cutover requires reviewed functionality/limits, clean builds and separately satisfied hosting/security gates, while real-money execution remains disabled throughout integration.
