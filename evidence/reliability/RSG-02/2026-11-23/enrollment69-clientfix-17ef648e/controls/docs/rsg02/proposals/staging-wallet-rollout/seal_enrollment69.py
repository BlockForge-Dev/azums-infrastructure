"""Freeze the next enrollment proposal after local-only verification."""
import datetime,json,re,shutil,stat,subprocess,sys
import enrollment69_run as runner

def main():
    r,h=runner.ROOT,runner.HERE;sha=runner.sha;save=runner.save
    packet=r/'evidence/reliability/RSG-02/2026-11-23/enrollment69-9402a069-prepared-v2'
    assert not packet.exists();packet.mkdir(parents=True)
    tested=subprocess.run([sys.executable,'-m','unittest','discover','-s',str(h),'-p','test_enrollment*.py','-v'],capture_output=True,timeout=60)
    (packet/'offline-tests.log').write_bytes(tested.stdout+tested.stderr)
    assert tested.returncode==0
    count=int(re.search(rb'Ran (\d+) tests',tested.stderr)[1]);assert count>=33
    for args,name in [(['node','--check',str(h/'enrollment69_browser.cjs')],'browser-syntax.log'),(['node',str(h/'enrollment69_browser.cjs')],'browser-inert.log')]:
        value=subprocess.run(args,capture_output=True,timeout=20);(packet/name).write_bytes(value.stdout+value.stderr);assert value.returncode==0
        if name=='browser-inert.log':assert json.loads(value.stdout)['phase']=='inert'
    controls=json.loads(runner.rollout.INPUTS.read_text())['controls'].copy()
    added=['enrollment69_spec.py','enrollment69_run.py','enrollment69_remote.py','enrollment69_browser.cjs','enrollment69_browser.diff','prepare_enrollment69_browser.py','test_enrollment69.py','enrollment_preflight_v2.py','test_enrollment_preflight_v2.py','wallet_foreground.py','customer_wallet_browser.cjs','test_enrollment_run.py','test_enrollment_spec.py','enrollment_run.py','enrollment_spec.py','seal_enrollment69.py']
    for name in added:controls[(h/name).relative_to(r).as_posix()]=sha(h/name)
    inputs={'status':'PREPARED_NOT_AUTHORIZED','source_sha256':runner.spec.SOURCE,
      'candidate_id':runner.spec.CANDIDATE,'continuation_id':runner.spec.CONTINUATION,'abandonment_id':runner.spec.ABANDONMENT,
      'prior_approval_id':runner.spec.PRIOR,'prior_candidate_id':runner.spec.UNUSED,
      'staging_result_sha256':sha(r/'docs/rsg02/preparation-replacement-staging-result.json'),
      'controls':controls,'limits':{'ssh_sessions':3,'overall_seconds':1800,'maximum_provider_queries':8,'provider_deadline_seconds':20,'maximum_incremental_usd':'0.01','scope_seconds_at_most':900},
      'offline_tests':count,'provider_creation_authorized':False}
    save(runner.INPUTS,inputs)
    request=f'''# Review: one genuine founder wallet enrollment, after schema-69 repair

**Prepared only. No enrollment window is active. No wallet creation is authorized.**

The [staging repair passed](preparation-replacement-staging-result.json): schema 69,
original records preserved, Lovable UI retained and financial workers paused.
The new executor passed {count} offline enrollment tests and browser syntax/inert
checks. These do not establish provider ownership or customer passkey acceptance.

## Exact customer and operation

- Founder: founder@getazums.com, owner `{runner.spec.OWNER}`.
- Workspace: `{runner.spec.ORG}`; Turnkey parent `{runner.spec.PARENT}`.
- Replacement candidate: `{runner.spec.CANDIDATE}`.
- Replacement approval: `{runner.spec.CONTINUATION}`.
- Append-only abandonment record: `{runner.spec.ABANDONMENT}`.
- Previous unused preparation: `{runner.spec.PRIOR}`, candidate `{runner.spec.UNUSED}`.
- Original unknown guard `{runner.spec.OLD}` and every historical row stay unchanged.

This approves preparation/registration for this one customer. It does not approve
creating the child workspace, reserving a provider dispatch, or moving money.

## Bounded execution requested

1. Open one controlled visible Chrome on https://staging.getazums.com/app/wallets
   using the existing dedicated customer profile. Reuse only its genuine session;
   if expired, the founder enters their password and MFA only on Azums. Do not
   copy cookies, read credentials, use a virtual authenticator or substitute QA.
   Correct native viewport sizing is retained. Browser lifetime is at most 30 minutes.
2. After genuine founder/MFA/visible-window verification, use at most **three pinned
   SSH sessions and 30 minutes overall**. Verify the deployed schema-69 image,
   existing identity/database mount sources, paused workers and absence of any
   old/new candidate enrollment or creation guard. Select the exact internal
   Postgres network rather than guessing from network-name prefixes.
3. Start and verify one finite, runtime-only watchdog on that internal network
   **before issuing or consuming replacement eligibility**. Maximum 256 MiB,
   0.25 CPU and 15 minutes, with two-second ticks. It has no provider settings or
   operator authority. Verify the actual runtime role through a read-only,
   resource-bounded temporary Postgres client; no secret value is emitted.
   The client is removed after its query. Refresh founder authentication and
   foreground PID through a two-way handoff once server preflight is ready.
4. Only after every preflight passes, issue a scope whose effective expiry is
   the earlier watchdog deadline, at most **15 minutes**; a minimum ten minutes
   must remain. Display its absolute Lagos/UTC expiry before the native prompt.
   A private operator may invoke `continuation-replace-preparation` **once**:
   up to **eight read-only Turnkey queries in 20 seconds**, expected cost $0,
   incremental ceiling **US$0.01**, and the atomic append-only abandonment plus
   new continuation approval if all reviewed evidence agrees. The app receives
   no provider credential; both extra operator activation flags exist only in
   that temporary operator. Remove the operator immediately after the invocation.
   An unknown or failed result is held and never automatically resubmitted.
5. Mount only the public manual-enrollment scope into the API. Native wallet
   enrollment is temporarily enabled for the exact founder; transfer dispatch,
   automatic provisioning and Paystack stay closed. Use the existing Lovable
   form to start one registration. The founder saves their own genuine passkey
   with the native device prompt; a PIN stays in Windows. Freeze/export the
   stored **public** intent through the private operator and retain its exact hash.
   No signing credential or private key is exported. Freezing makes no provider calls.
6. On completion, failure or timeout, remove the scope and its watchdog and
   restore the exact schema-69 ordinary API configuration. Two API configuration
   replacements, at most 60 seconds each, are permitted. Same-session cleanup
   is attempted on setup failure; the reserved cleanup connection remains bounded
   by the three-session total. Backend expiry rejects late enrollment even if
   transport prevents cleanup. Verify API readiness and paused workers. Keep all
   once markers and uncertain outcomes; do not reset an expired attempt.

If the provider observation commits but later setup fails, no automatic second
replacement is allowed. Preserve the evidence and hold. The scope is not opened
until the founder is actually available; review of this document starts no timer.

## Separate creation decision remains mandatory

Once real registration is accepted, present the exact frozen provider request,
hash, effective expiry, customer-only root/quorum, account derivations and the
one-attempt guard for **separate creation approval**. A fresh Turnkey device
confirmation remains mandatory. This preparation grants no reusable create/sign/
export/recovery permission, no funding or broadcast authority, and creates no
customer wallet by itself. No production changes, migration, worker restart,
DNS/TLS/firewall change, email, purchase, real funds or Git push are included.

## Frozen controls and limits

[Exact inputs](wallet-enrollment69-inputs.json), SHA-256 `{sha(runner.INPUTS)}`.
Source `{runner.spec.SOURCE}`; deployed image `{runner.spec.IMAGE}`.
Every control mismatch blocks execution. The failed older runner remains frozen.

Your earlier approval covered only the staging repair and expressly excluded
provider calls, enrollment activation and database approval records. RSG-02 and
the reviewed single-replacement policy require this separate preparation approval.
'''
    assert not runner.REQUEST.exists();runner.REQUEST.write_text(request,encoding='utf-8',newline='\n')
    for path in [runner.INPUTS,runner.REQUEST]:shutil.copyfile(path,packet/path.name)
    for relative,digest in controls.items():
        target=packet/'controls'/relative;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(r/relative,target);assert sha(target)==digest
    manifest={'status':'PASS_OFFLINE_PREPARATION_NOT_EXECUTED','offline_tests':count,'request_sha256':sha(runner.REQUEST),'inputs_sha256':sha(runner.INPUTS),'provider_requests':0,'ssh_sessions':0,'wallets_created':0,
      'retained_test_harness_corrections':['Restricted Windows TEMP access required normal owner execution; no ACL was relaxed.','Offline watchdog mock now supplies its process name, matching the real start function.','Local pipe-test authorization fixtures now contain the required request digest.'],
      'prior_incomplete_packet':'evidence/reliability/RSG-02/2026-11-23/enrollment69-9402a069-prepared',
      'packet':packet.relative_to(r).as_posix()}
    save(packet/'manifest.json',manifest)
    save(packet/'index.json',{p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    manifest['index_sha256']=sha(packet/'index.json');(packet/'index.sha256').write_text(manifest['index_sha256']+'  index.json\n',encoding='ascii')
    save(r/'docs/rsg02/wallet-enrollment69-prepared-result.json',manifest)
    for p in packet.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    print(json.dumps(manifest),flush=True)

if __name__=='__main__':main()
