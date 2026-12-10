# RSG-01 final LOCAL evidence

Source `1e011868d8198afb5e3aa5072ab49f6204822e16` plus working-source SHA-256 `56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0` (829 files). Git HEAD alone does not identify the uncommitted source. Final gate `.local/rsg01/final-557f3ef64005`.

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

Measured upper cohort: 32 concurrent complete financial workflows, 16 pooled connections. This is not a saturation ceiling or a production TPS claim. The unchanged 32-request ingress guard is shared by the API and measured financial handlers; financial admission remains 64 new / 32 recovery and 8 per tenant per lane. Recovery has separate capacity. Existing 20-item batch bound remains. Higher financial cohorts use declared finite QA-only gas approvals; negative exhaustion proofs remain mandatory.

Worker pressure uses 1/2/4 distinct OS processes, two independent receiving streams, 43 Solana and 47 Base events. Fixture due times are accelerated to avoid waiting a minute for each read-only lookup. Production lease checks, finality, signing, budgets and uniqueness are unchanged. This does not certify arbitrary network volume or provider subscription capacity.

The 60-minute soak exercises normal read APIs and synthetic history growth, not an hour of funded execution. It cannot prove indefinite leak freedom, retention/archival policy, contractual availability or hosted scaling. Shared host activity limits causal interpretation of one-run performance comparisons.

Read `RSG-01-EXECUTIVE-REPORT.md`. Raw logs and source archive remain private; their hashes and locations are retained in the packet. `index.json` and `index.sha256` bind all public artifacts. This create-only local packet is tamper-evident evidence, not an external attestation. Prior packets were reverified and preserved. No push, VPS, deployment, real provider or real fund was used.
