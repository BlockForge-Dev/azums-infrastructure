# Scalability benchmarks

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus the unchanged working source fingerprint `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` (818 files). Final gate: `.local/rsg01/final-ad8bd16d4fb7`; QA run `6a632b7d9a48`. All counts below come from this run, not an earlier checkpoint. No push, VPS, mainnet, paid provider credit, real customer credential or real fund was used.

**CONDITIONAL PASS for these resource-bounded local workloads.** Successful HTTP read throughput is not funded settlement throughput. Limits remain enabled; 429/503 are reported separately from successful requests.

Command: `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 120`, invoked by the final gate after its normal API build.

| Profile | Concurrency | Requests | Successful/s | Success p50 / p95 / p99 ms | HTTP results |
| --- | ---: | ---: | ---: | --- | --- |
| A_startup | 10 | 100 | 87.84 | 78.24 / 217.07 / 315.95 | `{"200": 100}` |
| B_growth | 50 | 500 | 33.54 | 633.35 / 946.65 / 996.71 | `{"200": 51, "503": 449}` |
| C_stress_100 | 100 | 1000 | 33.48 | 801.67 / 1146.24 / 1302.26 | `{"200": 75, "503": 925}` |
| C_stress_500 | 500 | 1000 | 39.16 | 688.69 / 1271.48 / 1288.87 | `{"200": 79, "503": 921}` |

The API runs on the same-host WSL virtual interface to honor the existing trusted-hop rule; PostgreSQL is published on loopback only. The ordinary API binary excludes simulation providers. Four synthetic organizations hold 4,000 quarantined wallet rows and 10,000 explicit non-settlement history events. Load uses preseeded, verified QA sessions: `/auth/me` measures session introspection, not password hashing, MFA enrollment or wallet-provider creation throughput. The database is bounded to two CPUs and 1 GiB RAM; the API shares the host, rather than an invented dedicated production allocation. Host: Intel(R) Core(TM) i7-8650U CPU @ 1.90GHz, 8 logical CPUs; physical RAM 31.85 GiB, free RAM 8.60 GiB and free disk 9.66 GiB at gate capture. Other local workloads were not suppressed.

The normal API process peak RSS reported after the profiles was 33.18 MiB. The soak retained 142 request-cycle observations and 11 periodic process/database samples over at least 120 seconds. Periodic RSS ranged from 29.10 to 33.23 MiB; raw CPU, peak RSS, thread count, connections, lock waiters and latency are retained. This duration cannot prove absence of long-run leaks.

The separate in-process handler profiles use 10/50/100/500 concurrency with a smaller QA pool. Their microsecond timings are explicitly labeled and are not mixed with normal HTTP numbers. Raw evidence retains per-profile pool size/idle counts and success/rejection counts.

## Unmeasured workloads

Per-module sustained financial writes, external settlement latency, every provider/indexer/webhook backlog and a production saturation threshold are not established. Existing functional race tests cover those product boundaries but do not supply full throughput/queue-delay distributions. No local rate is extrapolated into a production promise.

## Interpreting overload

These are fixed-request, closed-loop bursts: fast rejection lets clients offer more requests per second. Growth rejected 449 of 500 requests; stress rejected 925 of 1,000 at concurrency 100 and 921 of 1,000 at concurrency 500. This verifies finite backpressure and truthful failure handling, not capacity to serve most offered growth traffic. Successful latency and rejection rates must both inform a future pilot load; no production throughput or availability target is certified.

## Reproduction and evidence

From `C:/Users/hp/God`, first build the SDK runtime with `node apps/web/node_modules/typescript/bin/tsc -p sdk/typescript/tsconfig.json`, then run `python tools/check_rsg01.py` with the existing offline Cargo/Node/Python dependencies and local Docker. It creates new private QA databases and retains logs; no production configuration is inherited. Individual commands below are recorded in its stage logs.

The [source-bound evidence packet](../../evidence/reliability/RSG-01/2026-11-21/8d04c13f112c7f8f/README.md) includes machine-readable results, source hashes and an independently read-back source archive digest. Its `index.json` and `index.sha256` are a local tamper-evident, write-once index, not an external attestation or production trust anchor. Historical acceptance manifests remain unchanged.
