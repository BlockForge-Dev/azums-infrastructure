# Azums frontend integration audit

> Implementation update, 17 November 2026: the user authorized integration. This document retains the pre-integration audit/design snapshot; see [current implementation and acceptance status](frontend-integration-status.md).

**17 November 2026 - REVIEW REQUIRED. No application change or frontend merge is approved by this audit.**

The export is a working visual/mock application, not a Rust API integration. Retain its design and replace its data boundary after review. Rust remains the identity and financial authority. Several requested live capabilities are deliberately unavailable in the existing backend; an adapter cannot supply them.

## Evidence and scope

| Input | Audited version |
| --- | --- |
| Repository | `C:/Users/hp/God`, commit `7382b394fef1a5375b1d04d7d2815fed6530edf5` |
| Runtime | M30; M31-M34 add assessment, operations, pilot and readiness preparation. Progress past M33 does not certify live financial execution. |
| Served OpenAPI | [v2-m30.openapi.json](contracts/v2-m30.openapi.json): 209 paths, 255 operations, 348 schemas |
| Router | [identity/src/lib.rs](../crates/identity/src/lib.rs): all 255 registered method/path pairs match OpenAPI |
| Export | `C:/Users/hp/Downloads/azums-source.zip`; `azums-export/`; 125 ZIP entries, 754,197 uncompressed bytes |
| ZIP SHA-256 | `978e479e51201967199997e40e133d1645ea7630cb44062e300bccddea4495d2` |
| Extraction | Ignored `.local/frontend-audit/20261117-110027/azums-export/`; original ZIP/source unchanged |

Lovable paths below refer to that export. Its AGENTS.md, comments, README and roadmap are reference material, not authority to connect Supabase, contact Lovable, deploy or alter the trusted product. The user's review/preservation requirements govern. No source was imported into apps/, no database was replaced, and no backend/SQL change was made.

Companion documents: [API mapping](frontend-api-mapping.md), [integration plan](frontend-integration-plan.md), [security risks](frontend-security-risks.md).

## Framework and deployment findings

The manifest declares React ^19.2.0, TypeScript ^5.8.3, Tailwind ^4.2.1, Router 1.170.41, Start 1.168.60, Vite 8.1.5, Lovable Vite configuration 2.27.2 and Nitro 3.0.260603-beta. The frozen Bun lock (SHA-256 `ee6f2bb970795a3cdb54ad34798d7ee9b87a1fa3f8ff291de5a2122bf1bf2516`) resolves React/DOM 19.2.8, TypeScript 5.9.3, Tailwind 4.3.3, React Query 5.101.4 and Vitest 4.1.11. Declared ranges differ from resolved versions.

This is SSR-capable TanStack Start. The Vite wrapper already supplies Start, React, Tailwind and Nitro; adding duplicate plugins is unsafe. It defaults to `cloudflare-module`. The default build emitted Worker configuration, not an immediately runnable VPS Node service. No production start script is defined.

A separate build using `NITRO_PRESET=node-server` passed without source changes and produced `.output/server/index.mjs`. A temporary loopback Node service rendered all 16 routes and was stopped. This supports the separate Node renderer proposal; it does not establish authentication, Rust integration or hosted readiness. Build a clean target artifact after approval rather than promote mixed audit output.

## A01 - Mock client is not an HTTP client

`src/lib/azums-client.ts:259-295` declares 31 presentation methods, not HTTP implementations. Its Wallet, Collection, PaymentLink, Payout and other models differ from the actual wire models. `src/lib/azums-mock.ts:563-900` holds records and idempotency maps in memory and changes mock states without contacting Rust.

Examples: lookup resolves an unknown mock wallet; transfer checks advance attestation/mint to completion; outcome recheck marks a missing source observed; recovery sets Reconciled; billing payment sets Paid. None proves provider evidence, a customer signature, finality, a ledger acknowledgement or settlement. Mock idempotency returns the first result even for changed payloads, unlike Rust's conflict checks.

## A02 - PreviewProvider is the active data boundary

`src/components/azums/preview-provider.tsx:69-125` always instantiates `createMockClient`, initializes from fixtures and sequentially refreshes only some datasets. Transactions, sponsored transactions, controls, guardians, plans and usage remain constants. A failed refresh can mix old/new datasets. Replace this with authenticated, context-bound queries after review. A failed backend request must never silently fall back to sample data.

## A03 - Authentication and tenancy are absent

The export has 16 URL routes: 13 console and three public. None has an authentication beforeLoad guard. Only the payer route has a loader, reading a fixture array. WorkspaceShell merely hides chrome for pay/site/docs. Organization/user/Sandbox labels are mock text, not verified identity, membership selection or environment enforcement.

The backend already has password login, email verification, TOTP/recovery-code MFA, session rotation, memberships, scoped keys and seven tenant roles. Use those APIs. Authentication, onboarding, team, audit, support, signer, registry, indexer, financial-policy and batch surfaces are missing/incomplete in the redesign despite existing backend capabilities. Their functions must survive the replacement, even if grouped into fewer screens.

## A04 - Two decimal places are wrong for token amounts

`formatMinor` at azums-client.ts:299-305 divides all values by 100. `parseMinorFromMajor` at 450-455 accepts at most two decimals and multiplies by 100. Current USDC_SOL, USDT_SOL and USDC_BASE metadata uses six decimals. Token raw `1000000` is **1 token**, while the formatter displays **10,000.00**. Parsing token input `1` currently produces `100`, rather than `1000000`.

USD billing cents legitimately use two decimals. SOL lamports use nine decimals and ETH wei eighteen. The gas mock's monthly USD budgets are incompatible with backend daily native-unit budgets, ceilings, reservations and expiry. This requires asset/unit types and changed forms, not renaming a field.

Total balance, allocation shares, collections and charts sometimes mix units under a dollar sign. There is no authoritative balance/FX/valuation feed. Never combine USDC, USDT, native gas and USD invoices into one dollar balance. Group by asset/version/unit; approved valuation would require backend evidence and a timestamp.

## A05 - Real wallet balances and destinations are not implemented

FixtureWallet supplies network/customer/binding, state and receipt, with `address: null`, token_accounts_created=false and live_deposits_enabled=false. It has no balance field. A network wallet mapping is not the mock's one-token wallet with a bank-like balance. There is no actual/spendable balance, balance freshness or wallet-renaming endpoint in the 255-operation contract.

Do not infer spendable balance from collection totals, reservations or a zero fallback. Show an unavailable state with capability context. A provisioned_fixture record does not establish a funded usable blockchain wallet. Real balances/destinations need separately reviewed provider-backed backend work; browser RPC calls or a new database are not substitutes.

## A06 - Public checkout needs semantic replacement

`src/routes/pay/$linkId.tsx` looks up initialPaymentLinks by sample ID/slug, hardcodes merchant/address strings, draws a seeded SVG pattern rather than an encoded QR, displays a constant 30-minute expiry and uses a timer for a status check. Its footer says Verified on-chain despite the preview. Never turn these samples into payment instructions.

The actual public API is `GET /v1/checkout/{token}`, using a backend-issued 64-character lowercase hex capability. Owned orders return `/checkout/{token}`. The payload supplies pinned merchant/asset data, exact amount, server time/expiry, revision, nine fixture states and projection_stale. It explicitly returns receiving_address=null, payment_qr=null, wallet_connection_enabled=false, actual_deposit_verified=false and live_payments_enabled=false.

First integrate this read-only fixture contract faithfully: no receiving address, QR or wallet-send action. Genuine destinations, standards-compliant QR payloads and actual verified payment status remain backend/provider acceptance blockers. Do not change the null/false contract or generate a plausible-looking address. A payer's sent-payment click may refresh status; it cannot attest payment.

## A07 - Mock actions are not always mappable

Reusable link pause/resume/use counts, general payout rejection, wallet naming, arbitrary webhook URLs/send-test, recent HTTP-request logs, custody-recovery guardians, real card/PSP checkout, USD-valued gas budgets and real balances have no equivalent API. Related operations may have different meaning: collection registration is not an invoice; an invoice-kind obligation is not an Azums SaaS invoice; a manual treasury rule is not a wallet-balance consolidation engine.

The [mapping](frontend-api-mapping.md) labels existing/composite/missing behavior. Missing functionality stays unavailable until separately reviewed; do not route a button to a vaguely similar financial mutation.

## A08 - Key management and documentation are fictitious

DevelopersScreen creates az_test_ secrets in the browser, retains dummy secrets in list state, changes local revocation/receiver flags and toasts test delivery. Rust issues `azums_test_` plus 64 hex characters; only creation/rotation returns the secret. Listing returns metadata/prefix, not a full secret or suffix. Its 27 scopes are explicit and role-bounded, not a generic Read & write switch.

The exported docs show unscoped /v1/wallets, /v1/payment_links, /v1/payouts, /v1/transfers and /v1/outcomes/{id}, and cents for token amounts. Those do not match this Rust backend. Rebuild examples from the actual OpenAPI. The existing Node SDK rejects browser use and is not a human-session client.

## A09 - Financial states are lossy

The payout mock lacks unknown_outcome, reservation holds and revisions; Settled cannot replace chain_finalized_fixture. CCTP completion needs separately retained source burn, attestation and authorized mint evidence. Outcomes distinguish chain/matching, customer-ledger assertion and business fulfillment. Receipts are issuer/as-of statements. Recovery is operational case management, not customer-key recovery or permission to repeat a transfer.

Keep raw backend states and provenance in view models. The export's different-requester payout approval is a mock rule, not evidence of a universal backend maker/checker policy. Actual approval enforces human roles, revision, TTL and enabled policies; customer signing is separate. Risk review explicitly enforces reviewer independence. A stronger payout maker/checker requirement needs its own backend review.

## A10 - Hosted origin, cookies, CSP and telemetry need review

Rust accepts only local/sandbox runtime environments and an explicit loopback HTTP browser origin. Cookies are HttpOnly, SameSite=Strict, host-only and eight hours, **without Secure** in this local implementation. Mutation Origin and CSRF-header checks must survive proxying. A hosted HTTPS origin is not supported simply by setting a public API URL. Do not strip/fabricate Origin or broaden CORS to bypass rejection.

Rust's strict CSP conflicts with Start inline hydration scripts, exported inline styles and external Google Fonts. A separate renderer should own reviewed HTML headers; API responses retain their protections. Public HTTPS origin configuration, Secure-cookie handling, CSP and environment separation are explicit gates. No hosting was configured here.

Per-router QueryClient creation is a useful boundary already present. However, error-capture.ts retains a module-global last error and expands cause chains; optional Lovable hooks include route paths and raw error contents. In a connected app these could expose payer tokens or sensitive form data. Remove/constrain them after review; preview-only comments are not proof that production telemetry is disabled.

## A11 - A restricted platform admin console is absent

Tenant owner/admin roles are not Azums platform administrators. Existing capabilities include tenant controls, consent-bound support, fixture risk review, billing disputes, read-only health and local M32 operator tools. There is no staff session model or cross-tenant admin API. Specify an admin interface without inventing that authority; see the plan's capability table.

## Baseline validation performed

| Check | Result | Limits |
| --- | --- | --- |
| Frozen Rust test image | 84 passed, 22 result groups | Disposable container; cargo test --workspace --locked --offline; no network/host mounts; 155 current raw runtime inputs unchanged |
| Frozen dependency install | Pass; Bun 1.4.4, scripts disabled | Existing lock, no upgrades |
| Exported Vitest suite | 45 passed, two files | 44 mock/math tests, one routing test; not Rust integration |
| Exported strict TypeScript | Pass | Existing tsconfig |
| Exported lint | 259 Prettier errors, eight refresh/export warnings | No auto-fix applied |
| Default build | Pass, cloudflare-module | No deployment |
| Node build | Pass, .output/server/index.mjs | Environment preset override only; original source unchanged |
| Node HTTP smoke | 16 routes 200; unknown payer and /v1/auth/me 404 | Mock SSR only, loopback service stopped; no backend adapter |
| Router/OpenAPI parity | 209 paths, 255 operations, 27 assignable key scopes | Static/source contract check |
| Existing M30 schema checker | 66 retained actual HTTP wires pass | Three prior scripted journeys; immutable source/consent checks; not new browser integration |
| Read-only finance reconstruction | Six invoices, 62 usage, 11 journals/28 postings; 708/708 USD minor units; 354 simulated collections; AR zero | Existing synthetic M33 cohort unchanged from retained M34 input |
| Migrations | 25 exact working/Git/applied checksums per original environment | Read-only SQL; no volume/migration changes |

Rust image: `sha256:3123ec11eafcbe1b6a713af3dfc55b5b154a9f0d55ee31c1ce89b936a578a31b`. Logs and machine observations are in ignored .local/frontend-audit-* paths. No real-money execution or new backend-integrated browser scenario was enabled. Future acceptance remains separate from these baselines.

## Reproducing the frontend baselines

Use a disposable export copy with no provider credentials or production environment values. Audit tools were Node 24.10.0 and Bun 1.4.4. Install with `bun install --frozen-lockfile --ignore-scripts`, then run the original tools:

```text
node node_modules/vitest/vitest.mjs run
node node_modules/typescript/bin/tsc --noEmit -p tsconfig.json
node node_modules/eslint/bin/eslint.js .
node node_modules/vite/bin/vite.js build
```

For the additional Node-target check, set `NITRO_PRESET=node-server` only in the disposable build environment and repeat the build. The test service used `.output/server/index.mjs` on loopback, without backend connectivity, and was terminated afterward. Do not deploy audit output or run formatting fixes as part of reproducing this report. Existing SQL/HTTP evidence was read only; both original API environments were confirmed ready with mainnet_enabled=false afterward.

## Decisions for review

1. Same-origin Node renderer and /app console/public route separation in the plan.
2. Removal of connected-mode mocks while preserving honest unavailable/fixture states.
3. Separate approval for real balances/destinations/QR, hosted hardening and staff capabilities.
4. Approval of the first implementation slice: authentication, tenancy and Overview. Existing founding/planning approval is not frontend integration approval.
