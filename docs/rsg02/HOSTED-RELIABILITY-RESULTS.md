# Hosted reliability and capacity results

22 November update: the separately approved [read-only host inventory](HOSTINGER-INVENTORY-RESULTS.md) is complete. This measured resources and schema metadata, not hosted financial throughput or reliability. The local release-phase statements below describe the earlier sealed scope; hosted workload acceptance remains NOT TESTED.

Verdicts: Hostinger staging reliability NOT TESTED; hosted financial scalability NOT TESTED. Source `56d13ddd2f251780…`; checkpoint `40eb75a2baa12bc120183fe64ec5bfcccf0f6a28`; artifacts/commands [release manifest](release-manifest.json). Operation `RSG02-HOSTED-REVIEW`. Current environment is local; zero hosted requests, fault injections, provider credits or spend. There is no current VPS financial throughput measurement.

The preserved local baseline tested 1/2/4/8/16/32 complete workflows. Sixteen completed 144 canonical operations in 75.717 seconds (~1.90 canonical operations/s); the 32 cohort completed 292 in 174.002 seconds (~1.68/s), including sequential crash probes. Those are canonical operations, not HTTP TPS. The 60-minute run measured read/history growth, not an hour of funded financial execution. Hardware, debug/release mode, workload and shared activity differ from the VPS. [Local measurements and limits](../reliability/SCALABILITY-BENCHMARKS.md).

## Seven aggregate regression flags

Retain every threshold flag in the accepted packet's `performance-comparison.json`. Initial thresholds were >25% slower elapsed/p95 or >20% lower successful throughput. Seven flags are not seven proven code defects. Shared-host scheduling, debug compilation/runtime, cohort composition, connection pressure and failure probes confound attribution. No optimization or relaxed admission has been applied to hide them.

After approved deployment, freeze equivalent workloads, source/artifact, database version, batch sizes, connection budgets, fixture delays and failure timing. Measure no-load/cold/warm stages, then repeated seeded 1/2/4 financial cohorts. Profile SQL time/locks, pool waits, CPU throttling, worker scheduling and indexing lag; change one variable at a time. Expand to 8 only when recovery drains and host headroom permits. Compare Windows local and 2-core VPS results explicitly, without treating the figures as equivalent hardware baselines or production capacity.

## Required hosted evidence

- API p50/p95/p99, accepted financial operations and completed canonical financial throughput separately; safe 429/503 counts.
- CPU/RSS, PostgreSQL connections, query and lock waits, disk/database/WAL growth; queue depth, worker throughput, indexer and webhook lag.
- Duplicate payout, worker crash, DB restart, RPC outage, Turnkey denial, screening outage, webhook lost acknowledgment, unknown outcomes, treasury rejection, gas exhaustion and suspension.
- Encrypted offsite restore time, evidence preservation, full backlog drain or explicitly uncertain final states.
- Actual provider requests, bytes/CUs/credits and fees, with independent chain/permission evidence for genuine transactions.

Proposed safety stops for review: available host RAM <1 GiB, disk free <20%, sustained p99 >5 seconds, unexpected errors/financial mismatch, loss of recovery progress or uncontrolled provider billing. These are workload stop rules, not certified SLOs. Load only isolated simulated transports; run bounded genuine provider journeys separately. A simulator-enabled build must never be substituted for the restricted staging application.

Failed scenarios/limits: hosted scenarios unexecuted; no saturation/failure threshold established on Hostinger. Remaining prerequisites: actual inventory, access controls, approved deployment/backup, accepted provider paths and separately reviewed fault/load schedule.
