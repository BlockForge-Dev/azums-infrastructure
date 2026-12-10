# Local scalability benchmarks

Source `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0` (829 files). Git HEAD alone does not identify the uncommitted source. Final gate `.local/rsg01/final-557f3ef64005`.

| Concurrency | Completed workflows | Seconds | Ledger effects | Canonical operations | Canonical op/s | Max lock waiters |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 70.075 | 12 | 9 | 0.1284 | 0 |
| 2 | 2 | 66.018 | 24 | 18 | 0.2727 | 0 |
| 4 | 4 | 67.988 | 48 | 36 | 0.5295 | 1 |
| 8 | 8 | 69.967 | 96 | 72 | 1.0291 | 6 |
| 16 | 16 | 75.717 | 192 | 144 | 1.9018 | 13 |
| 32 | 32 | 174.002 | 388 | 292 | 1.6781 | 12 |

Measured upper cohort: 32 concurrent complete financial workflows, 16 pooled connections. This is not a saturation ceiling or a production TPS claim. The unchanged 32-request ingress guard is shared by the API and measured financial handlers; financial admission remains 64 new / 32 recovery and 8 per tenant per lane. Recovery has separate capacity. Existing 20-item batch bound remains. Higher financial cohorts use declared finite QA-only gas approvals; negative exhaustion proofs remain mandatory.

Worker pressure uses 1/2/4 distinct OS processes, two independent receiving streams, 43 Solana and 47 Base events. Fixture due times are accelerated to avoid waiting a minute for each read-only lookup. Production lease checks, finality, signing, budgets and uniqueness are unchanged. This does not certify arbitrary network volume or provider subscription capacity.

The 60-minute soak exercises normal read APIs and synthetic history growth, not an hour of funded execution. It cannot prove indefinite leak freedom, retention/archival policy, contractual availability or hosted scaling. Shared host activity limits causal interpretation of one-run performance comparisons.

`financial-writes.json` records per-operation p50/p95/p99, lock/connection samples, canonical usage, active transfer states and lookup queues. `runtime-capacity.json` retains HTTP success/rejection rates and latency separately. Handler calls, verified ledger effects and completed workflows are distinct metrics. `worker-indexer-pressure.json` retains per-round verified deposit throughput, queue depths and checkpoints.

Compared with sealed baseline `0075290cde58d052`: 7 threshold flags; see every actual measurement and disposition in `performance-comparison.json`. Investigation thresholds are over 25% slower elapsed/p95 or over 20% lower successful throughput. A safe overload rejection is not a successful operation.

Reproduce: `python tools/check_rsg01.py`, then `python tools/publish_rsg01_closure.py <gate-folder> <closure-baseline-folder>`. Installed offline dependencies and disposable local Docker are required. No real provider settings are inherited.
