# Isolated local financial test system

The founder authorized simulated providers and test funds on 21 November 2026 to complete local workflow testing. This changes the local testing scope. It does not authorize simulated results on the hosted platform, real provider provisioning, production signing, funding or deployment.

The harness uses the existing Rust handlers, permissions, PostgreSQL journal, original signing and dispatch guards, financial state machines, outcomes and billing. A loopback provider emulator supplies test custody, RPC and signed screening responses. There is no replacement application database or alternative financial backend.

## Run locally

```powershell
python tools/check_local_funded_workflows.py
```

This creates a fresh, private, disposable PostgreSQL database and generates QA credentials. It runs the existing commercial/native regression and the additional funded workflows. The validator checks actual Rust responses against OpenAPI and independently verifies the test-token receipt. Docker and the installed offline Rust/Node dependencies are required.

For development feedback only, `python tools/check_commercial_payments.py --focused-local` runs the additional scenario without the older regression. A focused pass is not a complete regression pass. `python tools/check_local_funded_workflows.py --run-id <12-character-run>` validates a completed full local run without executing it again.

## Isolation and authority

- The identity harness is compiled only into the Rust test executable. The provider transport requires the explicit `local-lab` feature, disabled by default. There is no service endpoint or production environment variable that activates this context.
- The harness requires staging configuration and a loopback connection to the disposable `azums_commercial_qa` database. Provider HTTP accepts only authenticated loopback addresses, without proxies, redirects or fallback to external origins.
- Two separately controlled QA customer roots are created under two independent, finite, single-creation approvals. Their software passkeys sign actual WebAuthn assertions. This tests the protocol; it does not establish the founder's own device ownership or create real Turnkey organizations.
- The fake platform credential is outside both customer root quorums. Customer signing requires the separately held QA passkey. Unsupported admin/export operations are denied. Test key files remain in the ignored private QA directory.
- `TEST_USDT` is an isolated six-decimal SPL test asset. It is not issued by Tether and is not an official Solana Devnet USDT mint. Test transactions, including locally prepared USDC, retain local provenance and cannot be submitted through the ordinary external RPC transport.
- No local asset profile is seeded. Normal API and worker binaries reject test-asset admission even if someone inserts a test profile into PostgreSQL. Existing signed evidence remains recoverable after an approval expires.
- Test screening responses use a pinned Ed25519 key and exact request, organization, wallet, network, recipient, asset and amount bindings. Review, block, unknown, expired and mismatched results stop new work. This is simulated screening acceptance, not AnChain or sanctions clearance.

## Acceptance coverage

| Area | Local evidence required | External acceptance remains separate |
| --- | --- | --- |
| Wallets | Native enrollment, original credential replay, two exclusive QA roots, signature denial, registered-key ownership proof | Customer device and genuine Turnkey creation/control verification |
| Collections and checkout | Backend-issued TEST_USDT destinations and expiry; funded partial, overpaid and late observations | Real payer and finalized network deposits |
| Payouts and batches | Exact customer signatures; funded USDC/TEST_USDT execution; immutable two-item batch; existing 20-item limit | Funded provider execution and customer acceptance |
| Treasury | Sweep between separately controlled QA wallets; existing unsigned automated proposal regression | Real controlled-wallet sweep and policy approval |
| Gas sponsorship | Customer plus company Solana signatures, exact fees and finite budgets; Base original UserOperation journal/receipt regression | Connected approved company fee payer and paymaster |
| Cross-chain | Existing CCTP burn, attestation, mint, conservation, original identity and recovery regression | Genuine Circle/network burn-to-mint certification |
| Compliance | Signed simulated clear/review/block responses, expiry/unavailability/binding rejection; existing authorized manual reviews | Accepted vendor coverage and review authorization |
| Verified Outcomes | TEST_USDT company receipt, independent signature verification and explicit test opt-in; business assertions remain separate | Accepted independent settlement evidence |
| Recovery | Lost acknowledgement, pending and failed finality, original reconciliation, repeat protection and isolated restore | Genuine provider failure/recovery demonstrations |
| Developer platform | Existing HMAC HTTPS delivery, retries, replay, immutable history and dead-letter regression | Agreed real external receiver test |
| Billing | Native completed usage to saved invoice and replay; existing subscription, renewal, currency and receipt regressions | Tariff, cost, provider and production collection approvals |
| Assets and reliability | Six-decimal test-asset processing, separate liabilities, UI labels, exact amounts, concurrency, regression/build checks and restore measurement | Official supported USDT deployment, measured hosted SLOs and production approval |

The machine-readable funded report is `local-funded-workflows.json` in the private QA run. `local-funded-validation.json` records its contract and independent receipt checks. Successful local tests must be described as **isolated local acceptance**. They cannot convert an external prerequisite into a verified provider claim.

Validation is complete for the isolated local scope. The [acceptance report](../evidence/local-financial-acceptance/2026-11-21/local-funded-system/README.md) binds 721 source files and records 266 Rust tests, all fifteen backend gates, 147 frontend tests, TypeScript/lint/build, 53 actual Rust response documents and a network-isolated 212-table restore. Backend inputs were unchanged across retained backend checks; frontend checks ran afresh after five formatting-only corrections. Earlier checkpoints remain historical evidence for their own sources. Genuine external acceptance and production approval are not claimed.
