"""Bind exact loaded candidate and immutable evidence before requesting approval."""
import datetime,json,pathlib,re,shutil,stat,subprocess,sys
import enrollment_clientfix_run as runner

def main():
    r,h=runner.ROOT,runner.HERE;sha=runner.sha;save=runner.save
    expected='17ef648e-f797-4556-b96f-25e988862b78'
    assert runner.spec.CANDIDATE==expected
    assert pathlib.Path(runner.spec.__file__).resolve().parent==h
    assert not runner.RUN.exists() and not runner.BROWSER.exists()
    old_request=r/'docs/rsg02/WALLET-ENROLLMENT69-CLIENTFIX-APPROVAL.md'
    old_inputs=r/'docs/rsg02/wallet-enrollment69-clientfix-inputs.json'
    old_auth=r/'docs/rsg02/wallet-enrollment69-clientfix-authorization.json'
    retired=json.loads(old_auth.read_text());assert retired['status']=='APPROVED_BUT_HELD_LOCAL_IMPORT_BINDING_MISMATCH'
    assert retired['request_sha256']==sha(old_request) and retired['inputs_sha256']==sha(old_inputs)
    assert retired['ssh_sessions_under_this_approval']==retired['provider_queries_under_this_approval']==0
    packet=r/'evidence/reliability/RSG-02/2026-11-23/enrollment69-bound-17ef648e'
    assert not packet.exists();packet.mkdir(parents=True)
    tests=subprocess.run([sys.executable,'-m','unittest','discover','-s',str(h),'-p','test_bound*.py','-v'],capture_output=True,timeout=60)
    (packet/'offline-tests.log').write_bytes(tests.stdout+tests.stderr);assert tests.returncode==0
    count=int(re.search(rb'Ran (\d+) tests',tests.stderr)[1]);assert count==32
    for command,name in [(['node','--check',str(h/'enrollment_clientfix_browser.cjs')],'browser-syntax.log'),(['node',str(h/'enrollment_clientfix_browser.cjs')],'browser-inert.log'),([sys.executable,str(h/'enrollment_clientfix_run.py'),'scope'],'operator-inert.log')]:
        p=subprocess.run(command,capture_output=True,timeout=20);(packet/name).write_bytes(p.stdout+p.stderr);assert p.returncode==0
        if name!='browser-syntax.log':assert json.loads(p.stdout)['candidate_id']==expected
    controls=json.loads(old_inputs.read_text())['controls'].copy()
    for path in h.iterdir():
        if path.is_file():controls[path.relative_to(r).as_posix()]=sha(path)
    prepare=h.parent/'prepare_enrollment_clientfix_v2.py';controls[prepare.relative_to(r).as_posix()]=sha(prepare)
    inputs={'status':'PREPARED_NOT_AUTHORIZED','source_sha256':runner.spec.SOURCE,'candidate_id':expected,'continuation_id':runner.spec.CONTINUATION,'abandonment_id':runner.spec.ABANDONMENT,
       'staging_result_sha256':sha(r/'docs/rsg02/preparation-replacement-staging-result.json'),
       'retired_request_sha256':sha(old_request),'retired_authorization_sha256':sha(old_auth),
       'controls':controls,'limits':{'ssh_sessions':3,'overall_seconds':1800,'maximum_provider_queries':8,'provider_deadline_seconds':20,'maximum_incremental_usd':'0.01','scope_seconds_at_most':900},'offline_tests':count,'provider_creation_authorized':False}
    assert not runner.INPUTS.exists();save(runner.INPUTS,inputs)
    request=f'''# Review: bound corrected wallet enrollment

**Prepared, not active. Registration only; actual provider creation is separate.**

The previous request `{sha(old_request)}` was approved but never executed. Final
verification discovered that its helper imported the parent module's old
candidate (`9402a069-8dda-4b91-991a-a3f910ab6ee0`) while the browser/remote source
contained the fresh candidate. Its generated review therefore repeated the old
IDs. No browser was opened, SSH session used, provider queried, approval appended
or passkey requested under that approval. It is now held, and remains preserved.

This request replaces that mixed binding. Its **uniquely named modules** are
checked by actual import location and literal IDs before reading authorization.
Tests preload the parent module to prove it cannot change the candidate. Actual
browser/operator entrypoints and the assembled remote program agree. This is a
helper correction; Rust/image/schema/role grants and signing rules are unchanged.

## Exact target

- Founder `founder@getazums.com`, owner `{runner.spec.OWNER}`.
- Azums workspace `{runner.spec.ORG}`; Turnkey parent `{runner.spec.PARENT}`.
- Candidate **`{expected}`**.
- Replacement approval **`{runner.spec.CONTINUATION}`**.
- Abandonment **`{runner.spec.ABANDONMENT}`**.
- Original unused preparation `{runner.spec.PRIOR}` / `{runner.spec.UNUSED}`.
- Prior unknown case `f1577464-b68b-43c1-abc2-da162d1b7f17` remains preserved.
- Prior failed preflight candidate `9402a069-8dda-4b91-991a-a3f910ab6ee0` stays closed.

## Same bounded operation

Approving this replacement binding **retires the previous unexecuted corrected
request's allowance**. It does not add a second budget: the two corrected
requests together permit at most **3 pinned SSH sessions / 30 minutes**, one
bounded Turnkey observation (**8 reads / 20 seconds / US$0.01 maximum incremental
cost**, expected $0) and one atomic replacement approval. No old slot is added.

1. Open one controlled visible Chrome for at most 30 minutes with the existing
   genuine founder profile. Reuse its legitimate session if valid; otherwise
   credentials/MFA are entered only by the founder on Azums. Read/copy no password,
   cookie, MFA seed or private key; no virtual authenticator or QA substitution.
   Retain native viewport and startup handling without bypassing Cloudflare.
2. Verify the exact founder/MFA and visible Chrome PID before starting the SSH
   allowance. On staging, check the exact schema-69 image, key/database mounts,
   Lovable UI, internal Postgres network, closed transfer/Paystack flags and paused
   financial/indexer/mailer workers. Recheck the old failed candidate has no
   approval, enrollment, guard or replacement-dispatch marker and that the original
   preparation is still unused. Any conflict blocks the observation/approval.
3. Start/verify the finite runtime-only watchdog before consuming eligibility:
   max 256 MiB / 0.25 CPU / 15 minutes, two-second ticks, no provider/operator
   settings. Check the real runtime role with the read-only temporary client
   running as **10001:10001**, all capabilities dropped. Expose no secret value;
   remove the client afterward. Refresh real founder/browser/foreground metadata
   through the two-way handoff after server preflight is ready.
4. Only then issue the exact-owner scope, expiring by the earlier watchdog deadline
   at most **15 minutes** from issuance, with more than ten minutes remaining.
   Show its actual UTC/Lagos expiry before the native prompt. Invoke private
   `continuation-replace-preparation` **once**: its bounded genuine read-only
   observation must agree with the reviewed evidence policy. Append abandonment
   plus continuation atomically only if every database guard passes. Remove the
   operator immediately. The API never receives a provider/create-capable key.
   Failure or uncertain result is held without automatic resubmission.
5. Temporarily mount only the public manual scope and enable exact-founder native
   enrollment. Keep automatic provisioning, transfers, Paystack and the three
   workers closed. Use the genuine Lovable form for one customer passkey; the
   founder completes the native device prompt and enters any PIN only in Windows.
   Freeze/export the stored **public** intent and hash; this makes no provider call
   and exports no private key or signing credential.
6. Remove scope/watchdog on completion, failure or timeout and restore the ordinary
   restricted schema-69 API. Two API configuration replacements, at most 60 seconds
   each, are permitted. Attempt same-session cleanup on setup failure; later
   cleanup stays within the three-session cap. Verify API health and paused workers.
   Backend expiry blocks late actions even if transport prevents cleanup. Preserve
   every old row/marker, and never reset a guard or retry an uncertain operation.

The short scope starts only after genuine session and visible-window checks;
approval of this document alone starts no timer. If replacement commits but
setup subsequently fails, hold; no further replacement is authorized.

## Separate creation review

After real registration, show the exact frozen provider body/hash, effective
expiry, customer-only root/quorum and Solana/EVM account derivations for separate
creation approval and the founder's Turnkey device confirmation. This preparation
permits **no child creation, creation arming/reservation, reusable provider policy,
signing, private-key export, recovery, funding, broadcasting, transfer, live payment,
production change, migration, email or Git push**.

## Evidence and binding

{count} offline tests passed, including actual module/path/ID binding and subprocess
entrypoints, parent-module preload, client UID, network/role/tenant/expiry holds,
two-way local pipes and uncertain-response handling. Browser syntax/inert checks
passed. These do not establish genuine customer passkey or wallet ownership.
Earlier Linux dummy-file UID proof and real read-only staging client success
remain separate retained evidence. No external action occurred in this correction.

[Exact inputs](wallet-enrollment69-clientfix-v2-inputs.json), SHA-256
`{sha(runner.INPUTS)}`. Source `{runner.spec.SOURCE}`;
image `{runner.spec.IMAGE}`. Every artifact/control mismatch blocks execution.

RSG-02 and the reviewed exact-target policy require this binding review because
the earlier approval named different IDs. Its approval is not silently rewritten
or treated as authority for this fresh candidate. The previous limits are retained.
'''
    assert not runner.REQUEST.exists();runner.REQUEST.write_text(request,encoding='utf-8',newline='\n')
    for p in (runner.REQUEST,runner.INPUTS,old_auth):shutil.copyfile(p,packet/p.name)
    for relative,digest in controls.items():
        p=packet/'controls'/relative;p.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(r/relative,p);assert sha(p)==digest
    result={'status':'PASS_BOUND_LOCAL_PREPARATION_NOT_EXECUTED','candidate_id':expected,'continuation_id':runner.spec.CONTINUATION,'abandonment_id':runner.spec.ABANDONMENT,'offline_tests':count,
      'request_sha256':sha(runner.REQUEST),'inputs_sha256':sha(runner.INPUTS),'retired_request_sha256':sha(old_request),'provider_queries':0,'ssh_sessions':0,'wallets_created':0,
      'packet':packet.relative_to(r).as_posix(),'rsg02':'IN_PROGRESS'}
    save(packet/'manifest.json',result)
    save(packet/'index.json',{p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    result['index_sha256']=sha(packet/'index.json');(packet/'index.sha256').write_text(result['index_sha256']+'  index.json\n',encoding='ascii')
    assert all(sha(packet/n)==v for n,v in json.loads((packet/'index.json').read_text()).items())
    save(r/'docs/rsg02/wallet-enrollment69-clientfix-v2-prepared-result.json',result)
    for p in packet.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    print(json.dumps(result),flush=True)

if __name__=='__main__':main()
