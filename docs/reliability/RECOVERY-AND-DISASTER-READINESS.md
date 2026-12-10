# Local recovery verification

Source `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0` (829 files). Git HEAD alone does not identify the uncommitted source. Final gate `.local/rsg01/final-557f3ef64005`.

The final source passed complete local restore, independent receipt verification, durability checks, isolated PGDATA exhaustion and actual OOM recovery. Concurrent financial crash proofs retain original signing/dispatch identities; after an uncertain fence there is no automatic new external effect. Both receiving queues drained after simulated RPC gaps and worker process restarts. The soak ended with actual API and observer kill/restart and unchanged financial completion counts. Offsite restore and hosted recovery remain untested.

Reproduce: `python tools/check_rsg01.py`, then `python tools/publish_rsg01_closure.py <gate-folder> <closure-baseline-folder>`. Installed offline dependencies and disposable local Docker are required. No real provider settings are inherited.
