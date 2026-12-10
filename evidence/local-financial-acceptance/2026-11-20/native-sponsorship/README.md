# Local native Solana sponsorship checkpoint

Status: local scoped checks passed. **The full twelve-area list is not complete locally and the platform is not production-accepted.** No push, VPS, wallet creation, external financial provider request, funding or real-money execution was performed.

The change integrates company-paid Solana Devnet fees into the existing Rust/PostgreSQL financial engine and Lovable TypeScript screens. Customer transfer signatures remain mandatory. Maximum fee reservations are atomic across tenants and retain unknown liabilities across budget days. Missing or changed company approval preserves the original customer signature instead of repeating signing. A sponsored Solana transaction ID is hidden before dispatch because it reveals the company co-signature. Unsigned cancellation and bounded expiry share admission's lock order; finalized failures consume actual fees without successful-operation billing. No actual company key, account funding or budget is provisioned.

| Current-source check | Result |
| --- | --- |
| Rust regular tests | 180 passed |
| Infrastructure Rust tests omitted from the regular run | All four exercised separately by local wrappers |
| Workspace Clippy, warnings denied | Passed |
| Backend gates | All 13 passed |
| Actual native Rust response documents | 20 validated against OpenAPI |
| Frontend | TypeScript, 119 tests, lint and production bundle passed |
| Existing lint warnings | 20; zero lint errors |
| Recovery drill | All 188 tables and sequences identical; restored network disabled; two recovered company receipts independently verified |
| Scoped local restore duration | 185.392 seconds for one local drill; no production RTO/RPO claim |
| Financial provider requests / VPS / live funds | Zero / unused / disabled |

The isolated financial check covers cross-tenant fee contention, zero customer SOL, customer proof retained during a company-key interruption, changed approval rejection, concurrent original completion, unavailable company key after completion, private pre-dispatch signatures, unsigned cancellation/re-admission races, failed finalized fee consumption and retained evidence. Known protocol keys exist only in private disposable tests. They are never deployed or funded.

One concurrent frontend run exceeded an existing one-second admin DOM wait. Its three isolated tests and the full sequential 119-test run passed without weaker assertions. Superseded formatting and diagnostic failures remain in private logs. None of these local checks establish production availability or a complete reliability target.

Remaining local implementation includes a genuine Base smart-account/paymaster workflow, native CCTP burn/attestation/mint processing, supported-network external financial screening, genuine USDT processing, and associated recovery/acceptance coverage. External acceptance still requires the first accepted customer-controlled wallet and fresh device proof, funded payment/payout/sweep demonstrations, approved budgets/routes, the deferred external HTTPS webhook receiver, renewal and tariff/provider approvals, and hosted reliability/production review.

Exact changed-source fingerprint: `4ff40d30a2bbc38d211c5257374f447f4f4da34f0b623d7972836646a8fafd0e`. Branch `engineering/local-financial-acceptance`, unpublished base `1e011868d8198afb5e3aa5072ab49f6204822e16`. The [validation record](validation.json) contains file hashes and individual gate results. The private source archive contains 119 changed files and a deletion manifest; SHA-256 `3f299beb16fd95874e9e3f071844677f51638a5fcf3633680134f4c3ae1661c9`. It is stored under `.local/native-sponsorship-checkpoints/4ff40d30a2bbc38d211c5257374f447f4f4da34f0b623d7972836646a8fafd0e/source.zip`. Preserve this checkpoint when continuing the remaining modules.
