# Recovery and disaster readiness

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `0075290cde58d052c1196bf2b6ccc36a5476c0fa1888a93df0e9c946a0ad90b4` (825 files). Gate: `.local\rsg01\final-642483388ca1`; primary QA: `aa6a98723565`. The unchanged Git commit alone does not identify these uncommitted changes.

**PASS for executed local restore/resource drills. Hosted disaster recovery is NOT TESTED.**

The full financial restore validation is `.local\commercial-qa\aa6a98723565\restore-0cf1cc12fbb1\validation.json`. It checks every current public table and sequence, financial evidence, original signatures, receipt verification, uniqueness, foreign keys and approved staff/revocation history. Two retained recovery points, connection termination, PostgreSQL KILL/WAL restart and corrupt-backup refusal are independently exercised.

- `pgdata_full`: PASS; 214 original table fingerprints preserved; uncommitted write rolled back; 19.142 seconds.
- `cgroup_oom`: PASS; 214 original table fingerprints preserved; uncommitted write rolled back; 40.345 seconds.

The ENOSPC drill fills the actual isolated PGDATA filesystem, rejects writes, frees only test-owned pressure/reserve files and restarts PostgreSQL on the same mount. It never deletes PostgreSQL data. The OOM drill requires an observed cgroup `oom_kill` increment and database recovery. Neither drill substitutes fake error returns for resource exhaustion.

- `before_signing_fence`: PASS; application PID 41088 killed, provider PID 42964 survived; one original economic effect and one billable operation.
- `after_signing_provider_commit`: PASS; application PID 44068 killed, provider PID 42964 survived; one original economic effect and one billable operation.
- `before_dispatch_fence`: PASS; application PID 39600 killed, provider PID 42964 survived; one original economic effect and one billable operation.
- `after_provider_commit`: PASS; application PID 44620 killed, provider PID 42964 survived; one original economic effect and one billable operation.
- `after_dispatch_fence`: PASS; application PID 32028 killed, provider PID 42964 survived; original uncertainty retained; new dispatch denied.

Restore duration is a laptop observation, not an accepted RTO. Retained local backups are not offsite recovery or production RPO.

- **RSG-G03**: Financial write profiles at 1/2/4 concurrent complete workflows retain per-module latency; signed queues drain 20/300/2500 deliveries with durable lost-ack deduplication. These bounded local profiles do not establish sustained hosted financial TPS or every independent indexer/provider backlog limit.
- **RSG-G05**: A ten-minute soak grows synthetic history from 10000 toward 50000 events and samples resource/connection/WAL behavior. Long-run leak freedom, production retention and archival policy are not certified by this bounded observation.

## Reproduction and evidence

From `C:/Users/hp/God`, run `python tools/check_rsg01.py` with installed offline dependencies and local Docker. The stage logs retain exact results. The gate clears inherited Azums configuration and creates disposable databases; generated QA keys stay private. Individual commands: `python tools/check_rsg01_extension.py process`, `python tools/check_rsg01_extension.py writes`, `python tools/rsg01_resource_faults.py <durability-folder>`, and `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 600`. A focused run is not a substitute for the full final gate.

[Source-bound evidence](../../evidence/reliability/RSG-01/2026-11-21/0075290cde58d052/README.md) retains machine-readable manifests, source hashes, the private source-archive digest, and a write-once local hash index. This is tamper-evident local evidence, not an external attestation. No push, VPS, real provider, real customer credential, real funds or production approval was used.
