# RSG-01 executive report

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus the unchanged working source fingerprint `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` (818 files). Final gate: `.local/rsg01/final-ad8bd16d4fb7`; QA run `6a632b7d9a48`. All counts below come from this run, not an earlier checkpoint. No push, VPS, mainnet, paid provider credit, real customer credential or real fund was used.

**Every recorded final local stage passed. Full RSG-01 certification is not granted.**

The full lint gate passes with zero errors; 20 existing nonfatal React hook/Fast Refresh warnings remain recorded as technical debt. No lint rule was relaxed.

The run passed 273 regular Rust tests, 164 frontend tests and 25 final stages. Its separate database integration test validated the existing financial suite and 21 added reliability cases. 56 actual Rust response documents were checked against OpenAPI, with frontend decoding checks; restore matched 214 tables and their sequences. Local financial simulation is not external provider acceptance.

## Separate verdicts

| Area | Verdict | Boundary |
| --- | --- | --- |
| Functional correctness | PASS | Recorded local workflows, contracts and UI behaviors. |
| Financial correctness | PASS | Executed local invariants; no unauthorized duplicate economic effect or unexplained accepted amount/usage mismatch observed. |
| Concurrency/idempotency | PASS | Recorded request, worker, reconciliation, revision and replay interleavings. |
| Failure resilience | CONDITIONAL PASS | Executed deterministic financial faults and process drills; not every independently surviving-provider OS-kill boundary. |
| Data durability/recovery | PASS | Full local restore, original evidence verification and bounded PostgreSQL durability drills. Production disaster recovery is not tested. |
| Security/tenant isolation | PASS | Recorded session, scope, current grant, MFA, tenant, signature, feature and credential-pattern checks. This is not an independent penetration test. |
| Scalability | CONDITIONAL PASS | Exact local read profiles and financial races below; not a sustained funded-write capacity promise. |
| Operational observability | CONDITIONAL PASS | Correlation, durable attempts/cursors/audit, measured resources and incident runbooks; hosted alert delivery/response is not tested. |
| Local acceptance readiness | CONDITIONAL PASS | Every recorded final stage passed; specific remaining local coverage limits remain open. Full RSG-01 certification is withheld. |
| External integration/production | NOT TESTED | Real devices/providers, official assets, funded chain execution, external receiver and commercial/security approvals are outside this local gate. |

## Defects and authorized changes

| Finding | Before | Repair and final check |
| --- | --- | --- |
| RSG-D01 checkout pool starvation | A transaction holder tried to acquire additional connections; the one-connection regression failed with persistence unavailable. | `orders::view_on` reuses the current transaction connection. The regression requires completion within two seconds with one connection. |
| RSG-D02 recovery starvation/resource admission | Shared new-work/read quota left no successful follow-on recovery reads at overload. | Separate persistent work/recovery quotas, bounded tenant lanes and an initial HTTP ceiling refined to 32 under RSG-D04; retain existing financial checks and verify recovery after exhausting ordinary admission. |
| RSG-D03 unreachable native operations | 31 published methods across 28 paths were absent from the Axum router; a normal HTTP compliance probe returned 404. | Register existing handlers and test all 74 methods/63 paths against real router registration and normal-service authorization. |
| RSG-D04 HTTP admission under overload | The 128-handler ceiling with eight database connections recorded one client failure at concurrency 100. | Limit admission to 32, then retest all four profiles with the original zero-unexpected-error assertions, tenant progress, soak and restart checks. Safe rejection is distinct from successful throughput. |
| RSG-R03 missing staff restriction lifecycle | Staff capability was read-only; no complete five-state journal existed. | Implement the separately founder-approved dedicated scope, five-minute MFA, revision/audit/idempotency constraints and existing Lovable controls. QA tests cover conflicting reviewers, revocation and audit rollback; no real grant was created. |

## Final gate

| Stage | Result | Seconds |
| --- | --- | ---: |
| `format` | PASS; source unchanged | 6.528 |
| `native_route_contract` | PASS; source unchanged | 0.434 |
| `rust` | PASS; source unchanged | 60.032 |
| `clippy` | PASS; source unchanged | 6.097 |
| `normal_build` | PASS; source unchanged | 4.347 |
| `financial` | PASS; source unchanged | 215.007 |
| `staff` | PASS; source unchanged | 30.450 |
| `observer` | PASS; source unchanged | 25.471 |
| `webhook_tls` | PASS; source unchanged | 7.852 |
| `smtp` | PASS; source unchanged | 49.203 |
| `mfa_smtp` | PASS; source unchanged | 38.442 |
| `website_smtp` | PASS; source unchanged | 61.319 |
| `audit` | PASS; source unchanged | 2.685 |
| `commercial_contract` | PASS; source unchanged | 1.371 |
| `frontend_contract` | PASS; source unchanged | 1.541 |
| `default_feature_boundary` | PASS; source unchanged | 9.318 |
| `typescript` | PASS; source unchanged | 44.982 |
| `frontend_tests` | PASS; source unchanged | 173.264 |
| `frontend_lint` | PASS; source unchanged | 19.289 |
| `frontend_build` | PASS; source unchanged | 16.831 |
| `sdk_typescript` | PASS; source unchanged | 1.561 |
| `financial_restore` | PASS; source unchanged | 83.556 |
| `durability` | PASS; source unchanged | 47.978 |
| `runtime_capacity_soak` | PASS; source unchanged | 158.924 |
| `credential_scan` | PASS; source unchanged | 47.658 |

## Phase coverage

| Phase | Recorded coverage and limit |
| --- | --- |
| 0 baseline | Verified all 721 previous hashes and archive/component-difference records; reproduced the prior financial suite in `af411255ea00`; retained original evidence and exact hardware. |
| 1 invariants | 31-entry code/constraint/test register; full financial regression plus adversarial positive/negative cases. Scope is executed scenarios, not exhaustive state-space proof. |
| 2 concurrency | Identical payouts, competing dispatch/reconciliation, current-policy budget and lease races, staff revision conflict, usage/invoice and event replay. |
| 3 crash/durability | Provider-after-commit cancellation, connection termination, PostgreSQL KILL/WAL restart, actual API/observer kill/restart and bounded ENOSPC. See the precise OS-kill coverage limit. |
| 4 chain faults | Existing Solana/Base finality, wrong identities, nonce/gas/signature/fee vectors; original CCTP source/attestation/destination journals and recovery. All simulated. |
| 5 providers | Fault-injected RPC, customer signing and signed screening; payment verification/callback negatives. No genuine vendor certification or automatic failover promise. |
| 6 security/admin | Current tenant/scope/session checks plus the explicitly approved staff lifecycle. No grants to real accounts. |
| 7 webhooks | Durable signed outbox, retries, fencing, exhaustion/replay and real local TLS receiver timeout after receiver commit; no second receiver financial effect. External delivery remains unconfigured. |
| 8 backup/restore | All current tables/sequences, retained evidence/signatures, FK/uniqueness checks, two restored recovery points and corrupt-backup rejection. |
| 9 capacity | Four normal HTTP and four in-process handler profiles, 4,000 synthetic wallet rows and 10,000 history events. Sustained write/fan-out/indexer throughput remains unmeasured. |
| 10 backpressure | Finite ingress/tenant/lane/pool/quota limits, separate recovery access and safe rejections; controlled tablespace ENOSPC, not whole-host exhaustion. |
| 11 growth/soak | Bounded soak with periodic resource and connection samples, WAL growth, history query/index and VACUUM observations. No long-horizon archival/leak certificate. |
| 12 API/UI/SDK | Actual Rust response decoding, UI degradation/uncertainty/duplicate-confirmation tests, frontend build/lint/types and SDK typecheck. |
| 13 adversarial | Deterministically seeded amount/classification corpora, signed-screen mutations, malformed inputs, webhook HMAC and independent receipt verification. Bounded tests, not unbounded fuzzing. |
| 14 incidents | Runbooks define detection, original-state inspection, containment and truthful recovery; no hosted alert delivery or staffed on-call exercise. |
| 15 objectives | Proposed SLO/RTO/RPO definitions are separate from observations and contractual commitments. |
| 16 repairs | Four reproduced defects and one separately approved missing capability, with final regression evidence. No new broker/backend/auth provider. |
| 17 acceptance | Fresh final stages, source stability, default-feature/credential checks, indexed reports and private source archive. Full certification remains conditional. |

## Resource and scope limitations

- **RSG-G02 (phase 3)**: Financial futures are cancelled deterministically after a committed dispatch/provider effect; actual API and observer OS kills are separate drills. A funded kill with an independently surviving provider process is not certified.
- **RSG-G03 (phase 9)**: Normal HTTP reads, synthetic history, bounded soak and in-process financial races are measured. These do not establish sustained funded throughput or every module write capacity/backlog-drain limit.
- **RSG-G04 (phase 10)**: PostgreSQL ENOSPC is injected in an 8 MiB RAM-backed tablespace, with CPU/memory bounds on the database. Whole host/PGDATA exhaustion and OOM are not exercised.
- **RSG-G05 (phase 11)**: A bounded two-minute soak and explicitly synthetic historical rows are recorded. This cannot establish long-run leak freedom, production retention or hosted capacity.
- **RSG-G06 (phase 5)**: Executed RPC, signing, screening and payment verification cases are listed. Automatic multi-provider failover and universal jitter/circuit-breaker behavior are not asserted.

The earlier full gate `final-f2bdf6f65599` was superseded when the approved staff scope was implemented. `final-8e2f228e3b76` was superseded to bind SDK/infrastructure inputs and add its typecheck. `final-78c9e089f635` passed Rust, financial and all 164 frontend tests, then failed lint on the added reliability test formatting. That formatting was corrected and every final stage was rerun. None of the superseded successful stages is substituted for a final-source stage. Gate `final-9e6ae96bf58e` passed financial checks but failed the website fixture when sequential requests crossed a fixed quota-minute boundary. The fixture now aligns with the database clock and requires a concurrent burst to complete in the same measured window, with five accepted requests and one 429. The application limiter is unchanged. Every main final stage was rerun after this harness correction. Gate `final-5e680000c6ab` passed 164 frontend tests and a full 214-table restore, then recorded one client failure in the concurrency-100 HTTP profile. The admission ceiling was reduced from 128 to 32. Focused profiles at 10/50/100/500, soak and restart checks passed without weakening assertions, and every main stage was rerun. The original failure detail was not retained by the old harness, so it is reported as a client failure rather than a proven socket timeout. The focused staff run `677a61a2f3e9` is developmental evidence only.

## Reproduction and evidence

From `C:/Users/hp/God`, first build the SDK runtime with `node apps/web/node_modules/typescript/bin/tsc -p sdk/typescript/tsconfig.json`, then run `python tools/check_rsg01.py` with the existing offline Cargo/Node/Python dependencies and local Docker. It creates new private QA databases and retains logs; no production configuration is inherited. Individual commands below are recorded in its stage logs.

The [source-bound evidence packet](../../evidence/reliability/RSG-01/2026-11-21/8d04c13f112c7f8f/README.md) includes machine-readable results, source hashes and an independently read-back source archive digest. Its `index.json` and `index.sha256` are a local tamper-evident, write-once index, not an external attestation or production trust anchor. Historical acceptance manifests remain unchanged.
