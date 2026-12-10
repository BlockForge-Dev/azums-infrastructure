# Financial invariants

Source `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0` (829 files). Git HEAD alone does not identify the uncommitted source. Final gate `.local/rsg01/final-557f3ef64005`.

Application fixes: signing ownership/registration checks now reuse their existing transaction connection, removing nested pool acquisition; the React session effect uses stable dependencies and monotonic invalidation so an old StrictMode response cannot replace the current identity. A one-connection transaction check and a failing-before/passing-after session regression cover these defects. The unchanged outer API admission guard is shared with the financial harness so its 32-request bound is exercised as well. No financial rule, custody boundary, quota or permission was relaxed.

Exact raw amounts, cryptographic customer authority, original request identity, single dispatch/signing fences, verified finality, isolated assets and tenants, bounded gas reservations, canonical usage and immutable invoices remain authoritative. The packet retains the complete executed financial-fault cases, per-cohort conservation assertions, exhaustion proofs, original crash records and restored financial fingerprints. Unknown results retain their original identity and remain explicitly uncertain; they are never promoted to settlement to satisfy a test.

Reproduce: `python tools/check_rsg01.py`, then `python tools/publish_rsg01_closure.py <gate-folder> <closure-baseline-folder>`. Installed offline dependencies and disposable local Docker are required. No real provider settings are inherited.
