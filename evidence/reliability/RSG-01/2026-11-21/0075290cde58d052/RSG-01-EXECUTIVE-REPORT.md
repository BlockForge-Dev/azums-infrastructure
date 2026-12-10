# RSG-01 executive report

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `0075290cde58d052c1196bf2b6ccc36a5476c0fa1888a93df0e9c946a0ad90b4` (825 files). Gate: `.local\rsg01\final-642483388ca1`; primary QA: `aa6a98723565`. The unchanged Git commit alone does not identify these uncommitted changes.

**All recorded final local stages passed. Full RSG-01 and production certification are not granted.**

274 regular Rust tests, 164 frontend tests and 29 final stages passed. 28 financial reliability cases and 5 actual application-process crash cases passed.

Frontend lint exited successfully; recorded nonfatal warning count: 20. The indexed stage-log manifest retains the exact output hashes.

| Area | Verdict | Evidence scope |
| --- | --- | --- |
| Functional correctness | PASS | Recorded positive/negative workflows and final Rust/frontend/contract checks. |
| Financial correctness | PASS | Exact amounts, source conservation, original effects and canonical usage in executed local scenarios. |
| Concurrency and idempotency | PASS | Recorded duplicate/conflict/lease races and durable receiver deduplication. |
| Failure resilience | CONDITIONAL PASS | OS crash, provider faults and resource failures passed at named boundaries; not exhaustive state-space certification. |
| Data durability and recovery | PASS | All current public tables/sequences and independently verified receipts restored; resource-fault fingerprints preserved. |
| Security and tenant isolation | PASS | Recorded tenant/audience/grant/MFA/revocation, malicious-input and credential/default-build checks. |
| Scalability under measured local workloads | CONDITIONAL PASS | Read bursts, concurrent funded handler workflows and queue profiles measured; no production TPS claim. |
| Operational observability | CONDITIONAL PASS | Local records, process samples and incident runbooks; hosted alerts/on-call not tested. |
| Local acceptance readiness | CONDITIONAL PASS | All executed final stages pass; bounded workload and unexecuted-case limitations remain explicit. |
| External integration and production readiness | NOT TESTED | Local simulation cannot accept real wallets, vendors, official USDT or production operation. |

Failures and repairs: checkout previously exhausted a one-connection pool; assessment now reuses its transaction. Shared admission quotas starved recovery; recovery and work lanes are separate and bounded. Missing published routes now reach their existing handlers. A 128-handler HTTP ceiling produced a client error; the retained 32-handler ceiling is tested with safe rejection reported separately. The approved staff restriction lifecycle retains current grants, recent MFA, revisions and immutable audit history. This extension retains a failing-before endpoint-rotation regression: five disabled historical endpoints wrongly exhausted the active endpoint limit, and the old lifetime URL constraint separately blocked same-URL rotation. The corrected count and additive migration 0066 bound active endpoints and active URL uniqueness while preserving all old history. Retry jitter is stable per delivery/attempt and bounded to avoid synchronized retries; terminal attempt limits are unchanged. A crash-test setup initially attempted a new payout after leaving an uncertain original on the same wallet; the test order was corrected, preserving the application's refusal to reopen that wallet's liability. Separate fake-provider instances also initially reused deterministic customer addresses; the database correctly refused cross-tenant identity reuse. Fixtures now derive distinct QA keys per simulated parent, without relaxing the ownership constraint. Developmental gate `final-69833cebff56` passed 274 regular Rust tests, then strict Clippy rejected unchecked extractions in the new harness. These were replaced with explicit field checks; no lint exceptions or reduced assertions were added.

The first four-workflow load run correctly rejected sponsorship: its 50,000-lamport QA approval could not cover eight planned 10,000-lamport fees across the baseline and profiles. The failed source-bound run is retained. The positive load fixture now explicitly authorizes 80,000 test lamports, then requires all four additional sponsored requests to be rejected at that exact boundary without another transfer, signature, usage record or ledger effect. Application budget checks and real-provider approvals are unchanged.

## Final stage results

| Stage | Result | Seconds |
| --- | --- | ---: |
| format | PASS | 7.342 |
| native_route_contract | PASS | 0.981 |
| rust | PASS | 160.422 |
| clippy | PASS | 5.881 |
| normal_build | PASS | 23.275 |
| sdk_build | PASS | 5.706 |
| financial | PASS | 203.159 |
| financial_process | PASS | 108.262 |
| financial_writes | PASS | 396.024 |
| staff | PASS | 32.831 |
| observer | PASS | 19.642 |
| webhook_tls | PASS | 43.550 |
| smtp | PASS | 70.901 |
| mfa_smtp | PASS | 52.316 |
| website_smtp | PASS | 97.342 |
| audit | PASS | 3.830 |
| commercial_contract | PASS | 1.641 |
| frontend_contract | PASS | 2.045 |
| default_feature_boundary | PASS | 58.234 |
| typescript | PASS | 41.031 |
| frontend_tests | PASS | 199.767 |
| frontend_lint | PASS | 22.228 |
| frontend_build | PASS | 32.306 |
| sdk_typescript | PASS | 4.415 |
| financial_restore | PASS | 73.170 |
| durability | PASS | 53.117 |
| resource_exhaustion | PASS | 66.550 |
| runtime_capacity_soak | PASS | 655.437 |
| credential_scan | PASS | 56.878 |

## Phase coverage

| Phase | Final evidence and boundary |
| --- | --- |
| 0 baseline | Prior packet hashes verified before edits; source manifest, archive, hardware and unchanged Git base retained. |
| 1 invariants | 31-entry enforcement/test register plus exact-money integration and property cases. |
| 2 concurrency | Duplicate payouts, competing dispatch/reconciliation, reservations, usage/invoice and staff revision races. |
| 3 crashes | Five actual child-process kills; parent fake provider survives; original effect or explicit uncertainty retained. |
| 4 chain faults | Local Solana/Base finality, nonce/fee/identity, original CCTP/signing/attestation recovery cases. |
| 5 provider failures | Actual local creation/signing/screening transport timeouts, stale/revoked custody reads and named RPC/payment faults; contradictory screening cannot become clearance. Unsupported automatic failover is explicitly not applicable. |
| 6 security/admin | Tenant/audience/current permission checks and separately approved local restriction lifecycle. |
| 7 webhooks | HMAC, local TLS timeout, bounded retries, durable lost-ack deduplication, dead letters, fan-out and endpoint rotation. |
| 8 restore | All current public tables/sequences, archive/signature checks, two recovery points and corrupt-backup refusal. |
| 9 capacity | HTTP reads, per-operation funded handler profiles and signed delivery queues; all limits remain enabled. |
| 10 backpressure/resources | Bounded admission/pools/quotas, real isolated PGDATA ENOSPC and cgroup OOM with recovery. |
| 11 growth/soak | Ten-minute observation, synthetic history growth, periodic RSS/CPU/connection samples and query plans. |
| 12 API/UI/SDK | Rust response contracts, frontend error/uncertainty/amount tests, types/build/lint and SDK typecheck. |
| 13 adversarial | Bounded seeded amount/classification/parser/signature/permission mutations; no unbounded fuzz job. |
| 14 incidents | Local kill/resource/recovery drills, traceable records and runbooks; hosted alerts not tested. |
| 15 objectives | Proposed measurement definitions; no contractual availability or hosted latency assertion. |
| 16 architecture | Reproduced defects repaired in existing Rust/PostgreSQL modules; no replacement services. |
| 17 acceptance | Fresh final-source stages, scans, default-build exclusion, source archive and indexed reports. |

## Residual coverage limits

- **RSG-G03**: Financial write profiles at 1/2/4 concurrent complete workflows retain per-module latency; signed queues drain 20/300/2500 deliveries with durable lost-ack deduplication. These bounded local profiles do not establish sustained hosted financial TPS or every independent indexer/provider backlog limit.
- **RSG-G05**: A ten-minute soak grows synthetic history from 10000 toward 50000 events and samples resource/connection/WAL behavior. Long-run leak freedom, production retention and archival policy are not certified by this bounded observation.

## Reproduction and evidence

From `C:/Users/hp/God`, run `python tools/check_rsg01.py` with installed offline dependencies and local Docker. The stage logs retain exact results. The gate clears inherited Azums configuration and creates disposable databases; generated QA keys stay private. Individual commands: `python tools/check_rsg01_extension.py process`, `python tools/check_rsg01_extension.py writes`, `python tools/rsg01_resource_faults.py <durability-folder>`, and `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 600`. A focused run is not a substitute for the full final gate.

[Source-bound evidence](../../evidence/reliability/RSG-01/2026-11-21/0075290cde58d052/README.md) retains machine-readable manifests, source hashes, the private source-archive digest, and a write-once local hash index. This is tamper-evident local evidence, not an external attestation. No push, VPS, real provider, real customer credential, real funds or production approval was used.
