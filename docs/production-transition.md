# Production, staging and Paystack transition

Requested by the founder on 17 November 2026: separate staging/live branches and sites, no simulated customer-facing data or financial actions, and Paystack checkout for businesses purchasing Azums premium plans. This changes the earlier sandbox-only deployment target.

## Deployment targets

| Branch | Site | Data and secrets |
| --- | --- | --- |
| staging | https://staging.getazums.com | Independent staging PostgreSQL, identity key, cookies, provider configuration and billing references |
| main | https://app.getazums.com | Production accounts and authoritative provider-backed records; preserve existing genuine IAM accounts on promotion |
| main | https://getazums.com | Production public website and documentation |

Staging identifies a separate deployment, not simulated customer money. Both customer deployments reject fixture workers, fixture signing, simulated payment receipts and test Paystack keys. Automated test fixtures remain isolated from both customer sites. Never copy production customer data or provider secrets into staging.

## Actual starting point

The integrated Rust backend still contains explicit fixture wallet provisioning, synthetic deposit/indexer paths, protocol-only signing, simulated payout/treasury execution, fixture risk reviews and an illustrative USD billing collector. Those implementations are not converted into real providers by changing a label or enabling an environment variable. Existing historical data and financial migration bytes must be preserved, while production routing prevents customers invoking those implementations.

Real identity, email verification, MFA, tenant membership and API credentials can remain available. Unconnected financial products must report provider-not-configured with no fabricated balances, receiving addresses, QR codes, transactions or success states. Production billing must use approved actual prices and Paystack evidence, not the existing illustrative tariffs or succeeded_fixture receipts.

## Paystack purchase authority

Rust owns the approved price catalogue, tenant authorization, original checkout reference, durable dispatch state, provider verification and premium entitlement. The browser supplies a plan identifier and an idempotency key; it cannot supply the price, currency, payer identity or payment-success decision.

Persist the original checkout identity before initialization. Lost responses remain uncertain and are reconciled by that reference; never create another purchase automatically. Accept only genuine Paystack HTTPS checkout URLs. Treat the return-page query as a navigation hint, then verify reference, live domain, exact integer amount, currency, tenant/price metadata and transaction identity with Paystack before delivering access. A duplicate webhook or concurrent browser verification must deliver one entitlement and one accounting result.

Webhook processing authenticates exact raw bytes, persists a bounded encrypted inbox before acknowledgment, and supports Paystack's timestamped signing-secret header. Legacy x-paystack-signature verification is used only without a configured modern signing secret; no downgrade is accepted. Each notification prompts an independent transaction verification. Verified reversals revoke the original grant once, while append-only accounting retains processor fees unless their refund is separately proven. Payment success does not authorize token signing or declare a blockchain provider available.

The first implementation supports explicitly purchased prepaid monthly/annual access with manual renewal. Automatic recurring charges, provider subscription management, tax invoices, settlement-to-bank reconciliation and automated chargeback/refund decisions are not implemented. Refund/dispute notifications whose verified transaction has not changed to reversed require a separate verified provider event adapter; they cannot be called completed from a signed notification alone. Billing stays disabled until approved plan terms match the implemented behavior.

### Implemented endpoints

All routes use the existing PostgreSQL and identity system. `/v1/organizations/{org}/billing/plans`, `/status`, `/checkouts`, `/checkouts/{id}` and `/receipts` are reads requiring `organization:read` and `billing:read`. POST `/checkout` and `/checkouts/{id}/verify` additionally require a human MFA session with `billing:write` (owner/admin/finance), an active organization, exact Origin and CSRF, and a committed organization rate limit. The original Idempotency-Key is required at initialization. Service keys cannot buy plans. Revocation is rechecked under the organization lock before dispatch.

`POST /v1/billing/paystack/webhook` uses provider signatures rather than browser authentication. The public return page lists original tenant-bound purchases and verifies them through Rust; it ignores browser-supplied success flags. Raw provider replies and reusable card authorizations are not retained. Transaction IDs and amounts remain exact strings across the browser boundary. Commercial journals represent Azums plan receivables and deferred subscription revenue, not customer wallet principal.

`api_keys` and `team_management` are the currently supported catalogue feature identifiers. Paid access is checked on key creation/use and team invitation creation/acceptance; expiry/reversal cannot be bypassed with an existing service key. These features do not enable unconnected financial products. Price files require explicit approval and immutable catalogue versioning; there are no deployed default prices.

The current OpenAPI is `docs/contracts/real-service.openapi.json`, exported by `tools/generate_commercial_contract.py`. Historical M30 OpenAPI and financial migration bytes are preserved. Real deployments publish only enabled identity/commercial operations. `apps/web/src/api/commercial.ts` supplies strict decoders for the genuine commercial wire shapes.

### Deployment and promotion

`infra/real/compose.yaml` starts only PostgreSQL, Rust API, real payment reconciler, SMTP worker and React presentation. It contains no lab, fixture signer, fixture financial worker or fixture indexer. API ports stay private. Caddy is the only trusted ingress and maps the two hosts to their distinct API/presentation aliases. Staging uses an independent empty database and encryption key, with approved-address registration. Production preserves the genuine existing IAM accounts and original database history; promotion records a pre-change database backup SHA256 and source commit. Original diagnostic credentials retain their historical file names but have no reachable real-service diagnostic routes.

The two deployments use distinct sessions, API key prefixes, provider references, networks, database volumes and secret directories. Zoho remains the existing genuine mail provider with founder@getazums.com as authenticated sender and support@getazums.com as Reply-To. Sharing that existing mail transport is explicit; production customer records are never copied into staging. Paystack live-account sharing requires an explicitly configured fixed staging webhook forwarder or separate provider accounts. Staging purchases are genuine payments if activated, and never grant production access.

Prepare committed release artifacts with `python tools/prepare_real_release.py`. Initial deployment is operator-driven with verified source/archive hashes and backups. The new real-service workflow validates both branches; automatic GitHub-to-VPS deployment is not configured and must not be inferred from a successful push. Promote validated staging changes to main through a reviewed PR and deploy the exact resulting commit.

## Required configuration currently pending founder input

- Activated Paystack live account and privately provisioned credentials.
- Approved premium plan names, exact prices/currencies, intervals and automatic-renewal choice. Existing example tariffs are not commercial approval.
- Actual wallet/signing, RPC and compliance provider configuration for products that currently have fixture implementations. Unconfigured products remain unavailable.
- Provider webhook routing and separate credentials/accounts or plan identities for staging and production; staging activity must not grant production access.

## Acceptance

- [ ] Branch and hostname separation verified, with isolated databases, secrets, cookies and references.
- [x] Production/staging fail startup if a fixture worker or signing configuration is enabled (local checks).
- [ ] Customer API and UI cannot invoke simulated financial actions or display sample financial records.
- [ ] Existing IAM and historical financial records preserved during promotion; no database reset or invented production balance.
- [x] Typed commercial client and exported real-service contracts include tenant/MFA permissions.
- [ ] Catalogue/amount tampering, duplicate requests, forged/replayed webhooks, cross-environment references and uncertain initialization fail safely.
- [ ] Genuine approved-price checkout and provider verification confirmed with the configured live account. No automatic charge is made as an integration test.
- [ ] Subscription periods, renewal/cancellation, reversals and access enforcement agree with actual provider evidence.
- [ ] CI and actual hosted browser checks reported separately from provider activation.

Sources: [Paystack hosted checkout and amount verification](https://paystack.com/docs/payments/accept-payments/), [transaction API](https://paystack.com/docs/api/transaction/), [webhook authentication](https://paystack.com/docs/payments/webhooks/), [subscription lifecycle](https://paystack.com/docs/payments/subscriptions/).
