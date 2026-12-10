# Scalability benchmarks

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `0075290cde58d052c1196bf2b6ccc36a5476c0fa1888a93df0e9c946a0ad90b4` (825 files). Gate: `.local\rsg01\final-642483388ca1`; primary QA: `aa6a98723565`. The unchanged Git commit alone does not identify these uncommitted changes.

**CONDITIONAL PASS for measured resource-bounded workloads.**

| HTTP profile | Concurrency | Requests | Successful/s | p50/p95/p99 ms | HTTP counts |
| --- | ---: | ---: | ---: | --- | --- |
| A_startup | 10 | 100 | 30.51 | 276.86/567.92/760.51 | `{"200": 100}` |
| B_growth | 50 | 500 | 24.99 | 791.52/1312.04/1363.71 | `{"200": 48, "503": 452}` |
| C_stress_100 | 100 | 1000 | 26.61 | 853.25/1263.41/1301.08 | `{"200": 51, "503": 949}` |
| C_stress_500 | 500 | 1000 | 40.18 | 594.89/890.51/924.58 | `{"200": 65, "503": 935}` |

429/503 are safe overload rejections, not successful capacity. Transport errors are never automatically retried by the load client. Keepalive is per thread; the API admission ceiling remains 32 with an eight-connection normal pool.

## Financial writes

| Profile | Parallel workflows | Seconds | Handler calls | Economic effects |
| --- | ---: | ---: | ---: | ---: |
| A_funded | 1 | 65.446 | 87 | 12 |
| B_funded | 2 | 65.179 | 174 | 24 |
| C_funded | 4 | 64.379 | 348 | 48 |

Each workflow creates isolated QA wallets and exercises collections, checkout, payouts, batch, treasury, sponsorship, recovery, signed outcomes and usage/invoices. This is in-process handler throughput with a 16-connection QA pool and a loopback simulated provider, not HTTP or blockchain settlement TPS. Per-module/path/method call counts and p50/p95/p99 microseconds are retained in `financial-writes.json`.

These timings cover successful workflow handler calls; expected negative budget probes are recorded separately. The positive cohort has an explicit 80,000-lamport QA-only allowance for eight sponsored 10,000-lamport fees. Four further sponsored requests must fail after that allowance is consumed; no real budget or application limit is raised.

## Signed webhook backlog

| Profile | Deliveries | Workers | Attempts | Drain seconds | Deliveries/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| A_queue | 20 | 1 | 40 | 13.433 | 1.49 |
| B_queue | 300 | 4 | 400 | 24.727 | 12.13 |
| C_queue | 2500 | 8 | 2600 | 67.195 | 37.20 |

The receiver commits durably before selected acknowledgements are lost. Receiver effects equal unique logical events across all endpoints and retries; delivery records equal unique endpoint deliveries. Real retry waits are respected. Claim/finish, HMAC and durable receiver handling are measured here; local HTTPS transport has its separate test. Synthetic notification events never create settlement or new financial usage.

Late retries also exercise out-of-order consumer handling: the highest accepted sequence never regresses, each logical event applies once across endpoints, and observed out-of-order counts are retained per profile.

The soak requested 600 seconds, retained 50 process/database samples, and observed sampled RSS 28.76–33.45 MiB. The dataset grew from 10,000 to 50,000 synthetic history events while serving traffic. Initial 4,000 quarantined wallet rows are synthetic records, not provider wallet creations. Before/after query plans, WAL, locks and vacuum observations are retained.

- **RSG-G03**: Financial write profiles at 1/2/4 concurrent complete workflows retain per-module latency; signed queues drain 20/300/2500 deliveries with durable lost-ack deduplication. These bounded local profiles do not establish sustained hosted financial TPS or every independent indexer/provider backlog limit.
- **RSG-G05**: A ten-minute soak grows synthetic history from 10000 toward 50000 events and samples resource/connection/WAL behavior. Long-run leak freedom, production retention and archival policy are not certified by this bounded observation.

## Reproduction and evidence

From `C:/Users/hp/God`, run `python tools/check_rsg01.py` with installed offline dependencies and local Docker. The stage logs retain exact results. The gate clears inherited Azums configuration and creates disposable databases; generated QA keys stay private. Individual commands: `python tools/check_rsg01_extension.py process`, `python tools/check_rsg01_extension.py writes`, `python tools/rsg01_resource_faults.py <durability-folder>`, and `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 600`. A focused run is not a substitute for the full final gate.

[Source-bound evidence](../../evidence/reliability/RSG-01/2026-11-21/0075290cde58d052/README.md) retains machine-readable manifests, source hashes, the private source-archive digest, and a write-once local hash index. This is tamper-evident local evidence, not an external attestation. No push, VPS, real provider, real customer credential, real funds or production approval was used.
