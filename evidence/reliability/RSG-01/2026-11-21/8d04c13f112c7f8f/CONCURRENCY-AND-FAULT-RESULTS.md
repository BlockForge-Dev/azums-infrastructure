# Concurrency and fault results

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus the unchanged working source fingerprint `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` (818 files). Final gate: `.local/rsg01/final-ad8bd16d4fb7`; QA run `6a632b7d9a48`. All counts below come from this run, not an earlier checkpoint. No push, VPS, mainnet, paid provider credit, real customer credential or real fund was used.

**PASS for the executed interleavings; conditional coverage beyond them.**

Commands: `python tools/check_local_funded_workflows.py` with `AZUMS_TEST_RSG01=true` (set privately by the final gate), plus `cargo test --workspace --locked --offline`.

| Scenario | Result |
| --- | --- |
| `checkout_assessment_one_connection_pool` | PASS |
| `50_identical_payouts_changed_key_intent_and_lost_reply` | PASS |
| `16_dispatchers_and_16_reconcilers` | PASS |
| `cancel_after_provider_commit_and_missing_history` | PASS |
| `rpc_wrong_network` | PASS |
| `rpc_rate_limited` | PASS |
| `rpc_unavailable` | PASS |
| `rpc_malformed` | PASS |
| `rpc_stale` | PASS |
| `rpc_slow` | PASS |
| `screening_invalid_signature` | PASS |
| `screening_missing_coverage` | PASS |
| `screening_credits_exhausted` | PASS |
| `screening_review` | PASS |
| `screening_block` | PASS |
| `screening_foreign_tenant` | PASS |
| `screening_wrong_network` | PASS |
| `revocation_and_suspension_win_before_new_admission` | PASS |
| `provider_signing_denial_preserves_closed_attempt` | PASS |
| `exhausted_new_work_quota_preserves_recovery_reads` | PASS |
| `approved_staff_restriction_lifecycle` | PASS |

Fifty simultaneous identical payout requests retain one logical instruction; a different amount under the same key conflicts. Sixteen dispatch callers and sixteen reconciliations retain one original economic effect and one usage source. Cancellation after provider commit leaves dispatch attempt 1 closed; missing history remains uncertain until the original finalized receipt is observed. No automatic new instruction is created.

A retained signing-unknown case deliberately remains under review: no final provider evidence exists, and labeling it successful or failed would be incorrect. Recovery uses the original activity/transaction identity.

The full financial test additionally exercises existing lease replacement, sponsorship/budget races, batches, nonce binding, attestation attempts, original signing archives, concurrent sweep proposals, invoice/usage and webhook replay. Source references and constraints are mapped in FINANCIAL-INVARIANTS.md. These tests do not enumerate all possible schedules.

## Failures, repairs and limits

| Finding | Before | Repair and final check |
| --- | --- | --- |
| RSG-D01 checkout pool starvation | A transaction holder tried to acquire additional connections; the one-connection regression failed with persistence unavailable. | `orders::view_on` reuses the current transaction connection. The regression requires completion within two seconds with one connection. |
| RSG-D02 recovery starvation/resource admission | Shared new-work/read quota left no successful follow-on recovery reads at overload. | Separate persistent work/recovery quotas, bounded tenant lanes and an initial HTTP ceiling refined to 32 under RSG-D04; retain existing financial checks and verify recovery after exhausting ordinary admission. |
| RSG-D03 unreachable native operations | 31 published methods across 28 paths were absent from the Axum router; a normal HTTP compliance probe returned 404. | Register existing handlers and test all 74 methods/63 paths against real router registration and normal-service authorization. |
| RSG-D04 HTTP admission under overload | The 128-handler ceiling with eight database connections recorded one client failure at concurrency 100. | Limit admission to 32, then retest all four profiles with the original zero-unexpected-error assertions, tenant progress, soak and restart checks. Safe rejection is distinct from successful throughput. |
| RSG-R03 missing staff restriction lifecycle | Staff capability was read-only; no complete five-state journal existed. | Implement the separately founder-approved dedicated scope, five-minute MFA, revision/audit/idempotency constraints and existing Lovable controls. QA tests cover conflicting reviewers, revocation and audit rollback; no real grant was created. |

- **RSG-G02 (phase 3)**: Financial futures are cancelled deterministically after a committed dispatch/provider effect; actual API and observer OS kills are separate drills. A funded kill with an independently surviving provider process is not certified.
- **RSG-G03 (phase 9)**: Normal HTTP reads, synthetic history, bounded soak and in-process financial races are measured. These do not establish sustained funded throughput or every module write capacity/backlog-drain limit.
- **RSG-G04 (phase 10)**: PostgreSQL ENOSPC is injected in an 8 MiB RAM-backed tablespace, with CPU/memory bounds on the database. Whole host/PGDATA exhaustion and OOM are not exercised.
- **RSG-G05 (phase 11)**: A bounded two-minute soak and explicitly synthetic historical rows are recorded. This cannot establish long-run leak freedom, production retention or hosted capacity.
- **RSG-G06 (phase 5)**: Executed RPC, signing, screening and payment verification cases are listed. Automatic multi-provider failover and universal jitter/circuit-breaker behavior are not asserted.

## Reproduction and evidence

From `C:/Users/hp/God`, first build the SDK runtime with `node apps/web/node_modules/typescript/bin/tsc -p sdk/typescript/tsconfig.json`, then run `python tools/check_rsg01.py` with the existing offline Cargo/Node/Python dependencies and local Docker. It creates new private QA databases and retains logs; no production configuration is inherited. Individual commands below are recorded in its stage logs.

The [source-bound evidence packet](../../evidence/reliability/RSG-01/2026-11-21/8d04c13f112c7f8f/README.md) includes machine-readable results, source hashes and an independently read-back source archive digest. Its `index.json` and `index.sha256` are a local tamper-evident, write-once index, not an external attestation or production trust anchor. Historical acceptance manifests remain unchanged.
