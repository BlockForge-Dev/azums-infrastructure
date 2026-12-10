# Concurrency and fault results

Source `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0` (829 files). Git HEAD alone does not identify the uncommitted source. Final gate `.local/rsg01/final-557f3ef64005`.

| Concurrency | Completed workflows | Seconds | Ledger effects | Canonical operations | Canonical op/s | Max lock waiters |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 70.075 | 12 | 9 | 0.1284 | 0 |
| 2 | 2 | 66.018 | 24 | 18 | 0.2727 | 0 |
| 4 | 4 | 67.988 | 48 | 36 | 0.5295 | 1 |
| 8 | 8 | 69.967 | 96 | 72 | 1.0291 | 6 |
| 16 | 16 | 75.717 | 192 | 144 | 1.9018 | 13 |
| 32 | 32 | 174.002 | 388 | 292 | 1.6781 | 12 |

Five isolated OS crash boundaries were repeated inside the 32-workflow cohort. `financial-writes.json` retains each concurrent crash's peer handler completion count, original transfer/activity evidence and final or uncertain state. Separate read-only worker processes restart between rounds and resume persisted checkpoints. The signed webhook fan-out profiles retain durable lost-ack deduplication, retries and complete drain. Resource exhaustion/restore checks ran again on final source. Named boundaries are not an exhaustive state-space proof.

Reproduce: `python tools/check_rsg01.py`, then `python tools/publish_rsg01_closure.py <gate-folder> <closure-baseline-folder>`. Installed offline dependencies and disposable local Docker are required. No real provider settings are inherited.
