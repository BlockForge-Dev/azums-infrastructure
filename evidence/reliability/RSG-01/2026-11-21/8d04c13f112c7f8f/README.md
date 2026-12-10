# RSG-01 local reliability review

**Executed local checks: PASS. Full RSG-01 certification: NOT MET.** The specific unexecuted requirements in `validation.json` remain acceptance gates; test counts do not waive them. No production or external provider certification is claimed.

Source `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` binds 818 files against unchanged base commit `1e011868d8198afb5e3aa5072ab49f6204822e16`. All checks in this packet ran against this final source. No prior backend check is silently reused. The baseline independently verified all 721 previous source hashes and reproduced the earlier financial suite before fixes.

- 273 regular Rust tests and 164 frontend tests passed.
- 25 recorded final stages passed, including normal builds, contracts, security scans, infrastructure tests, actual HTTP load, restore and fault drills.
- 21 new financial reliability scenarios and four bounded in-process load profiles passed.
- Normal HTTP startup/growth/stress profiles, a bounded soak, 4,000 newly seeded quarantined wallet records and 10,000 synthetic history events are recorded separately from genuine provider wallets or funded capacity.
- PostgreSQL restart, connection termination, two retained/restored recovery points, corrupt-backup rejection and bounded tablespace ENOSPC passed. See the full financial restore for table, sequence, archive and receipt checks.

## Repairs

1. Checkout assessment reuses its transaction connection. The former implementation failed a one-connection regression; the corrected path completes under a two-second deadline.
2. Native financial requests have bounded tenant/work/recovery capacity, separate quotas for recovery reads and a process request ceiling. Limits remain enabled during stress tests.
3. Published native routes are checked against actual Axum registration. Missing gas, cross-chain and compliance route registrations were added to their existing handlers, retaining existing permission and signing rules.
4. The explicitly approved staff restriction lifecycle uses a separate current grant, recent MFA, organization locking, revision checks, immutable original responses and atomic audit records. It cannot sign, transfer funds or revive a closed financial attempt. No real staff account is granted access.
5. The normal HTTP admission ceiling is 32 handlers for the eight-connection pool. A 128-handler ceiling produced one client failure at concurrency 100; the lower bound is retested with the original strict assertions, including 500 concurrent requests. Safe overload rejection is reported separately from successful capacity.

## Limits and next acceptance gates

- **RSG-G02**: Financial futures are cancelled deterministically after a committed dispatch/provider effect; actual API and observer OS kills are separate drills. A funded kill with an independently surviving provider process is not certified.
- **RSG-G03**: Normal HTTP reads, synthetic history, bounded soak and in-process financial races are measured. These do not establish sustained funded throughput or every module write capacity/backlog-drain limit.
- **RSG-G04**: PostgreSQL ENOSPC is injected in an 8 MiB RAM-backed tablespace, with CPU/memory bounds on the database. Whole host/PGDATA exhaustion and OOM are not exercised.
- **RSG-G05**: A bounded two-minute soak and explicitly synthetic historical rows are recorded. This cannot establish long-run leak freedom, production retention or hosted capacity.
- **RSG-G06**: Executed RPC, signing, screening and payment verification cases are listed. Automatic multi-provider failover and universal jitter/circuit-breaker behavior are not asserted.

Official USDT, customer device ownership, accepted external screening, real funded providers, the agreed external webhook receiver and production acceptance remain separate. Fake TEST_USDT and QA signing/screening are excluded from default API/worker builds.

## Reproduction and integrity

Run `python tools/check_rsg01.py` locally with installed offline dependencies and Docker. Then `python tools/publish_rsg01.py <completed-gate-folder> <pre-change-baseline-folder>` creates a new packet. Earlier evidence is never overwritten.

Private logs: `.local/rsg01/final-ad8bd16d4fb7`. QA run: `6a632b7d9a48`. The source archive stays private at `.local\rsg01-checkpoints\8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d.zip` with SHA-256 `bcc69ed73f53db1d07222527435b726daf163003d79717f29ccdde2599840409`. `index.json` hashes every public packet artifact; `index.sha256` is its root digest. This is a local write-once, tamper-evident index, not a production trust anchor.

Nothing was pushed or deployed. No VPS, production credential, real customer wallet, paid provider credit or real fund was used.
