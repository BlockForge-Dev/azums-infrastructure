"""Create a new source-bound LOCAL evidence packet; never publishes remotely."""
from pathlib import Path
import argparse,hashlib,json,re,subprocess,zipfile
from rsg01_baseline import ROOT,sources

GAPS=[
    {'id':'RSG-G03','phase':9,'requirement':'Production workload saturation and every module/indexer backlog','finding':'Financial write profiles at 1/2/4 concurrent complete workflows retain per-module latency; signed queues drain 20/300/2500 deliveries with durable lost-ack deduplication. These bounded local profiles do not establish sustained hosted financial TPS or every independent indexer/provider backlog limit.'},
    {'id':'RSG-G05','phase':11,'requirement':'Long-horizon growth, archival and leak certification','finding':'A ten-minute soak grows synthetic history from 10000 toward 50000 events and samples resource/connection/WAL behavior. Long-run leak freedom, production retention and archival policy are not certified by this bounded observation.'},
]

def main(run,baseline):
    folder=(ROOT/run).resolve();assert folder.parent==ROOT/'.local/rsg01' and folder.name.startswith('final-')
    result=json.loads((folder/'validation.json').read_text());assert result['status']=='PASS_EXECUTED_LOCAL_CHECKS'
    manifest=json.loads((folder/'source-hashes.json').read_text());assert sources()==manifest
    assert all(x['exit_code']==0 and x['source_unchanged'] for x in result['stages'])
    head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip();assert head==result['base_commit']
    qa=ROOT/'.local/commercial-qa'/result['qa_run'];financial=json.loads((qa/'rsg01-financial.json').read_text())
    runtime=json.loads((ROOT/result['runtime_folder']/'validation.json').read_text());durability=json.loads((ROOT/result['durability_folder']/'validation.json').read_text())
    restore=json.loads((ROOT/result['restore_validation']).read_text());assert all(x['status']=='PASS' for x in [financial,runtime,durability,restore])
    process=json.loads((ROOT/result['supplemental_qa_folders']['process']/'rsg01-process.json').read_text())
    writes=json.loads((ROOT/result['supplemental_qa_folders']['writes']/'rsg01-writes.json').read_text())
    for path in result['supplemental_qa_folders'].values():
        assert json.loads((ROOT/path/'rsg01-source-hashes.json').read_text())==manifest
    resources=json.loads((ROOT/result['resource_fault_folder']/'validation.json').read_text())
    assert all(x['status']=='PASS' and x['real_provider_requests']==0 for x in [process,writes,resources])
    expected={'wallet_creation_reply_timeout_after_provider_commit','delayed_signing_reply_retains_one_original_signature',
        'screening_timeout','custody_stale_credentials','custody_revoked','custody_outage'}
    assert expected<={c['case'] for c in financial['cases']}
    assert all(p['receiver_state_never_regressed'] and p['out_of_order_attempts']>0 and p['receiver_effects']==p['events']
        for p in writes['webhook_backlog']['profiles'])
    assert writes['gas_budget']['approved_global_daily_raw']=='80000' and len(writes['gas_budget']['boundary_proofs'])==4
    assert all(p['status']=='PASS' and p['spent_raw']=='80000' and p['extra_sponsored_request_rejected']
        and p['no_extra_transfer_usage_signature_or_ledger_effect'] for p in writes['gas_budget']['boundary_proofs'])
    assert len(process['cases'])==5 and all(c['status']=='PASS' for c in process['cases'])
    assert runtime['soak']['requested_seconds']==600
    extension=json.loads((ROOT/'.local/rsg01-extension/4ad8c7a85623/baseline.json').read_text())
    assert extension['prior_source_files_verified']==818 and extension['prior_artifacts_verified']==24
    staff=next(c for c in financial['cases'] if c.get('case')=='approved_staff_restriction_lifecycle')
    assert staff['status']=='PASS' and staff['real_staff_grants_created']==0
    assert restore['restored_approved_staff_restrictions_and_revocation_history']
    assert all(x['real_provider_requests']==0 for x in [result,financial,runtime,durability])
    previous=(ROOT/baseline).resolve();assert previous.parent==ROOT/'.local/rsg01'
    before=json.loads((previous/'baseline.json').read_text());assert before['previous_source_files_verified']==721 and before['base_commit']==head
    rust=sum(int(n) for n in re.findall(r'test result: ok\. (\d+) passed; 0 failed;', (folder/'rust.log').read_text()))
    log=re.sub(r'\x1b\[[0-9;]*m','',(folder/'frontend_tests.log').read_text());tests=re.findall(r'Tests\s+(\d+) passed',log);assert tests
    fp=result['source_fingerprint'];packet=ROOT/'evidence/reliability/RSG-01/2026-11-21'/fp[:16];packet.mkdir(parents=True,exist_ok=False)
    archive=ROOT/'.local/rsg01-checkpoints'/(fp+'.zip');archive.parent.mkdir(parents=True,exist_ok=True)
    with zipfile.ZipFile(archive,'x',compression=zipfile.ZIP_DEFLATED) as z:
        for name in sorted(manifest):z.write(ROOT/name,name)
    with zipfile.ZipFile(archive) as z:assert z.testzip() is None and all(hashlib.sha256(z.read(p)).hexdigest()==h for p,h in manifest.items())
    summary={**result,'rust_tests_passed':rust,'frontend_tests_passed':int(tests[-1]),'source_archive_sha256':hashlib.sha256(archive.read_bytes()).hexdigest(),'source_archive':str(archive.relative_to(ROOT)),'full_RSG01_certified':False,'remaining_local_gaps':GAPS}
    lint=re.search(r'(\d+) problems \((\d+) errors, (\d+) warnings\)',(folder/'frontend_lint.log').read_text())
    summary['frontend_lint_warning_count']=int(lint[3]) if lint else None
    from rsg01_reports import render
    render(ROOT,summary,financial,runtime,durability,restore,process,writes,resources,GAPS)
    data={'validation.json':summary,'source-hashes.json':manifest,'baseline.json':before,'financial-faults.json':financial,'runtime-capacity.json':runtime,'durability.json':durability,'restore.json':restore,'environment.json':json.loads((folder/'environment.json').read_text())}
    data.update({'financial-process-crashes.json':process,'financial-writes.json':writes,'resource-exhaustion.json':resources,'extension-baseline.json':extension,'verdicts.json':summary['verdicts']})
    data['coverage-dispositions.json']={'critical_os_crash_boundaries':[c['case'] for c in process['cases']],
        'direct_provider_failure_cases':sorted(expected),'provider_failover':{'status':'NOT_APPLICABLE','reason':'No automatic multi-provider failover is supported; missing evidence stops new financial work safely.'},
        'circuit_breaker':{'status':'NOT_APPLICABLE','reason':'No universal circuit breaker is added; durable financial fences remain authoritative.'},
        'webhook_jitter':'bounded deterministic exponential notification retry; no economic dispatch retries',
        'scope':'Named cases only; not exhaustive state-space or production certification'}
    data['stage-logs.json']={s['stage']:{'path':str((folder/(s['stage']+'.log')).relative_to(ROOT)),
        'sha256':hashlib.sha256((folder/(s['stage']+'.log')).read_bytes()).hexdigest(),
        'bytes':(folder/(s['stage']+'.log')).stat().st_size,'exit_code':s['exit_code']} for s in result['stages']}
    data['RSG-D05-rotation-before.json']=json.loads((ROOT/'.local/rsg01-extension/4ad8c7a85623/RSG-D05-rotation-before.json').read_text())
    data['RSG-D07-load-budget-before.json']=json.loads((ROOT/'.local/rsg01-extension/4ad8c7a85623/RSG-D07-load-budget-before.json').read_text())
    jitter=json.loads((ROOT/'.local/rsg01-extension/4ad8c7a85623/RSG-D06-jitter-comparison.json').read_text())
    assert re.search(re.escape(jitter['required_final_rust_test'])+r'\s+\.\.\. ok',(folder/'rust.log').read_text())
    data['RSG-D06-jitter-comparison.json']=jitter
    for name,value in data.items():(packet/name).write_text(json.dumps(value,indent=2)+'\n')
    for name in ['RSG-D01-failing-source-hashes.json','RSG-D03-missing-routes-before.json','RSG-D04-http-failure-before.json']:
        p=previous/name
        if p.is_file():
            raw=p.read_bytes()
            if raw.startswith(b'\xff\xfe'):raw=raw.decode('utf-16').encode('utf-8')
            (packet/name).write_bytes(raw)
    readme=f"""# RSG-01 local reliability review

**Executed local checks: PASS. Full RSG-01 certification: NOT MET.** The specific unexecuted requirements in `validation.json` remain acceptance gates; test counts do not waive them. No production or external provider certification is claimed.

Source `{fp}` binds {len(manifest)} files against unchanged base commit `{head}`. All checks in this packet ran against this final source. No prior backend check is silently reused. The baseline independently verified all 721 previous source hashes and reproduced the earlier financial suite before fixes.

- {rust} regular Rust tests and {tests[-1]} frontend tests passed.
- {len(result['stages'])} recorded final stages passed, including normal builds, contracts, security scans, infrastructure tests, actual HTTP load, restore and fault drills.
- {len(financial['cases'])} new financial reliability scenarios and four bounded in-process load profiles passed.
- Normal HTTP startup/growth/stress profiles, a ten-minute soak, 4,000 quarantined wallet records and history growth toward 50,000 synthetic events are separate from genuine provider wallets or funded capacity.
- Five actual application process-crash cases with a surviving independent fake provider, concurrent full financial-write profiles and signed backlog delivery profiles passed. See their separate machine-readable manifests.
- PostgreSQL restart, connection termination, two retained/restored recovery points, corrupt-backup rejection, PGDATA volume exhaustion and actual cgroup OOM passed. See the full financial restore for table, sequence, archive and receipt checks.

## Repairs

1. Checkout assessment reuses its transaction connection. The former implementation failed a one-connection regression; the corrected path completes under a two-second deadline.
2. Native financial requests have bounded tenant/work/recovery capacity, separate quotas for recovery reads and a process request ceiling. Limits remain enabled during stress tests.
3. Published native routes are checked against actual Axum registration. Missing gas, cross-chain and compliance route registrations were added to their existing handlers, retaining existing permission and signing rules.
4. The explicitly approved staff restriction lifecycle uses a separate current grant, recent MFA, organization locking, revision checks, immutable original responses and atomic audit records. It cannot sign, transfer funds or revive a closed financial attempt. No real staff account is granted access.
5. The normal HTTP admission ceiling is 32 handlers for the eight-connection pool. A 128-handler ceiling produced one client failure at concurrency 100; the lower bound is retested with the original strict assertions, including 500 concurrent requests. Safe overload rejection is reported separately from successful capacity.
6. Webhook rotation now counts active endpoints; additive migration 0066 bounds URL uniqueness to active destinations. The five-active bound and all old history remain. Both retained failing-before defects are retested after the fix. Bounded deterministic retry jitter spreads notification retries while retaining the eight-attempt terminal bound; economic dispatch gains no retries.

## Limits and next acceptance gates

"""+'\n'.join(f"- **{g['id']}**: {g['finding']}" for g in GAPS)+f"""

Official USDT, customer device ownership, accepted external screening, real funded providers, the agreed external webhook receiver and production acceptance remain separate. Fake TEST_USDT and QA signing/screening are excluded from default API/worker builds.

## Reproduction and integrity

Run `python tools/check_rsg01.py` locally with installed offline dependencies and Docker. Then `python tools/publish_rsg01.py <completed-gate-folder> <pre-change-baseline-folder>` creates a new packet. Earlier evidence is never overwritten.

Private logs: `{run}`. QA run: `{result['qa_run']}`. The source archive stays private at `{archive.relative_to(ROOT)}` with SHA-256 `{summary['source_archive_sha256']}`. `index.json` hashes every public packet artifact; `index.sha256` is its root digest. This is a local write-once, tamper-evident index, not a production trust anchor.

Nothing was pushed or deployed. No VPS, production credential, real customer wallet, paid provider credit or real fund was used.

`stage-logs.json` binds every retained final stage log without publishing its contents. The architecture, incident runbooks and approved admin proposal remain supporting design references; current measurements and verdicts are in the nine required reports and machine-readable manifests.
"""
    (packet/'README.md').write_text(readme)
    for name in ['RSG-01-EXECUTIVE-REPORT.md','FINANCIAL-INVARIANTS.md','CONCURRENCY-AND-FAULT-RESULTS.md','SCALABILITY-BENCHMARKS.md','CAPACITY-AND-BOTTLENECKS.md','SECURITY-AND-TENANT-ISOLATION.md','RECOVERY-AND-DISASTER-READINESS.md','REMAINING-EXTERNAL-GATES.md','INCIDENT-RUNBOOKS.md','SLO-PROPOSAL.md','ARCHITECTURE-REVIEW.md','ADMIN-RESTRICTIONS-PROPOSAL.md']:
        path=ROOT/'docs/reliability'/name
        assert path.is_file(),name
        (packet/name).write_bytes(path.read_bytes())
    index={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(packet.iterdir()) if p.is_file()}
    with (packet/'index.json').open('x') as out:json.dump(index,out,indent=2);out.write('\n')
    index_bytes=(packet/'index.json').read_bytes()
    (packet/'index.sha256').write_text(hashlib.sha256(index_bytes).hexdigest()+'  index.json\n')
    stored=json.loads((packet/'index.json').read_text())
    assert all(hashlib.sha256((packet/name).read_bytes()).hexdigest()==digest for name,digest in stored.items())
    assert (packet/'index.sha256').read_text().split()[0]==hashlib.sha256((packet/'index.json').read_bytes()).hexdigest()
    assert len(summary['verdicts'])==10 and summary['verdicts'][-1]['verdict']=='NOT TESTED'
    for name in stored:
        if (ROOT/'docs/reliability'/name).is_file():
            assert (packet/name).read_bytes()==(ROOT/'docs/reliability'/name).read_bytes()
    (folder/'publication-readback.json').write_text(json.dumps({'status':'PASS','artifacts_verified':len(stored),'archive_source_files_verified':len(manifest),'source_fingerprint':fp,'index_sha256':hashlib.sha256(index_bytes).hexdigest(),'pushed':False,'vps_used':False},indent=2)+'\n')
    assert sources()==manifest
    print(json.dumps({'status':'PASS_EXECUTED_LOCAL_CHECKS','full_RSG01_certified':False,'packet':str(packet.relative_to(ROOT)),'rust_tests':rust,'frontend_tests':int(tests[-1])}),flush=True)
    return packet

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('run');p.add_argument('baseline');a=p.parse_args();main(a.run,a.baseline)
