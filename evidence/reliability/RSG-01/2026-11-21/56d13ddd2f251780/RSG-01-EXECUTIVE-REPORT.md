# RSG-01 final scoped LOCAL closure

Source `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0` (829 files). Git HEAD alone does not identify the uncommitted source. Final gate `.local/rsg01/final-557f3ef64005`.

**Local acceptance: PASS. External and hosted/production acceptance: NOT TESTED.**

275 regular Rust tests, 165 frontend tests and 30 final stages passed. Nineteen development-only Fast Refresh warnings remain; zero lint errors or Hook dependency warnings.

| Area | Verdict | Scope |
| --- | --- | --- |
| Executed local functional acceptance | PASS | All final stages and named local workflows passed. |
| Financial correctness | PASS | Executed local exact-amount, uniqueness, conservation, finality, canonical usage and invoice cases. |
| Financial concurrency safety | PASS | 1/2/4/8/16/32 cohorts, bounded admission, shared-budget denials, concurrent crash/recovery proofs. |
| Locally measured scalability | PASS | Resource-bounded measured profiles only; regression signals and bottlenecks explicitly retained. |
| Long-run stability | PASS | Executed 60-minute read/history-growth soak only; not indefinite leak freedom or 60-minute funded throughput. |
| Local reliability gate completion | PASS | Mandatory locally executable closure criteria satisfied for this packet. |
| External-provider acceptance | NOT TESTED | No provider access; customer device, vendor, official asset and funded acceptance remain mandatory. |
| Hosted/production readiness | NOT TESTED | No push, deployment, VPS, hosted capacity, operational acceptance or real funds. |

Application fixes: signing ownership/registration checks now reuse their existing transaction connection, removing nested pool acquisition; the React session effect uses stable dependencies and monotonic invalidation so an old StrictMode response cannot replace the current identity. A one-connection transaction check and a failing-before/passing-after session regression cover these defects. The unchanged outer API admission guard is shared with the financial harness so its 32-request bound is exercised as well. No financial rule, custody boundary, quota or permission was relaxed.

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

Mandatory before production: accepted customer device ownership with real custody provider; funded testnet deposit/payout/batch/treasury and recovery demonstrations; approved Solana fee payer and Base paymaster budgets; genuine CCTP burn/attestation/mint; accepted network-specific screening and review; trusted outcome receipt issuer; official USDT identity/coverage; real external HTTPS webhook receiver; approved tariffs/provider costs/currencies and renewal lifecycle; hosted security, capacity, offsite restore and operations acceptance.

Local TEST_USDT is an explicitly simulated six-decimal asset, not official Tether. QA passkeys and raw node fixtures establish local behavior only. No live financial execution is authorized.

Reproduce: `python tools/check_rsg01.py`, then `python tools/publish_rsg01_closure.py <gate-folder> <closure-baseline-folder>`. Installed offline dependencies and disposable local Docker are required. No real provider settings are inherited.
