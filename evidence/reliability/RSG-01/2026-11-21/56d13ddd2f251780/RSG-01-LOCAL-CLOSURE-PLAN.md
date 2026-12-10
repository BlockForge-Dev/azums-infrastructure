# RSG-01 final local closure criteria

Scope: disposable local PostgreSQL, loopback provider simulators and QA-only
credentials. No external provider, mainnet, deployment, push or VPS operation.
Historical packets remain immutable. External acceptance is a separate production
prerequisite and cannot fail an otherwise complete, explicitly scoped local gate.

Mandatory execution:

1. Financial profiles 1/2/4/8/16/32. A 250 ms ramp separates higher-profile starts.
   Scenario seed 20261121 fixes amounts, fault schedules and fee-payer seed
   selection. IDs and cryptographic QA credentials intentionally remain random.
   The pool remains 16; production admission remains 64 new, 32 recovery, 8 per
   tenant per lane. The API's unchanged outer 32-request guard is shared with
   the benchmark, so both admission layers are exercised. Direct handler results
   are not HTTP transport capacity claims.
   Legacy cohorts share the existing 80,000-raw QA approval. Higher cohorts have
   separate, explicit, finite cohort approvals of concurrency times 10,000 raw;
   organization and per-transfer limits stay 30,000 and 10,000. The four negative
   exhaustion proofs must still reject any extra reservation without an effect.
2. Independently scheduled workers and simulated Solana/Base finalized streams:
   durable checkpoints, interrupted scans, original-transaction lookup, uniqueness,
   backlog growth/drain, rejected premature finality and tenant isolation. Worker
   process counts and any accelerated fixture scheduling must be disclosed.
3. A 3,600-second bounded soak with 2 CPU/1 GiB database limits, 4,000 historical
   quarantined wallets, initially 10,000 history events and bounded growth.
   Sample RSS, cumulative CPU, connections, locks, WAL, queues, database size,
   latency and vacuum statistics. Stop if available host RAM drops below 2 GiB
   or free workspace disk below 4 GiB. An interrupted soak is NOT TESTED for the
   unexecuted duration, never a 60-minute PASS.
4. Compare 1/2/4 writes and equivalent initial HTTP profiles to the previous
   0075290cde58d052 packet on this same physical host and database limits.
   Flag over 25% slower workflow elapsed time or p95 latency, or over 20% lower
   completion throughput. Shared-host contention must be disclosed; these are
   investigation thresholds, not a production SLA. No safety limit may be
   relaxed to improve a benchmark. Any flagged regression needs a disposition.
5. Resolve application lifecycle/security/correctness lint issues and explain
   retained development-only Fast Refresh warnings. Exercise the stale-session
   regression, including StrictMode remount and an overlapping explicit refresh.
6. Actual OS kills and provider acknowledgement timeouts must overlap peer
   financial handler activity. Verify original durable identities, fences,
   effects, canonical usage and retained uncertainty; no blind resubmission.
7. Final source manifest remains unchanged throughout regression execution.
   Run Rust, Clippy, normal builds, generated contracts, frontend checks, financial
   scenarios, restore, durability, exhaustion, worker pressure and soak. Publish a
   new create-only packet with hashes, source archive and independent readback.

Local PASS requires every mandatory locally executable item above to pass.
Resource-limited or unexecuted mandatory scope keeps local closure conditional.
Report eight separate verdicts, with external/hosted prerequisites NOT TESTED.
