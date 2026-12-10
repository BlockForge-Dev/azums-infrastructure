# Isolated local financial acceptance

**PASS for the recorded local test scope.** This uses simulated providers and fake funds under the founder's 21 November authorization. It does not certify real Turnkey ownership, official USDT issuance, accepted external screening, real funded providers, an external webhook receiver or production readiness. Nothing was pushed or deployed and no VPS was used.

Source `c4042c4f3f5adbe963303bee7068bf7f99a22faeea64eb9b310d5c16b8230682` binds 721 source files against base commit `1e011868d8198afb5e3aa5072ab49f6204822e16`. Backend inputs were unchanged across the retained backend checks. Five frontend files received JSX formatting corrections; all frontend checks ran afresh against the final combined source. Credential scanning and default service feature checks also ran after those corrections. Original logs and manifests remain intact; `validation.json` records the exact source differences and reused checks. Private source archive SHA-256: `e8a8cb6bef2d66fd921f960daca4b999d3823e783f592185472bd2288fb97469`.

- 266 regular Rust tests, all fifteen backend gates and the separately run infrastructure checks passed.
- 147 frontend tests, TypeScript, lint and the production frontend build passed.
- 53 actual Rust response documents passed published OpenAPI validation.
- A network-isolated restore preserved 212 tables and all sequence state, retained financial protections and independently verified 4 company receipts, including the explicitly marked test-token receipt.

## Local workflow results

Two independent QA wallet roots were provisioned using separate single-creation guards. Registered ES256 software passkeys proved customer control. The fake platform was denied raw signing on both networks. These are QA protocol proofs, not the founder's personal device proof.

The Solana test ledger processed exact six-decimal USDC and TEST_USDT through native Rust handlers: partial and overpayments, a backend-expired late payment, successful/uncertain/failed/pending payouts, a mixed-asset batch, a controlled-wallet treasury sweep and company-paid gas. Thirteen submissions produced twelve ledger effects; the intentional duplicate created no additional effect. Total token supply was conserved separately. Failed finality retained its network fee without successful usage.

Signed simulated screening accepted exact clear responses and rejected review, block, expired, unavailable, wrong-tenant and wrong-network responses. Durable requests/results and financial evidence survive restore. A signed TEST_USDT outcome verified independently only with explicit test opt-in; ordinary verification rejected it. Usage reconciled into an immutable proposed invoice with original replay.

| Area | Accepted local evidence | Still requires external acceptance |
| --- | --- | --- |
| Wallets | QA creation, exclusive roots, ownership, denial and one-attempt guards | Real customer device and provider ownership |
| Collections/checkout | Test funds, backend-issued destination/expiry, QR offer, partial/over/late payments | Real payer and finalized network deposits |
| Payouts/batches | Signed wire execution, duplicate/uncertain/failed/pending recovery; two-item batch; 20-item bound | Funded provider demonstrations |
| Treasury | Separately controlled QA destination and funded sweep; unsigned automated-policy regression | Genuine controlled-wallet execution and policy acceptance |
| Gas | Funded Solana customer/company signatures and budgets; Base original-operation journal regression | Connected approved fee payer/paymaster |
| Cross-chain | Existing burn/attestation/mint, exact conservation and recovery regression | Genuine Circle/network route certification |
| Compliance | Signed simulated coverage and enforced decision failures; authorized manual-review regression | Accepted external vendor coverage |
| Verified Outcomes | Independent company signatures with business assertions separated | Accepted external settlement evidence |
| Recovery | Original reconciliation and failure drills; authenticated archives and full restore | Genuine provider recovery and hosted reliability |
| Developer platform | Signed local HTTPS delivery/retry/replay/dead-letter regression | Agreed external receiver test |
| Billing | Usage, saved invoices, renewal/currency/receipt regressions | Tariff, cost, provider and collection approvals |
| Assets/reliability | Distinct TEST_USDT codec/accounting/UI, concurrency, all checks and local restore measurement | Official USDT deployment, hosted SLOs and production acceptance |

## Reproduce and inspect

Run `python tools/check_local_funded_workflows.py` for the disposable financial regression. Test infrastructure is excluded from the default API/worker feature graph and normal service builds pass without it.

Private financial evidence: `.local/commercial-qa/5c92ffd490f4`. Backend logs: `.local/local-funded-system-gates/aea591f2529f`. Frontend logs: `.local/local-funded-system-frontend/5c92ffd490f4`. Restore evidence: `.local/commercial-qa/5c92ffd490f4/restore-d86c37195027/validation.json`. Generated QA credentials and private backups remain outside this public packet.

See [test-system design](../../../../docs/local-provider-test-system.md) and [validation.json](validation.json) for exact scope and results. The local restore took 273.086 seconds in one run; this is not a production RTO/RPO or SLO claim.
