# RSG-01 local reliability review

**Executed local checks: PASS. Full RSG-01 certification: NOT MET.** The specific unexecuted requirements in `validation.json` remain acceptance gates; test counts do not waive them. No production or external provider certification is claimed.

Source `0075290cde58d052c1196bf2b6ccc36a5476c0fa1888a93df0e9c946a0ad90b4` binds 825 files against unchanged base commit `1e011868d8198afb5e3aa5072ab49f6204822e16`. All checks in this packet ran against this final source. No prior backend check is silently reused. The baseline independently verified all 721 previous source hashes and reproduced the earlier financial suite before fixes.

- 274 regular Rust tests and 164 frontend tests passed.
- 29 recorded final stages passed, including normal builds, contracts, security scans, infrastructure tests, actual HTTP load, restore and fault drills.
- 28 new financial reliability scenarios and four bounded in-process load profiles passed.
- Normal HTTP startup/growth/stress profiles, a ten-minute soak, 4,000 quarantined wallet records and history growth toward 50,000 synthetic events are separate from genuine provider wallets or funded capacity.
- Five actual application process-crash cases with a surviving independent fake provider, concurrent full financial-write profiles and signed backlog delivery profiles passed. See their separate machine-readable manifests.
- PostgreSQL restart, connection termination, two retained/restored recovery points, corrupt-backup rejection, PGDATA volume exhaustion and actual cgroup OOM passed. See the full financial restore for table, sequence, archive and receipt checks.

## Repairs

1. Checkout assessment reuses its transaction connection. The former implementation failed a one-connection regression; the corrected path completes under a two-second deadline.
2. Native financial requests have bounded tenant/work/recovery capacity, separate quotas for recovery reads and a process request ceiling. Limits remain enabled during stress tests.
3. Published native routes are checked against actual Axum registration. Missing gas, cross-chain and compliance route registrations were added to their existing handlers, retaining existing permission and signing rules.
4. The explicitly approved staff restriction lifecycle uses a separate current grant, recent MFA, organization locking, revision checks, immutable original responses and atomic audit records. It cannot sign, transfer funds or revive a closed financial attempt. No real staff account is granted access.
5. The normal HTTP admission ceiling is 32 handlers for the eight-connection pool. A 128-handler ceiling produced one client failure at concurrency 100; the lower bound is retested with the original strict assertions, including 500 concurrent requests. Safe overload rejection is reported separately from successful capacity.
6. Webhook rotation now counts active endpoints; additive migration 0066 bounds URL uniqueness to active destinations. The five-active bound and all old history remain. Both retained failing-before defects are retested after the fix. Bounded deterministic retry jitter spreads notification retries while retaining the eight-attempt terminal bound; economic dispatch gains no retries.

## Limits and next acceptance gates

- **RSG-G03**: Financial write profiles at 1/2/4 concurrent complete workflows retain per-module latency; signed queues drain 20/300/2500 deliveries with durable lost-ack deduplication. These bounded local profiles do not establish sustained hosted financial TPS or every independent indexer/provider backlog limit.
- **RSG-G05**: A ten-minute soak grows synthetic history from 10000 toward 50000 events and samples resource/connection/WAL behavior. Long-run leak freedom, production retention and archival policy are not certified by this bounded observation.

Official USDT, customer device ownership, accepted external screening, real funded providers, the agreed external webhook receiver and production acceptance remain separate. Fake TEST_USDT and QA signing/screening are excluded from default API/worker builds.

## Reproduction and integrity

Run `python tools/check_rsg01.py` locally with installed offline dependencies and Docker. Then `python tools/publish_rsg01.py <completed-gate-folder> <pre-change-baseline-folder>` creates a new packet. Earlier evidence is never overwritten.

Private logs: `.local/rsg01/final-642483388ca1`. QA run: `aa6a98723565`. The source archive stays private at `.local\rsg01-checkpoints\0075290cde58d052c1196bf2b6ccc36a5476c0fa1888a93df0e9c946a0ad90b4.zip` with SHA-256 `bbc67e80724511dda7b39dd21633fd26f63ed3ef45abcadce7720929db4909cd`. `index.json` hashes every public packet artifact; `index.sha256` is its root digest. This is a local write-once, tamper-evident index, not a production trust anchor.

Nothing was pushed or deployed. No VPS, production credential, real customer wallet, paid provider credit or real fund was used.

`stage-logs.json` binds every retained final stage log without publishing its contents. The architecture, incident runbooks and approved admin proposal remain supporting design references; current measurements and verdicts are in the nine required reports and machine-readable manifests.
