# Frontend integration security risks and approval gates

> Implementation update, 17 November 2026: the user authorized integration. This document retains the pre-integration audit/design snapshot; see [current implementation and acceptance status](frontend-integration-status.md).

**17 November 2026 - audit findings and required controls, not an independent security certification.**

Scope is the untouched Lovable export and existing Rust baseline 7382b394fef1a5375b1d04d7d2815fed6530edf5. The export currently runs on mock data; risks below describe what becomes unsafe if it is connected or exposed without remediation. No exploit against a live financial service is claimed. Backend contracts, state machines, custody boundaries, existing databases and real-money-disabled state must remain intact.

See [audit evidence](frontend-integration-audit.md), [actual API mapping](frontend-api-mapping.md) and [integration/acceptance plan](frontend-integration-plan.md). The user's explicit review requirement blocks implementation/merge; the existing M34 DO_NOT_ENABLE_LIVE decision and deferred specialist/provider/hosted gates remain open.

## Risk register

| ID / priority | Evidence and failure mode | Required control / acceptance evidence |
| --- | --- | --- |
| R01 Critical before financial wiring: false success | azums-mock.ts changes unknown wallets, CCTP mint state, outcome evidence, case resolution and invoice-paid state in memory. PreviewProvider always uses it. | Connected build must not import the mock adapter. Render only authoritative backend state/provenance; no optimistic financial success or mock fallback. Tests make an acknowledged/timeout request remain unknown until original evidence arrives. |
| R02 Critical: amount/unit confusion | azums-client.ts formatMinor/parseMinorFromMajor assume cents; tokens use six decimals, SOL nine, ETH eighteen. Gas mocks use monthly USD instead of daily native units. | Asset/version/unit-tagged raw strings, strict exact parsing and separate formatters/forms. Verify microtokens, >2^53, schema limits, excess precision, changed asset, tax/credits and mixed units. Raw 1000000 tokens must display 1.000000, not 10,000.00. |
| R03 Critical before payer exposure: false destination/QR/payment | pay/$linkId.tsx uses sample addresses, seeded SVG art, fixed expiry, mock lookup and Verified on-chain footer. Backend PublicCheckout mandates null address/QR and false live flags. | No receive/send/QR control while unsupported. Only backend-issued tokens and minimal public payload; backend server time/state. Future genuine QR must encode/decode the approved backend payment payload exactly. No sample address, invented address, client-paid transition or clock-only expiry decision. |
| R04 High: authentication/tenant bypass in UI integration | None of the 16 route files guards identity; hardcoded workspace/profile; global fixture provider. | Real Rust session/MFA flow, validated membership selection, backend enforcement on every call, context-specific queries/cache. Anonymous/private data and tampered/foreign tenant IDs must fail, including direct HTTP requests. Route guards supplement backend checks. |
| R05 High: service credential confused with human authority | Existing server SDK requires a service key and rejects browsers; important mutations are MFA-human-only/non-delegable. | No key/token/password/signing secret in VITE variables, bundle, URL, storage, SSR data or shared renderer credential. Never inject a privileged bearer on behalf of the browser. Request-scoped human cookies preserve caller identity. |
| R06 High: blind duplicate execution | Mock idempotency maps ignore changed bodies; React/query retries or fresh keys could duplicate intents after interruption. | Per-operation stable key and immutable draft/body binding; no automatic mutation retries/reconciliation. Treat interrupted writes as potentially unknown; lookup original resource/attempt before any separately authorized next action. Preserve Rust revision/budget/dispatch controls and original event identities. |
| R07 High before hosting: Origin/cookie mismatch | Rust Config permits loopback HTTP only. Current session cookies lack Secure; host-only cookies cross local ports. Staging/production profiles reject runtime activation. | Initially use reviewed same-origin loopback topology. Separate HTTPS-origin/Secure-cookie/proxy/environment review before public deployment. Never strip/fake Origin, broaden CORS, share environment cookies or make production a UI setting. |
| R08 High: SSR/CDN cache and logging leakage | router.tsx creates per-request QueryClient, but error-capture.ts has shared lastCapturedError/cause strings. Optional Lovable hooks include raw path/error serialization. | Keep request-scoped caches/log context; exclude cookies, issued credentials, MFA/recovery and customer proofs from hydration/logs. Disable or redact preview instrumentation in a verified production build. Redact public token paths; no-store/no-referrer and CDN bypass for private/API/payer responses. Concurrency tests must not cross users/orgs. |
| R09 High: permission translation errors | Finance UI suggests policies/treasury edits, but management is owner/admin; approve/clear/recovery actions have additional gates. Mock maker/checker differs from Rust payout policy; risk review is explicitly independent. | Map actual scopes AND module roles/human requirements. Do not assert universal two-person payout enforcement from browser code. Test all seven roles, API-key issuer changes, MFA absence, signer/fee separation and independent risk review. Stronger policies need backend approval. |
| R10 High: missing backend capability hidden by fabricated data | Wallet balance/address absent; global valuation/feed, link toggle, reject, arbitrary receiver, guardian recovery and staff API not present. | Mark missing capabilities unavailable with their reason. No browser RPC, replacement DB, local financial ledger, new Node payment engine or substitute success endpoint. Separately approve each backend/provider extension. |
| R11 High: collapsed finality/fulfillment/recovery | Lovable badges and evidence booleans omit raw fixture uncertainty, holds, revisions, source state, customer-ledger assertion and issuer as-of limits. | Preserve separate raw states and trust dimensions. Partial/overpaid/late/wrong-asset/reorg/unknown remain visible. Operational case closure cannot release financial uncertainty or prove customer credit. Never retry a transfer merely because a case closes. |
| R12 High: provider callback and webhook confusion | Billing payment locally flips state; webhook URLs/test events are cosmetic. Real fixture callback uses MAC/timestamp/exact body; receiver currently local_fixture. | Browser cannot call a new Node endpoint that signs a PSP callback or marks paid. Pass callback raw bytes unchanged to Rust; keys stay backend-only. Fixture receiver/control and original delivery replay only; external receiver/test-event support requires separate review, including SSRF and signing scope. |
| R13 High: staff authority invented from tenant admin | No platform/staff role or cross-tenant admin API; M32 CLI has local process authority and unsigned incident records. | Separate restricted admin design only until approved staff authentication/authorization/audit APIs exist. No owner-as-superuser, direct SQL, shell-command HTTP wrapper, universal tenant export or customer signing bypass. Existing support consent remains mandatory. |
| R14 Medium/high: CSP/asset/deployment mismatch | Rust CSP denies inline scripts/styles; Start emits hydration scripts; exported components use inline styles and Google Fonts. Default artifact is Worker-targeted; no Node start script. | Use the verified Node target with explicit start command after review. Give UI a reviewed nonce-compatible CSP or remove incompatible behavior; do not weaken API headers or enable blanket unsafe script policies. Self-host/review fonts, test nested routes and legacy/hashed asset precedence. Audit builds are not deployment artifacts. |
| R15 Medium: sensitive export/analytics and completeness | Mock CSV exports, chart Number conversions, invented USD totals and bounded list APIs can misstate financial evidence or execute spreadsheet formulas. | Prefer backend immutable exports; escape CSV formula prefixes and retain source/unit/completeness metadata. No secret/personal-data exports without scope/consent. Exact monetary labels; no global claims from first 100/200 rows. |
| R16 Medium: proxy quotas and client-IP trust | Rust uses ConnectInfo peer for auth/public checkout limits; a proxy combines client peers. Environment trust is not established by forwarded headers. | Explicit trusted-proxy/edge design before exposure; keep limits and test forwarded-header spoofing, shared peers, Retry-After and bounded polling. No disabling quotas or blindly trusting X-Forwarded-For. |
| R17 Medium: dependency/build and regression gates | Lock resolves versions different from manifest ranges; beta Nitro/wrapper target behavior; 259 formatting errors/eight refresh warnings. | Frozen lock/CI versions, review wrapper and supply-chain settings; no casual upgrades or added auth/DB gateway. Fix lint only in an approved frontend change, validate Node artifact, runtime decoders, browser paths and reproducible builds. Existing green mock tests are not integration proof. |

Critical means block the affected connected financial/payer behavior; it is not a claim that the current disconnected preview moved money. Priority for any hosted system remains subject to independent review. No waiver is granted by this document.

## Required security properties

### Identity and tenant separation

Backend membership and current permissions are authoritative, even after the frontend loaded. Service-key access intersects current issuer role, expiry and revocation. MFA cookie rotation remains server-issued. Passwords/TOTP/recovery material are transient, not React-query persisted data. The frontend must handle partial authentication rather than invent a successful user.

Each private query includes principal/physical environment/org context; logout or organization changes cancel/clear data and reject late arrivals. A pending mutation still retains its original org/resource/key even if the user navigates elsewhere. Public routes cannot hydrate private context; /developers public documentation cannot accidentally become a key-management screen.

The existing cookie implementation is local only: HttpOnly/SameSite=Strict/host-only/eight hours, no Secure attribute. Proxying multiple local ports does not isolate cookies. Hosted security is a separate approval gate, not an invitation to weaken Rust Origin or CSRF checks.

### Signing and financial authority

A permitted UI action still requires the same immutable request, expected revision, asset/version, signer binding, exact customer approval and fee policy. Never construct a customer private key, sign an asset transaction server-side, store a seed phrase or implement a new paymaster/treasury engine in React/Start. Existing external fixture protocol signatures are not native chain-signing certification.

Payout approval does not substitute for customer signature. Sponsoring gas does not authorize token principal. A risk clear_fixture review is not legal clearance. A customer ledger acknowledgement is an assertion, not independent proof. Invoice PAID_FIXTURE is not real PSP collection. Retain these distinctions in wording and data types.

### Unknown effects and rollback

HTTP 200/202 alone is not financial completion. HTTP timeout/abort/5xx after a write may leave an effect. No new idempotency key, duplicate create, second burn/mint, wallet recreation or blind webhook replay follows automatically. Backend lookup and recovery preserve original identity and held reservations. Browser optimistic state may show a request pending, never settled/paid/verified without the returned source evidence.

A frontend rollback changes route/assets/renderer version, not the database. Do not reset volumes, normalize applied migration bytes, clear reservations or restore an earlier financial snapshot to hide a UI problem.

Original signed/digest-bound downloads must remain byte-exact. If a spreadsheet-safe view export is offered, label it as a separate derived, unsigned artifact; do not rewrite an authoritative CSV and retain its original signature/hash claim.

### Public checkout contract boundary

The 64-hex public token is a read capability, not authentication for tenant routes or permission to mutate the order. Use credentials=omit. A valid public token intentionally grants its minimal read view even to an anonymous payer or someone signed into another console organization; it never grants private tenant access. Preserve the minimal public schema; no collection/org/private customer references, ciphertext, signing package or session data. Use backend merchant snapshot, exact network/token identity, amount, expiry/server time, state and projection_stale. Cache/log/telemetry rules must prevent token disclosure.

The current schema explicitly disallows a receiving address or QR. A real payment capability requires separate native/provider work and a reviewed contract, with real-money execution still disabled during integration. Frontend implementation acceptance must not silently mark that external gate complete.

## Security acceptance matrix after approval

| Area | Required negative/edge cases | Authoritative evidence |
| --- | --- | --- |
| Auth | Invalid/expired session, email/MFA incomplete, replayed OTP/recovery, logout rotation/revocation, CSRF/Origin mismatch | Rust status, current session/principal; no tenant data in unauthorized HTML/cache |
| Isolation | Two tenants, both physical environments, foreign object IDs, modified URL/header, delayed response after switch | Backend denies foreign read/write; browser cache/SSR output never crosses context |
| Permissions | All seven roles, narrow/revoked/expired key, issuer membership change; finance vs owner/approver actions | Actual backend role/scope/human checks, not disabled-button screenshots |
| Wallets | Duplicate mapping, changed idempotent body, disabled binding, unavailable provider, unknown result | Original wallet/dispatch/receipt; unknown does not automatically resolve |
| Amounts | 0.000001, six decimals, >2^53, maximum raw values, excess decimals, leading zeros/exponents/negative values, USD/native mixed inputs | Registry conversion/schema and original raw strings; no Number-based money |
| Checkout | Partial, overpaid, wrong asset, late/expired funds, pending finality, stale projection, wrong token, clock skew, malformed capability | Public/owned Rust order states and exact allocations; null address/QR honored |
| Payouts/batches | Duplicate/concurrent request, stale revision, invalid signature/provider/asset, fee/policy exhaustion, revoked authority, partial children, lost acknowledgement | Canonical attempt/reservation/signing evidence; no duplicate principal or fake settled label |
| Gas/treasury/CCTP | Expired policy, insufficient modeled reserve, unsupported Base EOA, wrong treasury, USDT CCTP, missing attestation, unknown mint | Native-unit obligations, separate customer approvals and original source/mint identities |
| Risk/outcomes | Self-review, blocked/unavailable override, tampered/customer-only evidence, changed receipt source, ledger dispute | Backend review rejection, distinct trust states and immutable as-of receipt |
| Recovery | Case closure without source resolution, stale action revision, replay without original permission, second transfer after unknown | Case audit plus independent unchanged financial state/held reservation |
| Billing | Exact tax/proration/credit totals, usage replay/concurrency, callback forgery/replay/loss, dunning preserving recovery | Canonical usage/invoice/ledger and authenticated callback; not frontend-paid state |
| Keys/webhooks | Full key in list/cache/logs, fabricated scope, developer managing another key, arbitrary URL, changed replay revision | Issuance-only secret, server revocation and original signed event/delivery |
| Admin | Tenant owner attempting platform reads, staff without consent, global SQL/shell controls, forged role | Unsupported actions remain unavailable; approved future staff API required |
| Transport/SSR | Redirect to another origin, error HTML instead of JSON, cache poisoning, request-global error leak, XSS, external asset/token leakage | Fixed origins, safe errors, CSP/headers, independent request cache and zero secret-bearing telemetry |

These are planned checks, not a claimed executed suite. The audit executed the existing 84 Rust tests, 45 mock/routing tests, strict type/build checks, 66 retained wire-schema checks and read-only finance/migration preservation; see the audit for their limits. New frontend/Rust integration and independent security acceptance remain open.

## Review gate and capability decisions

- [ ] Reviewer approves this audit, mapping, topology, unit model and first implementation scope before application changes.
- [ ] No missing capability is disguised as an existing API or silently dropped from the product.
- [ ] Real balance/address/QR/provider work, hosted origin/cookies/proxy hardening and staff administration each have explicit separate approval and evidence owners.
- [ ] Financial mutations are enabled only module-by-module after contract/permission/sandbox verification; real-money remains disabled.
- [ ] Frontend lint, build, generated types/runtime decoders and meaningful integration/security tests are green before cutover.
- [ ] No module's local/fixture evidence is relabeled native, hosted, independent, commercial or production acceptance.

Security references checked for the plan: [TanStack Start CSRF](https://tanstack.com/start/latest/docs/framework/react/guide/middleware), [request-scoped Query integration](https://tanstack.com/start/latest/docs/framework/react/guide/tanstack-query), [Node hosting](https://tanstack.com/start/latest/docs/framework/react/guide/hosting). These primary sources support framework mechanisms, not an approval of this application.
