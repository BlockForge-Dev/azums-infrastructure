"""Seal corrected enrollment preparation and retained no-effect failure evidence."""
import datetime,difflib,json,re,shutil,stat,subprocess,sys
import enrollment69_run as runner

def main():
    r,h=runner.ROOT,runner.HERE;sha=runner.sha;save=runner.save;parent=h.parent
    oldrun=runner.BASE/'enrollment-9402a069-8dda-4b91-991a-a3f910ab6ee0'
    old=json.loads((oldrun/'open-result.json').read_text());readback=json.loads((oldrun/'failure-readback-result.json').read_text())
    assert old['remote_observation']['cleanup']['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    assert readback['status']=='PASS_FAILED_PREFLIGHT_RECONCILED_NO_REPLACEMENT_DISPATCH'
    assert readback['result']['metadata']=={'schema':69,'prior_unused':True,'replacement_rows':0,'candidate_approvals':0,'candidate_enrollments':0,'candidate_guards':0,'founder_wallets':0}
    uid=json.loads((runner.BASE/'enrollment69-client-uid-reproduction.json').read_text());assert uid['status']=='PASS_LOCAL_LINUX_UID_FILE_ACCESS_REPRODUCTION'
    assert uid['real_secrets_used'] is False
    packet=r/'evidence/reliability/RSG-02/2026-11-23/enrollment69-clientfix-17ef648e'
    assert not packet.exists();packet.mkdir(parents=True)
    tests=subprocess.run([sys.executable,'-m','unittest','discover','-s',str(h),'-p','test_clientfix*.py','-v'],capture_output=True,timeout=60)
    (packet/'offline-tests.log').write_bytes(tests.stdout+tests.stderr);assert tests.returncode==0
    count=int(re.search(rb'Ran (\d+) tests',tests.stderr)[1]);assert count==27 and b'ResourceWarning' not in tests.stderr
    for args,name in [(['node','--check',str(h/'enrollment69_browser.cjs')],'browser-syntax.log'),(['node',str(h/'enrollment69_browser.cjs')],'browser-inert.log')]:
        p=subprocess.run(args,capture_output=True,timeout=15);(packet/name).write_bytes(p.stdout+p.stderr);assert p.returncode==0
        if name=='browser-inert.log':assert json.loads(p.stdout)['phase']=='inert'
    for name in ('enrollment69_spec.py','enrollment69_run.py','enrollment69_remote.py','enrollment69_browser.cjs'):
        before=(parent/name).read_text();after=(h/name).read_text()
        (h/(name+'.diff')).write_text(''.join(difflib.unified_diff(before.splitlines(True),after.splitlines(True),fromfile='previous/'+name,tofile='corrected/'+name)),encoding='utf-8')
    for name in ('execution.json','open-result.json','failure-readback-result.json','open-dispatch.json','failure-readback-dispatch.json','ssh-1-reserved.json','ssh-2-reserved.json'):shutil.copyfile(oldrun/name,packet/('previous-'+name))
    save(packet/'uid-reproduction.json',uid)
    controls=json.loads((r/'docs/rsg02/wallet-enrollment69-inputs.json').read_text())['controls'].copy()
    for path in sorted(h.iterdir()):
        if path.is_file():controls[path.relative_to(r).as_posix()]=sha(path)
    for name in ('enrollment69_display.py','enrollment69_failure_readback.py','check_enrollment69_client_uid.py','prepare_enrollment69_clientfix.py'):
        controls[(parent/name).relative_to(r).as_posix()]=sha(parent/name)
    inputs={'status':'PREPARED_NOT_AUTHORIZED','source_sha256':runner.spec.SOURCE,'candidate_id':runner.spec.CANDIDATE,'continuation_id':runner.spec.CONTINUATION,'abandonment_id':runner.spec.ABANDONMENT,
      'prior_approval_id':runner.spec.PRIOR,'prior_candidate_id':runner.spec.UNUSED,'closed_preflight_candidate_id':'9402a069-8dda-4b91-991a-a3f910ab6ee0',
      'staging_result_sha256':sha(r/'docs/rsg02/preparation-replacement-staging-result.json'),'controls':controls,
      'failed_readback_sha256':sha(oldrun/'failure-readback-result.json'),'local_uid_reproduction_sha256':sha(runner.BASE/'enrollment69-client-uid-reproduction.json'),
      'limits':{'ssh_sessions':3,'overall_seconds':1800,'maximum_provider_queries':8,'provider_deadline_seconds':20,'maximum_incremental_usd':'0.01','scope_seconds_at_most':900},'offline_tests':count,'provider_creation_authorized':False}
    assert not runner.INPUTS.exists();save(runner.INPUTS,inputs)
    request=f'''# Review: corrected founder wallet enrollment continuation

**Prepared only; no new window or provider call is active.**

## Executed failure and correction

The previous candidate `9402a069-8dda-4b91-991a-a3f910ab6ee0` stopped in server
preflight. Same-session cleanup passed. The subsequent approved readback proved:
schema 69; the original unused preparation still eligible; zero abandonment,
candidate approval, enrollment, creation guard or founder-wallet rows; no public
scope; and paused financial workers. Two of its three SSH slots were consumed.
No Turnkey query or wallet creation occurred, and no customer passkey was requested.
That failed attempt will remain closed; its old control files and markers are preserved.

The read-only PostgreSQL client lacked an explicit Linux user. Its owner-only
credential file is UID 10001, mode 0400. With all capabilities dropped, root cannot
read that file. A network-disabled local test reproduced the denial using dummy
data; UID 10001 succeeded. The separately bounded staging readback also passed
with UID 10001 using the real runtime role, without exposing any secret.
This is a demonstrated permission bug and correction; the earlier coarse phase
marker does not identify the original failing subprocess conclusively.

The corrected client now explicitly uses **10001:10001**, still with all
capabilities dropped. It adds a precise client-preflight phase and fresh checks
that the previous candidate never reached replacement dispatch or a database
approval. Browser startup retains the tested native viewport and tolerates a
loading timeout without bypassing Cloudflare. No Rust/backend/image migration,
database grant or signing policy change is part of this continuation.

## Exact new preparation

- Same founder: founder@getazums.com; owner `{runner.spec.OWNER}`.
- Same Azums workspace `{runner.spec.ORG}` and Turnkey parent `{runner.spec.PARENT}`.
- Candidate `{runner.spec.CANDIDATE}`.
- Replacement approval `{runner.spec.CONTINUATION}`.
- Append-only abandonment `{runner.spec.ABANDONMENT}`.
- Prior preparation remains `{runner.spec.PRIOR}` / `{runner.spec.UNUSED}`.
- Original unknown guard `f1577464-b68b-43c1-abc2-da162d1b7f17` is preserved.

This is a new, expressly reviewed transport/preflight attempt, not a reset of
the failed attempt. The same database-enforced single replacement remains the
limit. If any fresh evidence conflicts, do not invoke the replacement command.

## Bounded authority requested

1. Open one controlled visible Chrome using the same genuine customer profile,
   for at most 30 minutes. Reuse its legitimate session if valid. No password,
   cookie, MFA seed or private key is read/copied; no virtual authenticator or
   QA identity substitutes for the founder. The founder performs native prompts.
2. After exact founder/MFA and foreground checks, use at most **three new pinned
   SSH sessions / 30 minutes overall**: open preparation, freeze public intent,
   cleanup. The unused old slot cannot be combined to exceed this new limit.
   Preserve existing schema-69 image, keys, DB sources and Lovable UI.
3. Before consuming replacement eligibility, verify the exact internal database
   network, actual restricted runtime with the corrected read-only client,
   frontend artifact and a new finite runtime-only watchdog. Watchdog limits:
   256 MiB, 0.25 CPU, 15 minutes, two-second ticks, no provider/operator settings.
   Verify recent real founder/browser metadata through the two-way handoff.
4. Only after every preflight passes, issue one exact-owner scope expiring by the
   earlier watchdog deadline, **at most 15 minutes** from issuance; more than ten
   minutes must remain. Show actual UTC/Lagos expiry before the passkey prompt.
   Invoke the private `continuation-replace-preparation` command **once**, allowing
   up to **eight read-only Turnkey queries / 20 seconds**, expected $0, ceiling
   **US$0.01**. This is the still-unexecuted observation, not permission for a
   second observation after uncertainty. Append abandonment and continuation
   atomically only if the reviewed evidence policy and database guards pass.
   Remove the temporary operator immediately; the API receives no provider key.
5. Temporarily mount only the public manual scope and enable exact-founder native
   enrollment. Transfer dispatch, automatic provisioning, Paystack and the three
   financial/indexer/mailer workers remain closed. Use the Lovable form for one
   customer-owned passkey registration; any PIN stays in Windows. Freeze/export
   its stored **public** intent and exact hash. This export makes no provider calls.
6. On completion, failure or timeout, remove the scope/watchdog and restore the
   ordinary restricted schema-69 API. Two API configuration replacements of at
   most 60 seconds each are permitted. Attempt same-session cleanup on failure;
   any later cleanup must stay within the three-session total. Expiry rejects
   late actions even if transport prevents cleanup. Keep every old record and
   uncertain result. Never automatically resubmit a failed/uncertain operation.

No short window starts merely by approving this document. Require the actual
founder session and visible browser first. If replacement is saved but setup
then fails, hold; this authorizes no further replacement or guard reset.

## Creation remains a separate decision

After registration, show the exact frozen provider body/hash, effective expiry,
customer-only root/quorum and account derivations for separate creation approval.
This scope itself permits **no Turnkey child creation, arming/reserving a creation,
signing, reusable provider permission, private-key export, recovery, funding,
broadcast, transfer, live payment, production change, migration, email or Git push**.

## Evidence and binding

{count} corrected offline checks, including two-way local pipe handoff, UID command
regression, prior-attempt hold, tenant/role/network/expiry and uncertain-response
checks passed. Browser syntax and inert startup passed. These are not genuine
passkey/ownership acceptance. The Linux permission reproduction and actual
read-only staging client success are distinct executed evidence.

[Exact controls](wallet-enrollment69-clientfix-inputs.json), SHA-256
`{sha(runner.INPUTS)}`. Source `{runner.spec.SOURCE}`; image `{runner.spec.IMAGE}`.

RSG-02 requires separate approval because the previous attempt is held with
immutable once markers and the corrected controls/candidate differ from its
reviewed request. No old approval, expiry, counter or failed runner is reset.
'''
    assert not runner.REQUEST.exists();runner.REQUEST.write_text(request,encoding='utf-8',newline='\n')
    for path in (runner.INPUTS,runner.REQUEST):shutil.copyfile(path,packet/path.name)
    for relative,digest in controls.items():
        target=packet/'controls'/relative;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(r/relative,target);assert sha(target)==digest
    result={'status':'PASS_CORRECTED_LOCAL_PREPARATION_NOT_EXECUTED','offline_tests':count,'request_sha256':sha(runner.REQUEST),'inputs_sha256':sha(runner.INPUTS),'previous_ssh_sessions':2,'previous_provider_queries':0,'previous_wallets_created':0,'corrected_ssh_sessions':0,'corrected_provider_queries':0,'rsg02':'IN_PROGRESS','packet':packet.relative_to(r).as_posix(),
      'local_test_harness_corrections':['Unique discovery names prevent parent/child module collision.','Subprocess streams close after joined readers; ResourceWarnings resolved.']}
    save(packet/'manifest.json',result)
    save(packet/'index.json',{p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    result['index_sha256']=sha(packet/'index.json');(packet/'index.sha256').write_text(result['index_sha256']+'  index.json\n',encoding='ascii')
    assert all(sha(packet/n)==v for n,v in json.loads((packet/'index.json').read_text()).items())
    save(r/'docs/rsg02/wallet-enrollment69-clientfix-prepared-result.json',result)
    for p in packet.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    print(json.dumps(result),flush=True)

if __name__=='__main__':main()
