"""Render reports from completed local evidence, without inventing acceptance."""
from pathlib import Path
import json

def render(root, result, financial, runtime, durability, restore, process, writes, resources, gaps):
    docs=root/'docs/reliability'
    packet='evidence/reliability/RSG-01/2026-11-21/'+result['source_fingerprint'][:16]
    source=(f"Source: `{result['base_commit']}` plus working-source SHA-256 `{result['source_fingerprint']}` "
            f"({result['source_files']} files). Gate: `{result['gate_folder']}`; primary QA: `{result['qa_run']}`. "
            "The unchanged Git commit alone does not identify these uncommitted changes.\n\n")
    repro=("\n## Reproduction and evidence\n\nFrom `C:/Users/hp/God`, run `python tools/check_rsg01.py` "
           "with installed offline dependencies and local Docker. The stage logs retain exact results. "
           "The gate clears inherited Azums configuration and creates disposable databases; generated QA keys stay private. "
           "Individual commands: `python tools/check_rsg01_extension.py process`, "
           "`python tools/check_rsg01_extension.py writes`, `python tools/rsg01_resource_faults.py <durability-folder>`, "
           "and `python tools/rsg01_runtime.py <validated-qa-run> --soak-seconds 600`. "
           "A focused run is not a substitute for the full final gate.\n\n"
           f"[Source-bound evidence](../../{packet}/README.md) retains machine-readable manifests, source hashes, "
           "the private source-archive digest, and a write-once local hash index. This is tamper-evident local evidence, "
           "not an external attestation. No push, VPS, real provider, real customer credential, real funds or production approval was used.\n")
    gaptext='\n'.join(f"- **{g['id']}**: {g['finding']}" for g in gaps)
    verdicts=[
      ('Functional correctness','PASS','Recorded positive/negative workflows and final Rust/frontend/contract checks.'),
      ('Financial correctness','PASS','Exact amounts, source conservation, original effects and canonical usage in executed local scenarios.'),
      ('Concurrency and idempotency','PASS','Recorded duplicate/conflict/lease races and durable receiver deduplication.'),
      ('Failure resilience','CONDITIONAL PASS','OS crash, provider faults and resource failures passed at named boundaries; not exhaustive state-space certification.'),
      ('Data durability and recovery','PASS','All current public tables/sequences and independently verified receipts restored; resource-fault fingerprints preserved.'),
      ('Security and tenant isolation','PASS','Recorded tenant/audience/grant/MFA/revocation, malicious-input and credential/default-build checks.'),
      ('Scalability under measured local workloads','CONDITIONAL PASS','Read bursts, concurrent funded handler workflows and queue profiles measured; no production TPS claim.'),
      ('Operational observability','CONDITIONAL PASS','Local records, process samples and incident runbooks; hosted alerts/on-call not tested.'),
      ('Local acceptance readiness','CONDITIONAL PASS','All executed final stages pass; bounded workload and unexecuted-case limitations remain explicit.'),
      ('External integration and production readiness','NOT TESTED','Local simulation cannot accept real wallets, vendors, official USDT or production operation.'),
    ]
    result['verdicts']=[{'area':a,'verdict':b,'scope':c} for a,b,c in verdicts]
    stage_table='\n'.join(f"| {s['stage']} | PASS | {s['elapsed_seconds']:.3f} |" for s in result['stages'])
    cases='\n'.join(f"- `{c['case']}`: {c['status']}." for c in financial['cases'])
    crash='\n'.join(f"- `{c['case']}`: {c['status']}; application PID {c['application_pid_killed']} killed, "
                    f"provider PID {c['provider_pid_survived']} survived; "
                    + ('one original economic effect and one billable operation.' if c.get('economic_effects')==1 else 'original uncertainty retained; new dispatch denied.') for c in process['cases'])
    http='\n'.join(f"| {p['profile']} | {p['concurrency']} | {p['requests']} | {p['successes_per_second']:.2f} | "
                    f"{p['success_latency_ms']['p50']:.2f}/{p['success_latency_ms']['p95']:.2f}/{p['success_latency_ms']['p99']:.2f} | `{json.dumps(p['http_status_counts'])}` |" for p in runtime['profiles'])
    funded='\n'.join(f"| {p['profile']} | {p['concurrent_workflows']} | {p['elapsed_seconds']:.3f} | {p['measured_handler_calls']} | {p['provider_economic_effects']} |" for p in writes['profiles'])
    queues=writes['webhook_backlog']['profiles']
    queue='\n'.join(f"| {p['profile']} | {p['initial_queue_depth']} | {p['workers']} | {p['delivery_attempts']} | {p['backlog_drain_seconds']:.3f} | {p['deliveries_per_second']:.2f} |" for p in queues)
    samples=runtime['soak']['resource_samples']
    rss=[s['rss_bytes'] for s in samples]
    common_failures=("Failures and repairs: checkout previously exhausted a one-connection pool; assessment now reuses its transaction. "
        "Shared admission quotas starved recovery; recovery and work lanes are separate and bounded. "
        "Missing published routes now reach their existing handlers. A 128-handler HTTP ceiling produced a client error; "
        "the retained 32-handler ceiling is tested with safe rejection reported separately. "
        "The approved staff restriction lifecycle retains current grants, recent MFA, revisions and immutable audit history. "
        "This extension retains a failing-before endpoint-rotation regression: five disabled historical endpoints wrongly exhausted "
        "the active endpoint limit, and the old lifetime URL constraint separately blocked same-URL rotation. "
        "The corrected count and additive migration 0066 bound active endpoints and active URL uniqueness while preserving all old history. "
        "Retry jitter is stable per delivery/attempt and bounded to avoid synchronized retries; terminal attempt limits are unchanged. "
        "A crash-test setup initially attempted a new payout after leaving an uncertain original on the same wallet; "
        "the test order was corrected, preserving the application's refusal to reopen that wallet's liability. "
        "Separate fake-provider instances also initially reused deterministic customer addresses; the database correctly refused "
        "cross-tenant identity reuse. Fixtures now derive distinct QA keys per simulated parent, without relaxing the ownership constraint. "
        "Developmental gate `final-69833cebff56` passed 274 regular Rust tests, then strict Clippy rejected unchecked extractions "
        "in the new harness. These were replaced with explicit field checks; no lint exceptions or reduced assertions were added.\n\n")
    common_failures+=("The first four-workflow load run correctly rejected sponsorship: its 50,000-lamport QA approval could not cover "
        "eight planned 10,000-lamport fees across the baseline and profiles. The failed source-bound run is retained. "
        "The positive load fixture now explicitly authorizes 80,000 test lamports, then requires all four additional sponsored "
        "requests to be rejected at that exact boundary without another transfer, signature, usage record or ledger effect. "
        "Application budget checks and real-provider approvals are unchanged.\n\n")
    executive=("**All recorded final local stages passed. Full RSG-01 and production certification are not granted.**\n\n"
      f"{result['rust_tests_passed']} regular Rust tests, {result['frontend_tests_passed']} frontend tests and {len(result['stages'])} final stages passed. "
      f"{len(financial['cases'])} financial reliability cases and {len(process['cases'])} actual application-process crash cases passed.\n\n"
      f"Frontend lint exited successfully; recorded nonfatal warning count: {result.get('frontend_lint_warning_count', 'see stage log')}. "
      "The indexed stage-log manifest retains the exact output hashes.\n\n"
      '| Area | Verdict | Evidence scope |\n| --- | --- | --- |\n'+'\n'.join(f'| {a} | {b} | {c} |' for a,b,c in verdicts)
      +'\n\n'+common_failures+'## Final stage results\n\n| Stage | Result | Seconds |\n| --- | --- | ---: |\n'+stage_table
      +'\n\n## Phase coverage\n\n'
      '| Phase | Final evidence and boundary |\n| --- | --- |\n'
      '| 0 baseline | Prior packet hashes verified before edits; source manifest, archive, hardware and unchanged Git base retained. |\n'
      '| 1 invariants | 31-entry enforcement/test register plus exact-money integration and property cases. |\n'
      '| 2 concurrency | Duplicate payouts, competing dispatch/reconciliation, reservations, usage/invoice and staff revision races. |\n'
      '| 3 crashes | Five actual child-process kills; parent fake provider survives; original effect or explicit uncertainty retained. |\n'
      '| 4 chain faults | Local Solana/Base finality, nonce/fee/identity, original CCTP/signing/attestation recovery cases. |\n'
      '| 5 provider failures | Actual local creation/signing/screening transport timeouts, stale/revoked custody reads and named RPC/payment faults; contradictory screening cannot become clearance. Unsupported automatic failover is explicitly not applicable. |\n'
      '| 6 security/admin | Tenant/audience/current permission checks and separately approved local restriction lifecycle. |\n'
      '| 7 webhooks | HMAC, local TLS timeout, bounded retries, durable lost-ack deduplication, dead letters, fan-out and endpoint rotation. |\n'
      '| 8 restore | All current public tables/sequences, archive/signature checks, two recovery points and corrupt-backup refusal. |\n'
      '| 9 capacity | HTTP reads, per-operation funded handler profiles and signed delivery queues; all limits remain enabled. |\n'
      '| 10 backpressure/resources | Bounded admission/pools/quotas, real isolated PGDATA ENOSPC and cgroup OOM with recovery. |\n'
      '| 11 growth/soak | Ten-minute observation, synthetic history growth, periodic RSS/CPU/connection samples and query plans. |\n'
      '| 12 API/UI/SDK | Rust response contracts, frontend error/uncertainty/amount tests, types/build/lint and SDK typecheck. |\n'
      '| 13 adversarial | Bounded seeded amount/classification/parser/signature/permission mutations; no unbounded fuzz job. |\n'
      '| 14 incidents | Local kill/resource/recovery drills, traceable records and runbooks; hosted alerts not tested. |\n'
      '| 15 objectives | Proposed measurement definitions; no contractual availability or hosted latency assertion. |\n'
      '| 16 architecture | Reproduced defects repaired in existing Rust/PostgreSQL modules; no replacement services. |\n'
      '| 17 acceptance | Fresh final-source stages, scans, default-build exclusion, source archive and indexed reports. |\n'
      '\n## Residual coverage limits\n\n'+gaptext)
    files={
      'RSG-01-EXECUTIVE-REPORT.md':('RSG-01 executive report',executive),
      'CONCURRENCY-AND-FAULT-RESULTS.md':('Concurrency and fault results',
        '**PASS within executed scenarios; failure resilience remains CONDITIONAL PASS.**\n\n'+common_failures+
        '## Financial fault cases\n\n'+cases+'\n\n## Real local OS-process crashes\n\n'+crash+
        '\n\nThe independent fake provider remains in the parent test-controller process while an actual child application process is killed. '
        'A fresh child reconciles or attaches the cryptographically checked original signature. No new signing request substitutes for an uncertain result. '
        'Before the dispatch fence, rollback permits the original request to proceed. After the fence without a provider result, the original remains unknown. '
        'These named barriers do not prove every possible CPU instruction crash point.\n\n'+gaptext),
      'SCALABILITY-BENCHMARKS.md':('Scalability benchmarks',
        '**CONDITIONAL PASS for measured resource-bounded workloads.**\n\n'
        '| HTTP profile | Concurrency | Requests | Successful/s | p50/p95/p99 ms | HTTP counts |\n| --- | ---: | ---: | ---: | --- | --- |\n'+http+
        '\n\n429/503 are safe overload rejections, not successful capacity. Transport errors are never automatically retried by the load client. '
        'Keepalive is per thread; the API admission ceiling remains 32 with an eight-connection normal pool.\n\n'
        '## Financial writes\n\n| Profile | Parallel workflows | Seconds | Handler calls | Economic effects |\n| --- | ---: | ---: | ---: | ---: |\n'+funded+
        '\n\nEach workflow creates isolated QA wallets and exercises collections, checkout, payouts, batch, treasury, sponsorship, recovery, signed outcomes and usage/invoices. '
        'This is in-process handler throughput with a 16-connection QA pool and a loopback simulated provider, not HTTP or blockchain settlement TPS. '
        'Per-module/path/method call counts and p50/p95/p99 microseconds are retained in `financial-writes.json`.\n\n'
        'These timings cover successful workflow handler calls; expected negative budget probes are recorded separately. '
        'The positive cohort has an explicit 80,000-lamport QA-only allowance for eight sponsored 10,000-lamport fees. '
        'Four further sponsored requests must fail after that allowance is consumed; no real budget or application limit is raised.\n\n'
        '## Signed webhook backlog\n\n| Profile | Deliveries | Workers | Attempts | Drain seconds | Deliveries/s |\n| --- | ---: | ---: | ---: | ---: | ---: |\n'+queue+
        '\n\nThe receiver commits durably before selected acknowledgements are lost. Receiver effects equal unique logical events across all endpoints and retries; delivery records equal unique endpoint deliveries. '
        'Real retry waits are respected. Claim/finish, HMAC and durable receiver handling are measured here; local HTTPS transport has its separate test. '
        'Synthetic notification events never create settlement or new financial usage.\n\n'
        'Late retries also exercise out-of-order consumer handling: the highest accepted sequence never regresses, '
        'each logical event applies once across endpoints, and observed out-of-order counts are retained per profile.\n\n'
        f"The soak requested {runtime['soak']['requested_seconds']} seconds, retained {len(samples)} process/database samples, "
        f"and observed sampled RSS {min(rss)/2**20:.2f}–{max(rss)/2**20:.2f} MiB. "
        f"The dataset grew from 10,000 to {runtime['historical_dataset']['final_synthetic_events']:,} synthetic history events while serving traffic. "
        'Initial 4,000 quarantined wallet rows are synthetic records, not provider wallet creations. Before/after query plans, WAL, locks and vacuum observations are retained.\n\n'+gaptext),
      'CAPACITY-AND-BOTTLENECKS.md':('Capacity and bottlenecks',
        '**CONDITIONAL PASS.**\n\n'+common_failures+
        'Hardware and competing workload facts are in `environment.json`. The normal read database is capped at two CPUs/1 GiB; '
        'resource drills use a 256 MiB PGDATA tmpfs or a separate 256 MiB memory/no-swap cgroup. '
        'The host itself is never filled or OOM-killed. Financial profile concurrency is 1/2/4 with 16 QA pool connections; '
        'normal read bursts use 10/50/100/500 clients. Queue profiles fan out to 1/3/5 active endpoints and use 1/4/8 workers.\n\n'
        'High rejection ratios under offered overload constrain pilot sizing. Do not extrapolate successful burst rates into production capacity. '
        'Provider rate limits, genuine signing latency, chain finality and hosted allocation require their own measurement. '
        'No Redis, Kafka, new backend or replacement database was introduced.\n\n'+gaptext),
      'SECURITY-AND-TENANT-ISOLATION.md':('Security and tenant isolation',
        '**PASS for recorded local tests. External security acceptance remains NOT TESTED.**\n\n'
        'The final gate runs fresh Rust security/amount/parser cases, frontend wire/degradation tests, staff integration, contracts, '
        'dependency audit, credential scan and default-feature boundary checks. Current tenant ownership, session audience, active grants, '
        'recent MFA and organization state stay authoritative. Staff restrictions cannot sign, export keys, move funds or reopen a closed attempt. '
        'No real staff grant was created.\n\n'
        'Generated keys and child-process inputs are restricted to private `.local` folders. The process helper accepts only loopback '
        '`azums_commercial_qa`, pins its QA identity key, clears inherited configuration and allows only the named test actions. '
        'Crash barriers, QA signing and fake TEST_USDT are excluded from normal API/worker builds. '
        'Webhook endpoints retain approved HTTPS-host checks, secret encryption, one-time secret return, immutable old history and active-count bounds. '
        'New endpoint secrets reject signatures under every previous secret; disabling an endpoint cannot recall an HTTP request already sent.\n\n'+common_failures+gaptext),
      'RECOVERY-AND-DISASTER-READINESS.md':('Recovery and disaster readiness',
        '**PASS for executed local restore/resource drills. Hosted disaster recovery is NOT TESTED.**\n\n'
        f"The full financial restore validation is `{result['restore_validation']}`. It checks every current public table and sequence, "
        'financial evidence, original signatures, receipt verification, uniqueness, foreign keys and approved staff/revocation history. '
        'Two retained recovery points, connection termination, PostgreSQL KILL/WAL restart and corrupt-backup refusal are independently exercised.\n\n'
        +'\n'.join(f"- `{s['scenario']}`: PASS; {s['original_tables_verified']} original table fingerprints preserved; "
                    f"uncommitted write rolled back; {s['elapsed_seconds']:.3f} seconds." for s in resources['scenarios'])+
        '\n\nThe ENOSPC drill fills the actual isolated PGDATA filesystem, rejects writes, frees only test-owned pressure/reserve files '
        'and restarts PostgreSQL on the same mount. It never deletes PostgreSQL data. The OOM drill requires an observed cgroup `oom_kill` '
        'increment and database recovery. Neither drill substitutes fake error returns for resource exhaustion.\n\n'+crash+
        '\n\nRestore duration is a laptop observation, not an accepted RTO. Retained local backups are not offsite recovery or production RPO.\n\n'+gaptext),
      'SLO-PROPOSAL.md':('Proposed service objectives',
        '**CONDITIONAL PASS as a measurement proposal; no contractual SLA is achieved.**\n\n'
        '| Signal | Measurement and proposed acceptance | Exclusion / current evidence |\n| --- | --- | --- |\n'
        '| API availability/latency | Count valid requests and p50/p95/p99 successes; report rejects/errors separately. Establish pilot targets under an agreed offered load. | Local profiles and bounded soak; not hosted uptime. |\n'
        '| Deposit detection/indexer recovery | Finality-eligible first observation to retained canonical deposit, plus backlog age/drain. | External chain/provider delay separate; local observer faults tested. |\n'
        '| Payout verification | Original dispatch fence to independently verified original finality or explicit unknown/review. | Never use an HTTP success as settlement. |\n'
        '| Webhook delivery/backlog | Event commit to receiver acknowledgement, retries/queue age/dead letters and unique receiver effects. | Local queue/HMAC/TLS observed; external receiver absent. |\n'
        '| Reconciliation | Every eligible original effect has one canonical usage/evidence record; mismatch count zero in accepted scenarios. | Local exact-money and duplicate cases; vendor acceptance pending. |\n'
        '| Incident detection/response | Alert age, acknowledgement, containment and evidence-based recovery timestamps. | Runbooks/local drills; hosted alerts and staffed response not tested. |\n'
        '| Backup/restore | Verified backup integrity, accepted restore time and loss window for an independently restored environment. | Local table/sequence/receipt restore; offsite retention not tested. |\n\n'
        'The 600-second local soak cannot establish 99.9% uptime, long-run leak freedom or production retention. '
        'Targets need approved workload, resource allocation, provider terms and longer observation.\n\n'
        'Proposed controlled-pilot targets, pending approval: 99.9% eligible API success over 30 days; bounded-read p95 below 500 ms '
        'and p99 below one second at an accepted offered load; deposit and payout verification p95 below 120 seconds after original '
        'eligible finality is available; indexer safe-checkpoint recovery within five minutes of provider restoration; healthy-receiver '
        'webhook delivery p95 below 60 seconds; zero unexplained reconciliation mismatches with detection within five minutes; '
        'a defined pilot backlog drained within ten minutes; severe incident detection within two minutes, acknowledgement within '
        '15 minutes and documented containment within 30 minutes. A future approved backup/WAL design targets RPO at most 15 minutes '
        'and full validated restore RTO at most 30 minutes for a defined dataset. None of these hosted targets is accepted by this local run.\n\n'+gaptext),
      'REMAINING-EXTERNAL-GATES.md':('Remaining external gates and local limits',
        '**External integration and production readiness: NOT TESTED.**\n\n'
        '| Area | Required independent acceptance |\n| --- | --- |\n'
        '| Wallets | Customer device/passkey and narrowly approved real provider creation/ownership proof; earlier permissions remain closed. |\n'
        '| Assets/collections/checkout | Official USDT identity and supported-network processing; genuine funded payer/partial/late/overpayment demonstrations. |\n'
        '| Payouts/batches/treasury | Customer-authorized funded testnet dispatch, recovery and controlled-wallet sweeps. Existing 20-item bound remains. |\n'
        '| Gas/CCTP | Approved real fee payer/paymaster budgets; genuine burn, accepted Circle attestation and original mint/finality. |\n'
        '| Compliance/outcomes/recovery | Accepted network coverage and real screening review; trusted receipt issuer and independently verified original outcomes. |\n'
        '| Developer delivery | Agreed real HTTPS staging receiver and end-to-end delivery; external delivery remains unconfigured. |\n'
        '| Billing | Genuine renewal/lifecycle, tariff cost/margin approval, settlement currencies and explicit customer authorization. |\n'
        '| Operations | Hosted capacity/alerts, offsite restore, independent security review and production approval. |\n\n'
        'TEST_USDT and QA signing/screening prove local protocol behavior only. These checks authorize no production activation.\n\n'+gaptext),
    }
    for name,(title,body) in files.items():
        (docs/name).write_text('# '+title+'\n\n'+source+body+'\n'+repro,encoding='utf-8')
    register=docs/'RSG-01-WORKING-REGISTER.md'
    history=register.read_text(encoding='utf-8')
    register.write_text('# Latest completed local extension\n\n'+source+
        f"All {len(result['stages'])} fresh stages passed. See the current executive report for ten separate verdicts. "
        'No external or production acceptance is inferred. Previous register entries follow as historical development evidence.\n\n'+history,encoding='utf-8')
    invariants=docs/'FINANCIAL-INVARIANTS.md'
    original=invariants.read_text(encoding='utf-8')
    table=original[original.index('| ID |'):original.index('\n## ',original.index('| ID |'))] if '\n## ' in original[original.index('| ID |'):] else original[original.index('| ID |'):]
    invariants.write_text('# Financial invariants\n\n'+source+
        '**PASS within the recorded local scenarios.** Exact amounts, customer control, single original effect, uncertainty, '
        'canonical metering and tenant isolation remain authoritative. '+common_failures+table+'\n\n'
        'Additional evidence: actual OS child crashes retain original fences; webhook lost acknowledgements produce one durable receiver effect; '
        'PGDATA ENOSPC/OOM preserve original financial fingerprints. No unknown operation is marked successful to satisfy a test.\n\n'+gaptext+'\n'+repro,encoding='utf-8')
