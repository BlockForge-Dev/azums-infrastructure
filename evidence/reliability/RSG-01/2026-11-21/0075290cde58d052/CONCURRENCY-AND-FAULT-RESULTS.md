# Concurrency and fault results

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `0075290cde58d052c1196bf2b6ccc36a5476c0fa1888a93df0e9c946a0ad90b4` (825 files). Gate: `.local\rsg01\final-642483388ca1`; primary QA: `aa6a98723565`. The unchanged Git commit alone does not identify these uncommitted changes.

**PASS within executed scenarios; failure resilience remains CONDITIONAL PASS.**

Failures and repairs: checkout previously exhausted a one-connection pool; assessment now reuses its transaction. Shared admission quotas starved recovery; recovery and work lanes are separate and bounded. Missing published routes now reach their existing handlers. A 128-handler HTTP ceiling produced a client error; the retained 32-handler ceiling is tested with safe rejection reported separately. The approved staff restriction lifecycle retains current grants, recent MFA, revisions and immutable audit history. This extension retains a failing-before endpoint-rotation regression: five disabled historical endpoints wrongly exhausted the active endpoint limit, and the old lifetime URL constraint separately blocked same-URL rotation. The corrected count and additive migration 0066 bound active endpoints and active URL uniqueness while preserving all old history. Retry jitter is stable per delivery/attempt and bounded to avoid synchronized retries; terminal attempt limits are unchanged. A crash-test setup initially attempted a new payout after leaving an uncertain original on the same wallet; the test order was corrected, preserving the application's refusal to reopen that wallet's liability. Separate fake-provider instances also initially reused deterministic customer addresses; the database correctly refused cross-tenant identity reuse. Fixtures now derive distinct QA keys per simulated parent, without relaxing the ownership constraint. Developmental gate `final-69833cebff56` passed 274 regular Rust tests, then strict Clippy rejected unchecked extractions in the new harness. These were replaced with explicit field checks; no lint exceptions or reduced assertions were added.

The first four-workflow load run correctly rejected sponsorship: its 50,000-lamport QA approval could not cover eight planned 10,000-lamport fees across the baseline and profiles. The failed source-bound run is retained. The positive load fixture now explicitly authorizes 80,000 test lamports, then requires all four additional sponsored requests to be rejected at that exact boundary without another transfer, signature, usage record or ledger effect. Application budget checks and real-provider approvals are unchanged.

## Financial fault cases

- `wallet_creation_reply_timeout_after_provider_commit`: PASS.
- `delayed_signing_reply_retains_one_original_signature`: PASS.
- `checkout_assessment_one_connection_pool`: PASS.
- `50_identical_payouts_changed_key_intent_and_lost_reply`: PASS.
- `16_dispatchers_and_16_reconcilers`: PASS.
- `cancel_after_provider_commit_and_missing_history`: PASS.
- `rpc_wrong_network`: PASS.
- `rpc_rate_limited`: PASS.
- `rpc_unavailable`: PASS.
- `rpc_malformed`: PASS.
- `rpc_stale`: PASS.
- `rpc_slow`: PASS.
- `screening_invalid_signature`: PASS.
- `screening_missing_coverage`: PASS.
- `screening_credits_exhausted`: PASS.
- `screening_review`: PASS.
- `screening_block`: PASS.
- `screening_foreign_tenant`: PASS.
- `screening_wrong_network`: PASS.
- `screening_timeout`: PASS.
- `custody_stale_credentials`: PASS.
- `custody_revoked`: PASS.
- `custody_outage`: PASS.
- `contradictory_clear_does_not_replace_original_screening_block`: PASS.
- `revocation_and_suspension_win_before_new_admission`: PASS.
- `provider_signing_denial_preserves_closed_attempt`: PASS.
- `exhausted_new_work_quota_preserves_recovery_reads`: PASS.
- `approved_staff_restriction_lifecycle`: PASS.

## Real local OS-process crashes

- `before_signing_fence`: PASS; application PID 41088 killed, provider PID 42964 survived; one original economic effect and one billable operation.
- `after_signing_provider_commit`: PASS; application PID 44068 killed, provider PID 42964 survived; one original economic effect and one billable operation.
- `before_dispatch_fence`: PASS; application PID 39600 killed, provider PID 42964 survived; one original economic effect and one billable operation.
- `after_provider_commit`: PASS; application PID 44620 killed, provider PID 42964 survived; one original economic effect and one billable operation.
- `after_dispatch_fence`: PASS; application PID 32028 killed, provider PID 42964 survived; original uncertainty retained; new dispatch denied.

The independent fake provider remains in the parent test-controller process while an actual child application process is killed. A fresh child reconciles or attaches the cryptographically checked original signature. No new signing request substitutes for an uncertain result. Before the dispatch fence, rollback permits the original request to proceed. After the fence without a provider result, the original remains unknown. These named barriers do not prove every possible CPU instruction crash point.

- **RSG-G03**: Financial write profiles at 1/2/4 concurrent complete workflows retain per-module latency; signed queues drain 20/300/2500 deliveries with durable lost-ack deduplication. These bounded local profiles do not establish sustained hosted financial TPS or every independent indexer/provider backlog limit.
- **RSG-G05**: A ten-minute soak grows synthetic history from 10000 toward 50000 events and samples resource/connection/WAL behavior. Long-run leak freedom, production retention and archival policy are not certified by this bounded observation.

## Reproduction and evidence

From `C:/Users/hp/God`, run `python tools/check_rsg01.py` with installed offline dependencies and local Docker. The stage logs retain exact results. The gate clears inherited Azums configuration and creates disposable databases; generated QA keys stay private. Individual commands: `python tools/check_rsg01_extension.py process`, `python tools/check_rsg01_extension.py writes`, `python tools/rsg01_resource_faults.py <durability-folder>`, and `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 600`. A focused run is not a substitute for the full final gate.

[Source-bound evidence](../../evidence/reliability/RSG-01/2026-11-21/0075290cde58d052/README.md) retains machine-readable manifests, source hashes, the private source-archive digest, and a write-once local hash index. This is tamper-evident local evidence, not an external attestation. No push, VPS, real provider, real customer credential, real funds or production approval was used.
