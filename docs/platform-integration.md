# Connected platform: staging integration

The website, customer workspace and restricted staff console use one Rust/Axum API and the existing PostgreSQL database. The React/TanStack renderer supplies presentation. Caddy routes same-origin `/v1/*` directly to Rust; browser credentials never pass through the renderer. Production remains a separate deployment and database.

## Entry points and ownership

| Entry | Purpose | Authentication / authoritative records |
| --- | --- | --- |
| `https://staging.getazums.com/site` | Public website, products, documentation and proposed pricing | Public Rust pricing and OpenAPI; navigation to the same deployment's `/app` |
| `https://staging.getazums.com/app` | Customer organization workspace | Existing IAM password, email verification, MFA and active organization membership |
| `https://staging.getazums.com/internal` | Restricted staff overview | Separate staff cookie/audience, explicit host grant, existing password and fresh MFA |
| `/internal/providers` | Staff provider checks and shared product availability | Same read-only staff grant; no signing, payments or administrative mutations |
| `/v1/organizations/{org}/integrations` | Customer capability snapshot | `organization:read`, active tenant membership; no provider requests or other tenants' records |
| `/v1/internal/integrations` | Redacted live provider checks plus the same capability snapshot | `internal.overview.read`, staff MFA, active grant and expiry rechecked after provider I/O |

The two new GET endpoints are additive and appear in the real-service OpenAPI contract and generated TypeScript bindings. They cannot enable a provider, unlock an entitlement, provision a wallet or authorize a transfer. No database migration or financial engine change is needed. Staff API keys and customer cookies remain invalid for staff access.

## What the connections view means

Both dashboards read the same Rust capability implementation. `configured` means the private configuration passed its existing parser; it does not assert connectivity. Customer reads return `not_checked` without generating external requests. Opening the staff view or explicitly refreshing checks both Alchemy test network identities, the Turnkey platform principal's non-root identity, and Paystack test API access. Each probe has an eight-second bound; concurrent requests share a single probe and statuses are cached for sixty seconds. Provider errors and raw responses are never returned. Staff reads are rate limited and audited. Background session checks do not repeat provider probes. Secrets, service-user IDs, organization IDs, policy IDs, plan codes and provider URLs are absent from the response.

`connected` means only the named read succeeded at `checked_at_epoch`. It is not a WebSocket, payment, provisioning, signing, token-finality or end-to-end workflow test. `limited` and `unavailable` modules carry explicit blockers. Availability is descriptive; existing endpoint permission checks remain authoritative. Losing authentication removes the displayed staff data; customer query keys include user, environment and organization.

The private staging-host command `azums-api integration-status` runs the same redacted Rust probes without obtaining or impersonating a founder session. It makes no database writes and is unavailable in production. Its provider result is evidence of genuine connectivity, separately from positive HTTP staff-authentication tests in isolated PostgreSQL and the founder's own hosted login.

## Existing integrations and remaining gates

| Area | Existing functional binding | Required before enabling more |
| --- | --- | --- |
| Website and identity | Lovable V2 presentation, real catalog/OpenAPI, same-origin workspace navigation, existing identity/team/key management | Complete hosted customer email/MFA journey with a consenting test account; never retrieve founder credentials |
| Alchemy | Genuine Solana Devnet/Base Sepolia identity reads and customer-bound observations | Funded testnet flow, independent settlement evidence and supported token validation before financial use |
| Turnkey | Non-root platform identity and prior unfunded control proof; native enrollment/observation API | Fresh bounded creation permission, customer-owned passkey enrollment and proof of signing/recovery control; do not restore the deleted temporary grant automatically |
| Paystack | Genuine test API, signed transport and six NGN test plans; explicit currency restrictions and reference quotes | Finish and validate the separate recurring lifecycle work, genuine hosted checkout/webhook/invoice scenarios, tariff/cost approval and merchant settlement eligibility |
| Customer financial products | Real records where supported; explicit unavailable states elsewhere | Native collections/checkout destinations, payout dispatch, sponsorship, CCTP and screening adapters with permission and settlement acceptance |
| Staff | Real aggregate counts and redacted provider checks | Organization detail, incidents, support actions, compliance review and billing disputes need separately designed scoped backend capabilities; no prototype privileged endpoint is activated |

The unfinished recurring-billing work in the original worktree is preserved separately; it is not merged or deployed by this connection release. Its reserved migration 31 is not applied. Existing migrations 1Ã¢â‚¬â€œ30 and 32 retain their exact bytes. No fixture financial action is enabled. USDT and every unsupported payment currency remain unavailable. Real-money execution and production collections stay disabled.

## Acceptance checklist

- [x] Contract/router parity and deterministic generated clients pass.
- [x] Rust tests, Clippy, frontend type checking, tests, lint and both release builds pass.
- [x] Isolated PostgreSQL verifies positive staff and customer reads, cross-tenant denial, wrong-audience denial, MFA, revocation and immutable audit.
- [x] Customer capability reads perform zero provider requests; staff status cannot imply financial readiness.
- [x] Desktop/mobile retain Lovable typography and layouts; all website-to-workspace and workspace-to-website links stay in their deployment.
- [x] Staging API rejects anonymous/customer/API-key staff access and anonymous customer capability access.
- [x] Deployed OpenAPI and client assets match the committed release.
- [x] Migration checksums, financial fingerprints, PostgreSQL identity and production containers remain unchanged during activation.
- [x] Actual hosted read-only provider checks are retained separately from UI fixtures and local contract tests.

Hosted positive founder password/MFA entry is a user-device check, not something inferred from anonymous asset tests. A full financial end-to-end acceptance remains open until the gates above are completed.

## Release evidence

Staging runs source `26003279adc121b414cad1cd0a21d494c1a73f3a`; [activation](evidence/platform-integration/deployment.json) and [genuine provider readback](evidence/platform-integration/provider-readback.json) are retained with [local checks](evidence/platform-integration/local-validation.json). Both credential-free website/renderer builds and the Linux Rust image build passed. Changed Rust crates were explicitly cleaned and rebuilt against a recorded dependency-cache seed. No schema or financial-state change was activated.

All four hosted CI workflows were prevented from starting by GitHub account billing/spending restrictions; [annotations](evidence/platform-integration/hosted-ci.json) contain the exact provider message. This is an unresolved hosted gate, not a passing check or evidence of a source test failure. GitHub billing settings were not changed.

[Actual HTTPS browser checks](evidence/platform-integration/hosted-browser.json) pass public website-to-workspace navigation, customer/admin login availability, four anonymous API rejections, API-key rejection, Origin/CSRF boundaries, exact deployed contract and five asset hashes, and mobile sign-in layout. No API interception, founder credentials, emails or financial mutations were used. The founder still completes their own positive hosted MFA sign-in.
