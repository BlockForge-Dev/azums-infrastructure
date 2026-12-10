"""Seal completed, source-bound RSG-01 LOCAL closure without remote publication."""
from pathlib import Path
import argparse,hashlib,json,re,subprocess,zipfile
from rsg01_baseline import ROOT,sources

def read(path):return json.loads(path.read_text(encoding='utf-8'))
def digest(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def encode(value):return json.dumps(value,indent=2,ensure_ascii=True)+'\n'

def main(run,baseline):
    gate=(ROOT/run).resolve();assert gate.parent==ROOT/'.local/rsg01'
    result=read(gate/'validation.json');manifest=read(gate/'source-hashes.json')
    assert result['status']=='PASS_EXECUTED_LOCAL_CHECKS' and sources()==manifest
    assert all(s['exit_code']==0 and s['source_unchanged'] for s in result['stages'])
    assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()==result['base_commit']
    before=read(ROOT/baseline/'baseline.json');old=ROOT/before['packet']
    old_index=read(old/'index.json');assert digest(old/'index.json')==(old/'index.sha256').read_text().split()[0]
    assert all(digest(old/name)==sha for name,sha in old_index.items())
    assert before['source_files_verified']==825 and before['indexed_artifacts_verified']==34
    qa=ROOT/'.local/commercial-qa'/result['qa_run']
    financial=read(qa/'rsg01-financial.json')
    process=read(ROOT/result['supplemental_qa_folders']['process']/'rsg01-process.json')
    writes=read(ROOT/result['supplemental_qa_folders']['writes']/'rsg01-writes.json')
    streams=read(ROOT/result['supplemental_qa_folders']['streams']/'rsg01-streams.json')
    runtime=read(ROOT/result['runtime_folder']/'validation.json')
    restore=read(ROOT/result['restore_validation']);durability=read(ROOT/result['durability_folder']/'validation.json');resources=read(ROOT/result['resource_fault_folder']/'validation.json')
    for path in result['supplemental_qa_folders'].values():assert read(ROOT/path/'rsg01-source-hashes.json')==manifest
    assert all(d['status']=='PASS' and d['real_provider_requests']==0 for d in [financial,process,writes,streams,runtime,durability,resources])
    assert restore['status']=='PASS' and restore['provider_requests']==0 and restore['all_public_tables_and_sequences_identical']
    assert [p['concurrent_workflows'] for p in writes['profiles']]==[1,2,4,8,16,32]
    assert all(p['completed_workflows']==p['concurrent_workflows'] and p['unauthorized_duplicate_effects']==0 and p['shared_production_ingress_guard_exercised'] and p['shared_production_ingress_limit']==32 for p in writes['profiles'])
    assert len(writes['gas_budget']['boundary_proofs'])==4 and all(p['no_extra_transfer_usage_signature_or_ledger_effect'] for p in writes['gas_budget']['boundary_proofs'])
    crashes=writes['profiles'][-1]['concurrent_crash_proofs']
    assert crashes['concurrent_financial_load'] and any(c['concurrent_peer_handler_completions']>0 for c in crashes['cases'])
    assert streams['queues_drained'] and streams['new_unique_verified_deposits']==90 and streams['unfinalized_settlement_rejected']
    assert runtime['soak']['requested_seconds']==3600 and runtime['soak']['actual_seconds']>=3600
    assert len(runtime['soak']['resource_samples'])>=200 and runtime['financial_completion_counts_preserved']
    lint=(gate/'frontend_lint.log').read_text(encoding='utf-8')
    match=re.search(r'(\d+) problems \((\d+) errors, (\d+) warnings\)',lint)
    assert match and (int(match[2]),int(match[3]))==(0,19) and 'react-hooks/exhaustive-deps' not in lint
    assert 'session-lifecycle.test.tsx' in (gate/'frontend_tests.log').read_text(encoding='utf-8')
    rust=sum(map(int,re.findall(r'test result: ok\. (\d+) passed; 0 failed;', (gate/'rust.log').read_text(encoding='utf-8'))))
    front=re.sub(r'\x1b\[[0-9;]*m','',(gate/'frontend_tests.log').read_text(encoding='utf-8'))
    frontend=int(re.findall(r'Tests\s+(\d+) passed',front)[-1])
    previous_writes=read(old/'financial-writes.json');previous_runtime=read(old/'runtime-capacity.json')
    prior_hardware=read(old/'environment.json')['hardware'];current_hardware=read(gate/'environment.json')['hardware']
    hardware_equivalence={key:prior_hardware[key]==current_hardware[key] for key in ['cpu','logical_cpus','architecture']}
    hardware_equivalence['physical_ram']=prior_hardware['memory_bytes']['physical_total']==current_hardware['memory_bytes']['physical_total']
    hardware_equivalence['docker_resources']=all(prior_hardware['docker'][k]==current_hardware['docker'][k] for k in ['NCPU','MemTotal'])
    hardware_equivalence['database_limits']=previous_runtime['database_limits']==runtime['database_limits']
    assert all(hardware_equivalence.values()),'baseline hardware/resource allocation differs; do not claim equivalent comparison'
    comparison=[]
    for a,b in zip(previous_writes['profiles'],writes['profiles'][:3]):
        ratio=b['elapsed_seconds']/a['elapsed_seconds']
        comparison.append({'profile':b['profile'],'metric':'complete_workflow_cohort_elapsed_seconds','previous':a['elapsed_seconds'],'current':b['elapsed_seconds'],'ratio':ratio,'regression_threshold_ratio':1.25,'flagged':ratio>1.25,'same_database_pool':b['db_pool_limit']==a['db_pool_limit']})
    for a,b in zip(previous_runtime['profiles'],runtime['profiles']):
        for metric,prior,current,threshold,lower in [
            ('successful_read_p95_ms',a['success_latency_ms']['p95'],b['success_latency_ms']['p95'],1.25,False),
            ('successful_read_requests_per_second',a['successes_per_second'],b['successes_per_second'],.8,True)]:
            ratio=current/prior
            comparison.append({'profile':b['profile'],'metric':metric,'previous':prior,'current':current,'ratio':ratio,'regression_threshold_ratio':threshold,'flagged':ratio<threshold if lower else ratio>threshold,'qualification':'same offered workload and physical host; accepted subsets and background host contention may differ; no dedicated-host statistical claim'})
    regressions=[c for c in comparison if c['flagged']]
    comparison_report={'scope':'SAME_PHYSICAL_HOST_BOUNDED_COMPARISON_NOT_PRODUCTION_SLA','measurements':comparison,'flagged_regressions':regressions,'disposition':'All flagged changes remain visible as measured regression signals. Shared-host and accepted-subset effects prevent attributing causation to code from one run. No throughput promise or safety-limit relaxation is made. Current measured limits govern this packet.','performance_optimization_changes':'none; transaction connection reuse fixes starvation while preserving validation and locking','correctness_limits_preserved':True}
    comparison_report['hardware_equivalence']=hardware_equivalence
    verdicts=[
        ('Executed local functional acceptance','PASS','All final stages and named local workflows passed.'),
        ('Financial correctness','PASS','Executed local exact-amount, uniqueness, conservation, finality, canonical usage and invoice cases.'),
        ('Financial concurrency safety','PASS','1/2/4/8/16/32 cohorts, bounded admission, shared-budget denials, concurrent crash/recovery proofs.'),
        ('Locally measured scalability','PASS','Resource-bounded measured profiles only; regression signals and bottlenecks explicitly retained.'),
        ('Long-run stability','PASS','Executed 60-minute read/history-growth soak only; not indefinite leak freedom or 60-minute funded throughput.'),
        ('Local reliability gate completion','PASS','Mandatory locally executable closure criteria satisfied for this packet.'),
        ('External-provider acceptance','NOT TESTED','No provider access; customer device, vendor, official asset and funded acceptance remain mandatory.'),
        ('Hosted/production readiness','NOT TESTED','No push, deployment, VPS, hosted capacity, operational acceptance or real funds.')]
    fp=result['source_fingerprint'];packet=ROOT/'evidence/reliability/RSG-01/2026-11-21'/fp[:16]
    packet.mkdir(parents=True,exist_ok=False)
    archive=ROOT/'.local/rsg01-checkpoints'/(fp+'.zip');archive.parent.mkdir(parents=True,exist_ok=True)
    with zipfile.ZipFile(archive,'x',compression=zipfile.ZIP_DEFLATED) as z:
        for name in sorted(manifest):z.write(ROOT/name,name)
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None and set(z.namelist())==set(manifest)
        assert all(hashlib.sha256(z.read(p)).hexdigest()==sha for p,sha in manifest.items())
    summary={**result,'status':'PASS_SCOPED_LOCAL_CLOSURE','local_acceptance':'PASS','rust_tests_passed':rust,'frontend_tests_passed':frontend,'frontend_lint_warnings':19,'source_archive':str(archive.relative_to(ROOT)),'source_archive_sha256':digest(archive),'prior_packet':str(old.relative_to(ROOT)),'prior_packet_artifacts_reverified':len(old_index),'verdicts':[{'area':a,'verdict':b,'scope':c} for a,b,c in verdicts],'full_RSG01_certified':False,'production_approved':False,'performance_regression_flags':len(regressions)}
    logs={s['stage']:{'path':str((gate/(s['stage']+'.log')).relative_to(ROOT)),'sha256':digest(gate/(s['stage']+'.log')),'exit_code':s['exit_code']} for s in result['stages']}
    artifacts={'validation.json':summary,'source-hashes.json':manifest,'baseline.json':before,'financial-faults.json':financial,'financial-process-crashes.json':process,'financial-writes.json':writes,'worker-indexer-pressure.json':streams,'runtime-capacity.json':runtime,'restore.json':restore,'durability.json':durability,'resource-exhaustion.json':resources,'performance-comparison.json':comparison_report,'stage-logs.json':logs,'verdicts.json':summary['verdicts'],'environment.json':read(gate/'environment.json')}
    for name,value in artifacts.items():(packet/name).write_text(encode(value),encoding='utf-8')
    source=f"Source `{result['base_commit']}` plus working-source SHA-256 `{fp}` ({len(manifest)} files). Git HEAD alone does not identify the uncommitted source. Final gate `{run}`.\n\n"
    verdict_table='| Area | Verdict | Scope |\n| --- | --- | --- |\n'+'\n'.join(f'| {a} | {b} | {c} |' for a,b,c in verdicts)
    financial_table='| Concurrency | Completed workflows | Seconds | Ledger effects | Canonical operations | Canonical op/s | Max lock waiters |\n| ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n'+'\n'.join(f"| {p['concurrent_workflows']} | {p['completed_workflows']} | {p['elapsed_seconds']:.3f} | {p['all_provider_economic_effects_including_crash_probes']} | {p['canonical_completed_operations']} | {p['canonical_completed_operations_per_second']:.4f} | {max(s['lock_waiters'] for s in p['resource_samples'])} |" for p in writes['profiles'])
    samples=runtime['soak']['resource_samples']
    resource_summary={k:{'min':min(s[k] for s in samples),'max':max(s[k] for s in samples)} for k in ['rss_bytes','db_connections','db_lock_waiters','database_bytes','wal_growth_bytes','available_host_ram_bytes','free_workspace_disk_bytes','pending_deposit_lookups','pending_webhooks']}
    artifacts_resource=packet/'soak-resource-ranges.json';artifacts_resource.write_text(encode(resource_summary),encoding='utf-8')
    external=('Mandatory before production: accepted customer device ownership with real custody provider; funded testnet deposit/payout/batch/treasury and recovery demonstrations; approved Solana fee payer and Base paymaster budgets; genuine CCTP burn/attestation/mint; accepted network-specific screening and review; trusted outcome receipt issuer; official USDT identity/coverage; real external HTTPS webhook receiver; approved tariffs/provider costs/currencies and renewal lifecycle; hosted security, capacity, offsite restore and operations acceptance.\n\n'
              'Local TEST_USDT is an explicitly simulated six-decimal asset, not official Tether. QA passkeys and raw node fixtures establish local behavior only. No live financial execution is authorized.\n')
    limits=('Measured upper cohort: 32 concurrent complete financial workflows, 16 pooled connections. This is not a saturation ceiling or a production TPS claim. The unchanged 32-request ingress guard is shared by the API and measured financial handlers; financial admission remains 64 new / 32 recovery and 8 per tenant per lane. Recovery has separate capacity. Existing 20-item batch bound remains. Higher financial cohorts use declared finite QA-only gas approvals; negative exhaustion proofs remain mandatory.\n\n'
            'Worker pressure uses 1/2/4 distinct OS processes, two independent receiving streams, 43 Solana and 47 Base events. Fixture due times are accelerated to avoid waiting a minute for each read-only lookup. Production lease checks, finality, signing, budgets and uniqueness are unchanged. This does not certify arbitrary network volume or provider subscription capacity.\n\n'
            'The 60-minute soak exercises normal read APIs and synthetic history growth, not an hour of funded execution. It cannot prove indefinite leak freedom, retention/archival policy, contractual availability or hosted scaling. Shared host activity limits causal interpretation of one-run performance comparisons.\n')
    repairs=('Application fixes: signing ownership/registration checks now reuse their existing transaction connection, removing nested pool acquisition; the React session effect uses stable dependencies and monotonic invalidation so an old StrictMode response cannot replace the current identity. A one-connection transaction check and a failing-before/passing-after session regression cover these defects. The unchanged outer API admission guard is shared with the financial harness so its 32-request bound is exercised as well. No financial rule, custody boundary, quota or permission was relaxed.\n')
    reports={
        'RSG-01-EXECUTIVE-REPORT.md':f"# RSG-01 final scoped LOCAL closure\n\n{source}**Local acceptance: PASS. External and hosted/production acceptance: NOT TESTED.**\n\n{rust} regular Rust tests, {frontend} frontend tests and {len(result['stages'])} final stages passed. Nineteen development-only Fast Refresh warnings remain; zero lint errors or Hook dependency warnings.\n\n{verdict_table}\n\n{repairs}\n{financial_table}\n\n{limits}\n{external}",
        'FINANCIAL-INVARIANTS.md':f"# Financial invariants\n\n{source}{repairs}\nExact raw amounts, cryptographic customer authority, original request identity, single dispatch/signing fences, verified finality, isolated assets and tenants, bounded gas reservations, canonical usage and immutable invoices remain authoritative. The packet retains the complete executed financial-fault cases, per-cohort conservation assertions, exhaustion proofs, original crash records and restored financial fingerprints. Unknown results retain their original identity and remain explicitly uncertain; they are never promoted to settlement to satisfy a test.\n",
        'CONCURRENCY-AND-FAULT-RESULTS.md':f"# Concurrency and fault results\n\n{source}{financial_table}\n\nFive isolated OS crash boundaries were repeated inside the 32-workflow cohort. `financial-writes.json` retains each concurrent crash's peer handler completion count, original transfer/activity evidence and final or uncertain state. Separate read-only worker processes restart between rounds and resume persisted checkpoints. The signed webhook fan-out profiles retain durable lost-ack deduplication, retries and complete drain. Resource exhaustion/restore checks ran again on final source. Named boundaries are not an exhaustive state-space proof.\n",
        'SCALABILITY-BENCHMARKS.md':f"# Local scalability benchmarks\n\n{source}{financial_table}\n\n{limits}\n`financial-writes.json` records per-operation p50/p95/p99, lock/connection samples, canonical usage, active transfer states and lookup queues. `runtime-capacity.json` retains HTTP success/rejection rates and latency separately. Handler calls, verified ledger effects and completed workflows are distinct metrics. `worker-indexer-pressure.json` retains per-round verified deposit throughput, queue depths and checkpoints.\n\nCompared with sealed baseline `{old.name}`: {len(regressions)} threshold flags; see every actual measurement and disposition in `performance-comparison.json`. Investigation thresholds are over 25% slower elapsed/p95 or over 20% lower successful throughput. A safe overload rejection is not a successful operation.\n",
        'CAPACITY-AND-BOTTLENECKS.md':f"# Capacity and bottlenecks\n\n{source}{limits}\nThe one-connection signing transaction regression prevents connection-pool starvation without adding pool capacity. Lock waits are sampled rather than cumulatively instrumented; short waits between samples may be missed. CPU/RSS samples include controller measurement overhead. Queue drainage is certified only for the named local fixtures. See `soak-resource-ranges.json` and raw periodic samples for observed resource limits.\n",
        'SECURITY-AND-TENANT-ISOLATION.md':f"# Security and tenant isolation\n\n{source}{repairs}\nAll final permission/audience/MFA, current-grant, restriction lifecycle, input, contract and default-build boundaries passed. QA transports and signer credentials are excluded from normal API/worker feature graphs. No real account privilege or provider policy was changed. `FRONTEND-LINT-DISPOSITIONS.md` explains every retained warning; the full final lint and regression logs are hash-bound. Local credential-pattern scanning is a bounded check, not an independent security audit.\n",
        'RECOVERY-AND-DISASTER-READINESS.md':f"# Local recovery verification\n\n{source}The final source passed complete local restore, independent receipt verification, durability checks, isolated PGDATA exhaustion and actual OOM recovery. Concurrent financial crash proofs retain original signing/dispatch identities; after an uncertain fence there is no automatic new external effect. Both receiving queues drained after simulated RPC gaps and worker process restarts. The soak ended with actual API and observer kill/restart and unchanged financial completion counts. Offsite restore and hosted recovery remain untested.\n",
        'REMAINING-EXTERNAL-GATES.md':f"# Remaining external and production gates\n\n{source}{external}\nThese prerequisites are mandatory for production and are deliberately separate from the scoped local verdict.\n\n{limits}",
        'SLO-PROPOSAL.md':f"# Local measurements and unapproved SLOs\n\n{source}The current packet establishes observed local measurements, not a hosted SLA. Financial throughput means completed canonical operations/effects; uncertain, failed and safely rejected work is reported separately. Deposit delay is measured from eligible simulated finality to canonical retained observation. Webhook throughput includes unique receiver effects and complete backlog drain.\n\n{limits}\nProposed hosted targets in earlier design documents remain proposals until a workload, budget, vendor guarantees and operational acceptance are approved.\n"}
    docs=ROOT/'docs/reliability'
    for name,body in reports.items():
        body+='\nReproduce: `python tools/check_rsg01.py`, then `python tools/publish_rsg01_closure.py <gate-folder> <closure-baseline-folder>`. Installed offline dependencies and disposable local Docker are required. No real provider settings are inherited.\n'
        (docs/name).write_text(body,encoding='utf-8');(packet/name).write_text(body,encoding='utf-8')
    for name in ['RSG-01-LOCAL-CLOSURE-PLAN.md','FRONTEND-LINT-DISPOSITIONS.md','INCIDENT-RUNBOOKS.md','ARCHITECTURE-REVIEW.md','ADMIN-RESTRICTIONS-PROPOSAL.md']:(packet/name).write_bytes((docs/name).read_bytes())
    (packet/'README.md').write_text('# RSG-01 final LOCAL evidence\n\n'+source+verdict_table+'\n\n'+limits+'\nRead `RSG-01-EXECUTIVE-REPORT.md`. Raw logs and source archive remain private; their hashes and locations are retained in the packet. `index.json` and `index.sha256` bind all public artifacts. This create-only local packet is tamper-evident evidence, not an external attestation. Prior packets were reverified and preserved. No push, VPS, deployment, real provider or real fund was used.\n',encoding='utf-8')
    index={p.name:digest(p) for p in sorted(packet.iterdir()) if p.is_file()}
    with (packet/'index.json').open('x',encoding='utf-8') as out:out.write(encode(index))
    with (packet/'index.sha256').open('x',encoding='utf-8') as out:out.write(digest(packet/'index.json')+'  index.json\n')
    assert all(digest(packet/name)==sha for name,sha in read(packet/'index.json').items())
    assert all(digest(old/name)==sha for name,sha in old_index.items()) and sources()==manifest
    (gate/'publication-readback.json').write_text(encode({'status':'PASS','packet':str(packet.relative_to(ROOT)),'artifacts_verified':len(index),'source_files_verified':len(manifest),'index_sha256':digest(packet/'index.json'),'prior_packet_unchanged':True,'pushed':False,'vps_used':False}),encoding='utf-8')
    print(encode({'status':'PASS_SCOPED_LOCAL_CLOSURE','packet':str(packet.relative_to(ROOT)),'rust_tests':rust,'frontend_tests':frontend,'performance_regression_flags':len(regressions)}),flush=True)
    return packet

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('run');p.add_argument('baseline');a=p.parse_args();main(a.run,a.baseline)
