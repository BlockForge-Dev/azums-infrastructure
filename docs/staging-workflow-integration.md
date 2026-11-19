# Genuine staging workflow activation

Staging should exercise genuine provider test networks and Paystack test mode through the same Rust/Axum handlers, PostgreSQL records, tenant permissions, MFA, custody and idempotency boundaries used by the platform. It must not expose financial fixtures or mislabel unimplemented execution as active.

## Changes

The original Team and Developers action buttons were hard-disabled. The published legacy key request also admitted only `sandbox` although Rust enforces the deployment identity. The real-service contract now publishes exact member/invitation/key responses with staging/production environments and typed client operations. The updated screens create, rotate and revoke keys, edit permitted member access and submit actual email invitations. Secrets stay in component memory and are shown once. Workspace or section changes unmount the sensitive UI. Uncertain mutations are not retried automatically.

New staging workspaces without a verified paid receipt use the proposed free Developer allowance, including backend-enforced two-seat admission. Pending distinct invitations reserve seats, while acceptance consumes the reservation. Replaying the original pending invitation queues no new email. A previous verified paid term cannot fall back to free access to evade expiry or seven-day grace enforcement. Production paid-access controls are preserved.

Migration 31 extends the existing commercial ledger with immutable fixed-renewal offers and consents, original provider dispatch, exact verified subscription/invoice bindings, cancellation observations and failure notices. It is applied after already accepted migrations 32 through 34 without changing any previous migration bytes. Initial payment verification, subscription creation, invoice reconciliation and cancellation remain separate effects with explicit unknown outcomes. A lost dispatch is not repeated. Monitoring, recovery records and exports retain scoped access after billing expiry; new chargeable work remains gated.

The billing UI uses Rust-owned USD reference tariffs and genuine existing NGN test plan amounts. Explicit currency and fixed-renewal consent precede checkout. Prices and provider keys are never authoritative frontend constants. Production purchases and variable usage collection remain disabled. Customer native-wallet observations can be exported as exact public CSV data, with spreadsheet formula protection and no signing credentials.

## Verification boundaries

The isolated PostgreSQL suite covers late migration application, immutable exact accounting, original payment and invoice replay, cancellation/grace boundaries, tenant/MFA rejection, Developer API access, key rotation, invitation replay and seat reservation. These database fixtures are confined to disposable test databases. Local UI contract responses are separate from genuine provider and hosted evidence.

A private Paystack test probe uses the existing Rust transport and actual provider checkout, verification, future subscription and cancellation. It creates no IAM session, impersonates no customer and grants no application entitlement. Its original references and provider side-effect markers are durably recorded, with no automatic retry after an uncertain result. Only redacted evidence may be published; keys, reusable authorizations, cancellation tokens and checkout access links remain private.

## Remaining dependencies

Customer wallet creation requires a new founder-approved bounded Turnkey window and the customer passkey; the deleted permission is not restored automatically. See [activation plan](staging-wallet-activation.md). Native stablecoin receiving/settlement, customer-authorized payout/treasury execution, gas sponsorship, CCTP, external screening and financial recovery still require genuine native adapters and acceptance. USDT is not silently assigned a test token identity. Missing products expose usable setup navigation rather than fake transaction success. The account/provider status view must continue to distinguish connected test operations from unimplemented financial execution.

The release is staging-only. Production website, production database and production provider configuration must remain unchanged. Actual deployed source, provider results and remaining user-device checks are recorded with the final evidence.

## Acceptance by module

| Module | Implemented and checked | Remaining acceptance |
| --- | --- | --- |
| Account/team | Existing login/MFA; typed invitations, role updates, pending-seat reservation and replay protection | Founder authenticates on deployed staging; invited approved recipient verifies and accepts |
| Developer keys | Free staging Developer access, create/rotate/revoke, correct deployment prefix, shown-once secrets | Customer creates and revokes their own staging key after signing in |
| Wallets | Genuine provider reads, passkey enrollment workflow, exact public CSV export | Fresh bounded provisioning approval, customer device prompt, native test wallet enrollment and funding |
| Fixed subscriptions | Explicit currency and renewal consent, immutable offer, independently verified payment, cancellation/grace/invoice handlers | Genuine test provider probe; hosted customer checkout; future renewal-cycle evidence |
| Collections/checkout | Setup navigation and preserved backend boundaries | Genuine receiving destinations, native indexing/settlement and merchant checkout adapters |
| Payouts/treasury/gas | Setup navigation; no financial fixtures exposed | Customer-authorized signing/dispatch and genuine sponsorship provider acceptance |
| Cross-chain | Preserved unavailable state | Genuine CCTP dispatch, attestation, receive and reconciliation |
| Compliance/outcomes/recovery | Preserved unavailable state | Screening account/adapter and independently accepted native workflow evidence |

Local evidence is in [the staged verification folder](../evidence/staging-workflows/2026-11-19/). Paystack's [test payments](https://paystack.com/docs/payments/test-payments/) and [subscription API](https://paystack.com/docs/api/subscription/) define the genuine provider test flow. A private provider probe does not count as a customer-authenticated end-to-end application test or a completed future renewal cycle.

## Deployed status on 19 November 2026

Staging runs source `a946442b3445502e39667d9a3e06cfcebf3afd42`, release `real_20261118T235346Z_a946442b`. The genuine integration-status command confirms Alchemy, the non-root Turnkey service user and Paystack test API access are connected. Team management and API-key controls are enabled with backend enforcement. Public wallet CSV export is available for records the customer is authorized to read. A customer-authenticated hosted mutation was not exercised by the operator.

Migration 31 was added to the existing staging database, bringing the applied count to 34. All previous checksum values and original financial-record fingerprints matched before and after deployment. A private database dump passed archive-list verification; a full restore drill was not performed. Existing production and staging PostgreSQL containers remained unchanged. The production website, customer frontend and shared ingress were not replaced. Hosted checks confirm the deployed OpenAPI and frontend assets match the packaged source, while private identity/billing/staff routes return 401 to anonymous requests.

The single genuine Paystack test checkout initialized with the exact NGN amount. Its hosted form presented a Cloudflare browser security check. The original checkout was opened in the user's normal Chrome for manual completion; the subsequent provider read reported `abandoned`, with no verified payment. No subscription was created and no entitlement was granted. Test purchases therefore remain closed (`TEST_TRANSPORT_ONLY=true`, `RECURRING_READY=false`). Do not mark recurring lifecycle acceptance complete or dispatch a replacement checkout after an uncertain result. Resume with the original reference and independently inspect provider status before any later attempt.

Fresh Turnkey provisioning authorization and the customer device/passkey step remain pending. No deleted permission was restored, and no customer wallet was fabricated. Collections, stablecoin merchant checkout, native payouts/treasury/sponsorship, CCTP, external screening and financial recovery remain unfinished integrations. USDT remains unconnected. These require engineering and genuine provider acceptance, not a frontend availability toggle.

Local evidence: 58 frontend tests, TypeScript, Rust workspace tests, strict Clippy/format checks, the isolated PostgreSQL admission/billing suite, isolated SMTP regressions and rendered browser interactions passed. GitHub Actions jobs did not start because the repository account's billing/spending limit blocked runners; see [the frontend run](https://github.com/BlockForge-Dev/azums-infrastructure/actions/runs/44424697615). Hosted runner success is not claimed.
