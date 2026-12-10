# Recovery and disaster readiness

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus the unchanged working source fingerprint `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` (818 files). Final gate: `.local/rsg01/final-ad8bd16d4fb7`; QA run `6a632b7d9a48`. All counts below come from this run, not an earlier checkpoint. No push, VPS, mainnet, paid provider credit, real customer credential or real fund was used.

**PASS for the recorded local drills. Production disaster recovery: NOT TESTED.**

Commands: `python tools/check_local_native_restore.py <validated-qa-run>`, `python tools/rsg01_durability.py <validated-qa-run>` and `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 120`. These tools validate QA folder/container labels and cannot accept a VPS database URL.

The full financial restore matched all 214 public tables and sequence values, preserved foreign-key and original uniqueness/append-only protections, independently verified 4 company receipts and authenticated original cross-chain/sponsored transaction evidence. It preserved staff restriction/revocation history. Measured complete local drill duration: 78.416 seconds; this includes startup, dump, restore and verification, not just database import. The earlier 273.086-second checkpoint is not silently relabeled as this run. The complete restore uses Docker engine defaults, unlike the separately capped two-CPU/1-GiB durability and HTTP databases; competing host work and the expanded dataset prevent an apples-to-apples performance improvement claim. A separate additive-upgrade probe restored a validated populated schema-64 recovery point, applied migration 0065, and verified unchanged row fingerprints across all 212 original tables. No grant, restriction or existing-session MFA upgrade was created.

| Drill | Result | Elapsed seconds |
| --- | --- | ---: |
| restore_point_1_and_validated_foreign_keys | PASS | 8.279 |
| database_connection_termination_rolls_back_uncommitted_work | PASS | 0.187 |
| postgres_kill_restart_wal_recovery | PASS | 5.844 |
| two_retained_points_and_corrupted_backup_rejection | PASS | 9.826 |
| bounded_postgres_tablespace_exhaustion | PASS | 5.474 |

A killed PostgreSQL connection rolls back its uncommitted insert. An actual PostgreSQL KILL/WAL restart preserves committed records and removes uncommitted work. Both retained recovery points are restored and fingerprinted; a deliberately truncated copy fails restoration, while original dumps remain intact. A bounded 8 MiB tablespace reaches PostgreSQL ENOSPC and rolls back its failed insert without changing authoritative financial records.

Actual API and observer process termination/restart are also exercised against the ordinary binary. Their test environment mounts no provider credentials and leaves execution disabled. Financial cancellation after a committed fake-provider effect is a separate deterministic drill; it is not a claim that every funded OS-crash boundary was exercised with an independently surviving provider process.

Unknown signing/dispatch outcomes remain closed to new economic retries until original evidence resolves them. A retained signing-unknown case is intentionally review-required, not hidden as success. Original CCTP burn identities remain retained across attestation/destination interruptions; a destination delay never authorizes another burn.

## Objectives and remaining work

The proposed 30-minute RTO and 15-minute future backup RPO are planning targets, not achieved commitments. Local dumps are not continuous WAL archiving, offsite encrypted recovery or a hosted incident exercise. Whole-host disk/OOM, every financial write crash boundary, independent operator restore and hosted alert/detection acceptance remain open. See INCIDENT-RUNBOOKS.md and SLO-PROPOSAL.md.

## Reproduction and evidence

From `C:/Users/hp/God`, first build the SDK runtime with `node apps/web/node_modules/typescript/bin/tsc -p sdk/typescript/tsconfig.json`, then run `python tools/check_rsg01.py` with the existing offline Cargo/Node/Python dependencies and local Docker. It creates new private QA databases and retains logs; no production configuration is inherited. Individual commands below are recorded in its stage logs.

The [source-bound evidence packet](../../evidence/reliability/RSG-01/2026-11-21/8d04c13f112c7f8f/README.md) includes machine-readable results, source hashes and an independently read-back source archive digest. Its `index.json` and `index.sha256` are a local tamper-evident, write-once index, not an external attestation or production trust anchor. Historical acceptance manifests remain unchanged.
