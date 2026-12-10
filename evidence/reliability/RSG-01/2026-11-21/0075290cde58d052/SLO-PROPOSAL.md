# Proposed service objectives

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `0075290cde58d052c1196bf2b6ccc36a5476c0fa1888a93df0e9c946a0ad90b4` (825 files). Gate: `.local\rsg01\final-642483388ca1`; primary QA: `aa6a98723565`. The unchanged Git commit alone does not identify these uncommitted changes.

**CONDITIONAL PASS as a measurement proposal; no contractual SLA is achieved.**

| Signal | Measurement and proposed acceptance | Exclusion / current evidence |
| --- | --- | --- |
| API availability/latency | Count valid requests and p50/p95/p99 successes; report rejects/errors separately. Establish pilot targets under an agreed offered load. | Local profiles and bounded soak; not hosted uptime. |
| Deposit detection/indexer recovery | Finality-eligible first observation to retained canonical deposit, plus backlog age/drain. | External chain/provider delay separate; local observer faults tested. |
| Payout verification | Original dispatch fence to independently verified original finality or explicit unknown/review. | Never use an HTTP success as settlement. |
| Webhook delivery/backlog | Event commit to receiver acknowledgement, retries/queue age/dead letters and unique receiver effects. | Local queue/HMAC/TLS observed; external receiver absent. |
| Reconciliation | Every eligible original effect has one canonical usage/evidence record; mismatch count zero in accepted scenarios. | Local exact-money and duplicate cases; vendor acceptance pending. |
| Incident detection/response | Alert age, acknowledgement, containment and evidence-based recovery timestamps. | Runbooks/local drills; hosted alerts and staffed response not tested. |
| Backup/restore | Verified backup integrity, accepted restore time and loss window for an independently restored environment. | Local table/sequence/receipt restore; offsite retention not tested. |

The 600-second local soak cannot establish 99.9% uptime, long-run leak freedom or production retention. Targets need approved workload, resource allocation, provider terms and longer observation.

Proposed controlled-pilot targets, pending approval: 99.9% eligible API success over 30 days; bounded-read p95 below 500 ms and p99 below one second at an accepted offered load; deposit and payout verification p95 below 120 seconds after original eligible finality is available; indexer safe-checkpoint recovery within five minutes of provider restoration; healthy-receiver webhook delivery p95 below 60 seconds; zero unexplained reconciliation mismatches with detection within five minutes; a defined pilot backlog drained within ten minutes; severe incident detection within two minutes, acknowledgement within 15 minutes and documented containment within 30 minutes. A future approved backup/WAL design targets RPO at most 15 minutes and full validated restore RTO at most 30 minutes for a defined dataset. None of these hosted targets is accepted by this local run.

- **RSG-G03**: Financial write profiles at 1/2/4 concurrent complete workflows retain per-module latency; signed queues drain 20/300/2500 deliveries with durable lost-ack deduplication. These bounded local profiles do not establish sustained hosted financial TPS or every independent indexer/provider backlog limit.
- **RSG-G05**: A ten-minute soak grows synthetic history from 10000 toward 50000 events and samples resource/connection/WAL behavior. Long-run leak freedom, production retention and archival policy are not certified by this bounded observation.

## Reproduction and evidence

From `C:/Users/hp/God`, run `python tools/check_rsg01.py` with installed offline dependencies and local Docker. The stage logs retain exact results. The gate clears inherited Azums configuration and creates disposable databases; generated QA keys stay private. Individual commands: `python tools/check_rsg01_extension.py process`, `python tools/check_rsg01_extension.py writes`, `python tools/rsg01_resource_faults.py <durability-folder>`, and `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 600`. A focused run is not a substitute for the full final gate.

[Source-bound evidence](../../evidence/reliability/RSG-01/2026-11-21/0075290cde58d052/README.md) retains machine-readable manifests, source hashes, the private source-archive digest, and a write-once local hash index. This is tamper-evident local evidence, not an external attestation. No push, VPS, real provider, real customer credential, real funds or production approval was used.
