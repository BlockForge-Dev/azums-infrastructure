# RSG-01 proposed service objectives

These are planning targets for a future controlled staging pilot. No contractual SLA, achieved availability percentage or production capacity promise follows from local tests. The [executive report](RSG-01-EXECUTIVE-REPORT.md) separates measured local results from these proposals.

| Objective | Proposed target | Measurement and exclusions |
| --- | --- | --- |
| API availability | 99.9% successful eligible requests over 30 days | Server-owned correlation IDs and status/endpoint counters at ingress. Count unexpected 5xx/timeouts. Report 429 and overload 503 separately; do not hide overload in an uptime number. Exclude invalid credentials/requests from the eligible denominator, but retain their rates. Not measured by this local run. |
| API latency | p95 <500 ms, p99 <1 s for bounded reads at an accepted pilot load | Measure successful end-to-end HTTP requests separately from rejected requests. Define the dataset, concurrency and connection behavior. Separate signing/provider-dependent writes and blockchain finality. Local profiles supply observations only. |
| Deposit detection | p95 <120 s after provider-reported eligible finality becomes observable | Last finalized scan checkpoint to durable verified deposit retention; include indexing/worker queue time. Report provider/chain gaps separately, never mark them successful to improve latency. |
| Indexer recovery | Resume original safe checkpoint within 5 min of provider restoration | Cursor restoration with all pending lookup identities retained. Track slots/blocks behind and oldest unverified observation. Requires a genuine staged outage drill later. |
| Payout verification | p95 <120 s after the original finalized receipt is available | Stable economic instruction ID to verified original outcome. Publish customer authorization, dispatch, provider response and confirmation segments separately. Pending/unknown age is a distinct metric. |
| Webhook delivery | p95 <60 s for first successful delivery to a healthy receiver | Original outbox commit to receiver acknowledgement; exclude receiver outage from healthy-receiver latency but report outage/backlog separately. Duplicate deliveries are expected; duplicate financial effects must remain zero. |
| Reconciliation | Zero unexplained principal/fee/usage mismatches; detect within 5 min | Compare canonical transaction/deposit/source, per-asset reservations, fees, finality and immutable usage/invoices. Unknown outcomes remain explicit and consume their original reservations. |
| Backlog recovery | Drain a defined pilot backlog within 10 min after recovery | Record starting queue depth/age, arrival rate, worker count, provider quota and per-tenant progress. Full fan-out/indexer/backlog capacity is not measured by the current read profiles. |
| Incident detection | High-severity signals within 2 min | Missing heartbeat, unknown state age, signature/evidence mismatch, budget exhaustion and billing hash changes. Requires implemented alert routing and measured drills before acceptance. |
| Incident response | Acknowledge within 15 min; documented containment within 30 min | Human/operator workflow, audit attribution and preserved evidence. A solo-founder local test is not proof of round-the-clock response coverage. |
| Backup RPO | <=15 min of application data in a future managed backup/WAL design | Durable financial and provider original-identity evidence must be included. Two retained local dumps are not continuous WAL archiving or an achieved RPO. |
| Restore RTO | <=30 min for a specified pilot dataset and resource envelope | Start from declared incident, include artifact retrieval, restore, sequence/FK/financial reconciliation and independent signature checks. Record raw database restore separately. The previous local 273.086 s and current drills are single-run measurements, not achieved production RTO. |

Acceptance requires sustained hosted measurements with approved providers and explicit error budgets. Local CPU/memory limits, synthetic rows, client-side connection setup, safety quota rejection, cold compilation and competing host load must be stated when interpreting the benchmark report. Application throughput must never be advertised as blockchain settlement throughput.

<!-- final-rsg01-source -->

## Final source and reproduced evidence

Source: `1e011868d8198afb5e3aa5072ab49f6204822e16` plus the unchanged working source fingerprint `8d04c13f112c7f8f0127f962b17d912f197468cb3bedf17d2afb11d0fb5aab8d` (818 files). Final gate: `.local/rsg01/final-ad8bd16d4fb7`; QA run `6a632b7d9a48`. All counts below come from this run, not an earlier checkpoint. No push, VPS, mainnet, paid provider credit, real customer credential or real fund was used.


## Reproduction and evidence

From `C:/Users/hp/God`, first build the SDK runtime with `node apps/web/node_modules/typescript/bin/tsc -p sdk/typescript/tsconfig.json`, then run `python tools/check_rsg01.py` with the existing offline Cargo/Node/Python dependencies and local Docker. It creates new private QA databases and retains logs; no production configuration is inherited. Individual commands below are recorded in its stage logs.

The [source-bound evidence packet](../../evidence/reliability/RSG-01/2026-11-21/8d04c13f112c7f8f/README.md) includes machine-readable results, source hashes and an independently read-back source archive digest. Its `index.json` and `index.sha256` are a local tamper-evident, write-once index, not an external attestation or production trust anchor. Historical acceptance manifests remain unchanged.
