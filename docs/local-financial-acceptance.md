# Local financial integration and staging review

Current isolated local acceptance (21 November 2026): **PASS**. The [source-bound acceptance report](../evidence/local-financial-acceptance/2026-11-21/local-funded-system/README.md) records 266 Rust tests, fifteen backend gates, 147 frontend tests, 53 actual Rust response contracts and a network-isolated 212-table restore. The [local provider test system](local-provider-test-system.md) covers TEST_USDT processing, QA passkey-controlled wallets, signed simulated screening and funded local financial scenarios under the founder's explicit test authorization. The twelve-area local-versus-external matrix in that report supersedes the earlier local snapshots below. Genuine provider ownership, official USDT, accepted external screening, funded external execution and production acceptance remain open. No push or VPS use occurred.

Work stays on `engineering/local-financial-acceptance`. Nothing in this packet pushes code, uses the VPS, creates a provider workspace or executes a financial operation. The complete twelve-area requirement is **not yet accepted**. Local implementation, isolated regression tests, genuine provider execution and production certification are separate gates.

## Previous Base runtime checkpoint

The [Base sponsored payout runtime checkpoint](../evidence/local-financial-acceptance/2026-11-21/native-base-runtime/README.md) passes fourteen backend gates, 262 regular Rust tests, 37 actual Rust/OpenAPI response checks, 146 frontend tests, TypeScript, lint/build and a network-isolated 209-table restore. Migration 0063 uses the existing native journal for company budgets, exact original quotes/customer signatures, one dispatch attempt, uncertain-result retention and atomic verified EntryPoint costs. Success, failed finality, recovery and distinct payment effects in shared bundles are checked. Synthetic projections are not genuine funded receipts.

The preceding [customer CCTP runtime checkpoint](../evidence/local-financial-acceptance/2026-11-21/native-cctp-runtime/README.md) implemented one local Solana Devnet to Base Sepolia customer route; current regression preserves it. Genuine route acceptance and reverse customer orchestration remain separate.

Native USDT financial processing and accepted supported-network external screening remain open integration work. See the [twelve-area ledger](local-remaining-acceptance.md) and [USDT network boundary](native-usdt-integration-boundary.md). Genuine device/provider ownership, funded demonstrations and production acceptance cannot be certified locally. The full list is not satisfied; no push or VPS use occurred.

## Earlier source preflight checkpoint

The [CCTP source preflight and event retention checkpoint](../evidence/local-financial-acceptance/2026-11-21/cctp-source-preflight/README.md) validates source `e55016ef03728f23935c4e921134774cfc0b29353e05d9ae60cf3da3143c6d4e` with **251 regular Rust tests**, including 113 provider tests and 46 CCTP cases. All six scoped gates pass, including workspace Clippy, actual API contract checks and secret-pattern scanning. It adds finalized Solana burn account/amount/fee/rent checks, fixed read-only unsigned simulation and encrypted original event-key retention that requires the exact customer signature before co-signing. It does not enable customer financial execution. Only seven provider files differ from the broader checkpoint below; the HTTP application, migrations, OpenAPI and Lovable frontend are unchanged. Four infrastructure tests, the frontend build and the financial restore were not re-exercised for this provider-only increment.

## Previous broader local checkpoint

The [parent outcome and original-operation checkpoint](../evidence/local-financial-acceptance/2026-11-21/parent-outcomes/README.md) validates source `2e85b0c5d25698c42594e3f54eedcb3051e0af8ca4e62c1b59d0d1fe396c7684` with 241 regular Rust tests, four separately exercised infrastructure tests, 133 frontend tests, all fourteen backend and four frontend gates, thirty actual Rust/OpenAPI response documents and the production frontend build. A network-isolated 195-table restore retains five authenticated source archives and three independently verified company receipts. These are local protocol, database, UI and recovery results; full local implementation and the twelve-area requirement remain incomplete.

Cross-chain parent receipts now describe the minimum net destination obligation and both original observations. Activity, payment counts and recovery project one parent instead of internal zero-amount payments. Base protocols can authenticate and reconcile an original customer-signed UserOperation and its own token effects inside a shared bundle. Base financial execution and CCTP customer execution/orchestration still need implementation. Accepted-network screening and native USDT remain incomplete, alongside the separately reviewed genuine provider and production gates.

## Native module expansion

Additional local implementation now covers source-backed proposed usage statements, company-signed as-of receipts, attributed business assertions, bounded automatic unsigned sweep proposals, Solana Pay payer requests, full Base fee estimates and evidence, and customer compliance review holds. See [usage and sequencing](local-completion-worklist.md), [signed outcomes](native-signed-outcomes.md), [automatic proposals](native-sweep-policies.md), [Solana Pay](solana-pay-integration.md), [Base fees](native-base-fees.md) and [review holds](native-compliance-review.md).

The earlier evidence packet below belongs to its original fingerprint. A later local checkpoint must record the current source and current test counts separately. Solana sponsorship is now wired locally, with isolated financial and restore checks passing; current-source local regression passes and funded acceptance remains pending. Base paymaster, real CCTP execution and native USDT processing remain implementation gaps; external financial screening coverage, funded acceptance and production certification are also incomplete. These gaps are not converted into green checks by isolated protocol tests.

## Implemented in this local change

### Customer wallet control

Rust now decodes the retained WebAuthn registration and validates its exact RP/origin, credential ID, ES256 public key and verified user presence. It verifies a fresh customer signature over an immutable ownership request that explicitly authorizes no transaction. Requests expire after five minutes. Proofs are append-only, tenant-bound and replay-safe; a proof covers both accounts in the original logical wallet enrollment. An API key cannot borrow the accompanying owner's human session.

The existing Lovable wallet screen uses its existing components. The customer explicitly opens the native passkey prompt; concurrent clicks open one prompt. A lost proof response is reconciled against the original record without automatically requesting another signature. Provisioning metadata and proven customer possession are shown separately. Native preparation also requires current provider control inspection. Native signing verifies the registered passkey before consuming the original one-use signing fence.

Migration 0046 adds requests and proofs. The routes are GET/POST `/v1/organizations/{org}/wallets/{wallet}/ownership` and POST `/ownership-request`. They require the existing MFA session, `wallets:write` and original enrollment creator. They grant no provider creation, signing, export, recovery, broadcasting or funding permission.

The private read-only `provider-test inspect-passkey-plan` command passed against the actual retained public customer registration. This checks compatibility without a new device prompt or provider call. It does not prove present possession or create a wallet. The historical consumed creation allowance remains closed.

### Failed finalized originals

Recovery now distinguishes a failed finalized original from missing evidence. Base receipts must match the exact signed call, chain, nonce, fee price, inclusion block and reported finality; a reverted call must have no logs. Solana receipts must match the original signed bytes, consistent finalized error status, zero token movement on failure and the actual native fee debit. Contradictory or missing evidence stays uncertain.

A failed original records zero transferred USDC, retains its signature and dispatch identity, cannot reopen, and creates no successful-operation usage. Base execution gas remains an explicitly incomplete fee component: unverified L1/operator fees are not presented as a complete total. Migration 0047 adds this terminal state while preserving previous migration bytes. Runtime reconciliation accepts the provider verifier's typed observation; the protocol-document injection helper exists only in test builds.

### Overview and restricted monitoring

The existing Overview activity table now reads native receiving accounts, deposits, checkout requests, payouts, batch children and treasury transfers alongside wallet and subscription records. Each source uses its actual backend permission. Native USDC integer strings retain six decimals and uint256 bounds; fiat provider minor units stay separate. A recorded checkout request does not assert payment. Single-provider observations do not assert independently certified settlement, customer-ledger credit or business fulfillment. Existing restricted admin payment/recovery projections continue to read canonical records.

### Security and local recovery

The SMTP library is pinned to lettre 0.11.24 to address six issues found by the freshly updated security database. No advisory exception was added. The [maintainer's security release](https://github.com/lettre/lettre/releases/tag/v0.11.24) describes the fixes.

`tools/check_commercial_payments.py` runs current-source migrations and financial checks in a new disposable PostgreSQL. Actual Rust ownership and native activity responses are validated against OpenAPI and consumed by TypeScript decoder tests. Protocol keys and receivers exist only in isolated tests and are never promoted to staging customer records.

`tools/check_local_native_restore.py <validated-QA-run-id>` accepts only that disposable database. It privately backs it up, restores it into a new container without networking or published ports, compares every public table and sequence, and checks that recovered ownership proofs, closed creation guards and financial evidence reject mutation. This is local restore evidence, not production RTO/RPO, provider-failover or hosted disaster-recovery certification.

Final results and reproducible checks are recorded in [the evidence packet](../evidence/local-financial-acceptance/2026-11-20/README.md). Credentials, public registration exports, raw logs and private database dumps stay under ignored `.local` paths.

## Remaining implementation and acceptance

| Area | Present implementation | Remaining requirement |
| --- | --- | --- |
| Wallets | Guarded enrollment, provider reconciliation and cryptographic ownership proof | First accepted customer-only provider wallet, exact creation method/guard review and customer device confirmation |
| Collections and checkout | Receiving/observation APIs, replay guards, partial/late/overpayment classification and public status | Genuine funded payer demonstrations on both testnets, external wallet-app acceptance of Solana Pay and observation/backfill acceptance |
| Payouts and batches | Exact native bytes, customer authorization, durable fences, 20-item batches and original reconciliation | Funded testnet execution/recovery, genuine Base complete-fee reconciliation and route acceptance; EOA L1/operator fees remain disclosed estimates |
| Treasury | Controlled destinations, native sweeps and bounded automatic unsigned proposal policies | Genuine customer-approved controlled-wallet execution and operational acceptance |
| Gas sponsorship | Native Solana dual signatures, immutable finite budgets, retained customer proof, original dispatch checks and Lovable monitoring | Base smart-account/paymaster workflow; genuine approved keys, budgets, funded execution and recovery acceptance |
| Cross-chain | One local Solana Devnet to Base Sepolia customer workflow, original proof recovery, attestation journal, atomic parent completion and Lovable actions | Reverse customer runtime, genuine funded burn/attestation/mint, budget/route certification and operational acceptance |
| Compliance | AnChain intelligence adapter, manual customer holds, immutable review/release and canonical execution guards | Accepted external financial screening on supported networks; mainnet intelligence and manual release cannot become testnet/Base clearance |
| Verified Outcomes | Native Ed25519 as-of receipts, exact source binding, attributed business assertions and independent verifier | Genuine accepted provider evidence, production evidence-key operations and independent settlement certification |
| Recovery | Original signing-activity lookup, uncertainty holds and failed-finality classification | Genuine uncertain-signing and finalized-failure demonstrations; broader resolution acceptance |
| Developer platform | Signed outbox, retries, idempotency, history, dead letters and isolated HTTPS receiver | Real external HTTPS receiver delivery, deferred as agreed |
| Billing | Proposed tariffs, exact quotes, verified Paystack lifecycle code, native source-backed usage and immutable proposed variable statements | Genuine renewal acceptance, founder tariff and provider approvals; usage collection stays unauthorized |
| Assets and reliability | Exact USDC processing, scoped concurrent lost-acknowledgment measurements and isolated financial backup/restore | Genuine USDT support, production reliability targets, hosted recovery drills, independent review and production acceptance |

## Staging acceptance review sequence

1. Review the local diff, contract changes, migrations and test evidence. Do not equate this packet with completion of the remaining implementation above.
2. Review an exact first-wallet creation method and enforcement scope separately. Name its target, successor/guard semantics, expiry, cleanup and retained evidence. Do not reopen or extend an expired attempt. This packet does not grant a new provider allowance.
3. After deployment approval, deploy the reviewed backend/migrations before the compatible renderer; the new wallet UI requires the new contract. Keep mainnet and live collections closed. An older renderer/backend must not reinterpret the new terminal failure state during rollback. The customer completes their own native device confirmations.
4. Accept the unfunded customer-only wallet and a fresh ownership proof before funding. Verify provider root ownership, account binding, no additional workspace and absence of reusable platform signing/export permission.
5. Authorize bounded testnet funding and execution separately; then collect the actual transaction, deposit, payer, recovery, webhook and billing evidence for each product.
6. Production remains a separate decision after native integration gaps, provider eligibility, pricing economics and operational acceptance are resolved.

No staging deployment or new wallet attempt is armed by preparing this review.
