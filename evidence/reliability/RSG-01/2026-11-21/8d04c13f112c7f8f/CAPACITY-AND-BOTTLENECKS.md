# Capacity and bottlenecks

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus the unchanged working source fingerprint `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` (818 files). Final gate: `.local/rsg01/final-ad8bd16d4fb7`; QA run `6a632b7d9a48`. All counts below come from this run, not an earlier checkpoint. No push, VPS, mainnet, paid provider credit, real customer credential or real fund was used.

**CONDITIONAL PASS.** The first intentional limiting boundary is finite admission, not an unlimited funded transaction queue.

| Profile | Concurrency | Requests | Successful/s | Success p50 / p95 / p99 ms | HTTP results |
| --- | ---: | ---: | ---: | --- | --- |
| A_startup | 10 | 100 | 87.84 | 78.24 / 217.07 / 315.95 | `{"200": 100}` |
| B_growth | 50 | 500 | 33.54 | 633.35 / 946.65 / 996.71 | `{"200": 51, "503": 449}` |
| C_stress_100 | 100 | 1000 | 33.48 | 801.67 / 1146.24 / 1302.26 | `{"200": 75, "503": 925}` |
| C_stress_500 | 500 | 1000 | 39.16 | 688.69 / 1271.48 / 1288.87 | `{"200": 79, "503": 921}` |

Native handlers admit at most eight requests per tenant per lane, with process limits of 64 new-work and 32 recovery requests. Each lane has a separate persistent 120/minute tenant quota. HTTP ingress is bounded to 32 in-flight handled requests per process; normal database pools are finite with acquisition deadlines. Liveness remains separate. These are single-process controls, not cluster-wide tenant fairness.

The noisy-tenant capacity tests verify another tenant and the recovery lane retain their capacity. An executed regression exhausts ordinary native admission without clearing quotas and still reads authorized recovery records. Runtime profiles record progress for each of four tenants, successful latency, safe rejection and unexpected errors. The financial state fingerprint remains unchanged by read overload.

The one-connection checkout regression repaired a concrete pool starvation defect. The missing HTTP routes explain why in-process financial tests alone were insufficient. Raising pool, batch or worker limits without a connection/provider budget is not justified by this evidence. Batches remain limited to 20 items.

The normal API process peak RSS reported after the profiles was 33.18 MiB. The soak retained 142 request-cycle observations and 11 periodic process/database samples over at least 120 seconds. Periodic RSS ranged from 29.10 to 33.23 MiB; raw CPU, peak RSS, thread count, connections, lock waiters and latency are retained. This duration cannot prove absence of long-run leaks.

Outstanding capacity work includes every financial write workload, webhook fan-out/oldest age/drain time, indexer lag, multi-process connection budgets, periodic backup competition and production provider quotas. Whole-host memory/PGDATA exhaustion was deliberately not performed; the bounded 8 MiB tablespace produced real PostgreSQL ENOSPC without endangering other work.

## Interpreting overload

These are fixed-request, closed-loop bursts: fast rejection lets clients offer more requests per second. Growth rejected 449 of 500 requests; stress rejected 925 of 1,000 at concurrency 100 and 921 of 1,000 at concurrency 500. This verifies finite backpressure and truthful failure handling, not capacity to serve most offered growth traffic. Successful latency and rejection rates must both inform a future pilot load; no production throughput or availability target is certified.

## Reproduction and evidence

From `C:/Users/hp/God`, first build the SDK runtime with `node apps/web/node_modules/typescript/bin/tsc -p sdk/typescript/tsconfig.json`, then run `python tools/check_rsg01.py` with the existing offline Cargo/Node/Python dependencies and local Docker. It creates new private QA databases and retains logs; no production configuration is inherited. Individual commands below are recorded in its stage logs.

The [source-bound evidence packet](../../evidence/reliability/RSG-01/2026-11-21/8d04c13f112c7f8f/README.md) includes machine-readable results, source hashes and an independently read-back source archive digest. Its `index.json` and `index.sha256` are a local tamper-evident, write-once index, not an external attestation or production trust anchor. Historical acceptance manifests remain unchanged.
