"""Append-only local orchestration repair; preserve all prior control bytes."""
import difflib,hashlib,json,pathlib,subprocess
import enrollment_clientfix_run as runner

CONTROL=runner.BASE/'clock-domain-resume-control'
BROWSER=runner.BASE/('customer-enrollment-'+runner.spec.CANDIDATE+'-clock-resume')
RUN=runner.RUN/'clock-domain-resume'

def remote_source():
    h=runner.HERE
    raw=b'\n'.join((h/n).read_bytes() for n in ('enrollment_clientfix_spec.py','enrollment_clientfix_preflight.py','clock_handoff.py')).decode()
    remote=(h/'enrollment_clientfix_remote.py').read_text()
    # main and finally are controlled by the finite persistent session below.
    remote=remote.split("if __name__=='__main__':",1)[0]
    remote=remote.replace("folder=BASE/('enrollment_'+CANDIDATE);paused()","folder=BASE/('enrollment_'+CANDIDATE)/'clock-domain-resume';paused()")
    remote=remote.replace("BASE/('enrollment_'+CANDIDATE)/'manual-scope.json'","BASE/('enrollment_'+CANDIDATE)/'clock-domain-resume'/'manual-scope.json'")
    raw=raw.replace("'/manual-scope.json'","'/clock-domain-resume/manual-scope.json'")
    marker='def fresh_browser_handoff():'
    start=remote.index(marker);end=remote.index('\ndef close(base):',start)
    replacement='''def fresh_browser_handoff():
    import secrets
    nonce=secrets.token_hex(32);issued=int(time.time());mono=time.monotonic()
    print(json.dumps({'status':'NEED_FRESH_BROWSER_PROOF','candidate_id':CANDIDATE,'nonce':nonce,'server_issued_epoch':issued}),flush=True)
    line=sys.stdin.buffer.readline(65537);assert 0<len(line)<=65536
    original=json.loads(line)
    bound=bind_proof(original,nonce=nonce,issued_epoch=issued,issued_monotonic=mono,now_monotonic=time.monotonic())
    save('clock-domain-proof.json',{'nonce_sha256':hashlib.sha256(nonce.encode()).hexdigest(),'original_local_proof':original,'bound':bound,'elapsed_monotonic_seconds':time.monotonic()-mono})
    return bound
'''
    remote=remote[:start]+replacement+remote[end:]
    checked='    checked=replacement_preflight('
    assert remote.count(checked)==1
    remote=remote.replace(checked,"    save('preflight-observations.json',{'server_epoch':int(time.time()),'runtime':runtime,'frontend':frontend,'watchdog':watchdog,'proof':proof})\n"+checked)
    # Before the repaired attempt, reconcile the canonical failed attempt again.
    needle="def verify_unused():\n"
    extra='''    canonical=BASE/('enrollment_'+CANDIDATE)
    assert json.loads((canonical/'closed.json').read_text())['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    assert not any((canonical/n).exists() for n in ('replacement_observation_dispatched_once.json','authorization.json','manual-scope.json','opened.json'))
'''
    remote=remote.replace(needle,needle+extra)
    observed="    checked=replacement_preflight("
    assert remote.count(observed)==1
    remote=remote.replace(observed,"    save('preflight-observations.json',{'server_epoch':int(time.time()),'runtime':runtime,'frontend':frontend,'watchdog':watchdog,'proof':proof})\n"+observed)
    driver='''
if __name__=='__main__':
    import signal
    def expired(*args):raise TimeoutError('finite enrollment session expired')
    signal.signal(signal.SIGALRM,expired)
    try:
        opened=main();opened['remaining_seconds']=opened['expires_epoch']-int(time.time());print(json.dumps(opened),flush=True)
        assert opened['status']=='PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN'
        signal.alarm(max(1,opened['expires_epoch']-int(time.time())))
        # Next header is freeze or close, sent over this same SSH session.
        next_result=main();print(json.dumps(next_result),flush=True)
        signal.alarm(0)
        if next_result['status']!='PASS_ENROLLMENT_SCOPE_REMOVED':
            deadline=time.monotonic()+120
            print(json.dumps(close(runtime_base)),flush=True)
    except BaseException as error:
        signal.alarm(0);deadline=time.monotonic()+120
        import traceback
        frame=traceback.extract_tb(error.__traceback__)[-1]
        result={'status':'HELD_NO_RETRY','phase':phase,'failure_type':type(error).__name__,'origin_function':frame.name,'origin_line':frame.lineno,'provider_creation_submitted':False}
        import traceback
        frames=traceback.extract_tb(error.__traceback__)
        if frames:result['origin']={'function':frames[-1].name,'line':frames[-1].lineno}
        if isinstance(error,ValueError) and str(error) in ('fresh local preflight observations required','verified schema69 restricted runtime required','exact visible founder MFA session required','fresh single-use server challenge required','local observation is stale or from the future'):
            result['safe_reason']=str(error)
        if private_operator:
            try:stop_owned(private_operator,'rsg02-enrollment69-review');private_operator=None
            except Exception:result['operator_cleanup']='UNCONFIRMED'
        if runtime_base and folder and folder.is_dir() and not (folder/'closed.json').exists():
            try:result['cleanup']=close(runtime_base)
            except Exception:result['cleanup']='UNCONFIRMED_BACKEND_EXPIRY_REMAINS'
        print(json.dumps(result),flush=True);sys.exit(1)
'''
    result=raw+'\n'+remote+'\n'+driver;compile(result,'finite_clock_domain_resume','exec')
    return result

def browser_source():
    old=(runner.HERE/'enrollment_clientfix_browser.cjs').read_text();new=old
    expected="customer-enrollment-"+runner.spec.CANDIDATE+"';"
    assert new.count(expected)==1;new=new.replace(expected,"customer-enrollment-"+runner.spec.CANDIDATE+"-clock-resume';")
    needle="+'/open-result.json'";assert new.count(needle)==1
    new=new.replace(needle,"+'/clock-domain-resume/open-result.json'")
    return old,new

def prepare():
    runner.verify()
    observed=json.loads((runner.RUN/'clock-readback-result.json').read_text())
    assert observed['status']=='PASS_NO_PROVIDER_DISPATCH_OR_ELIGIBILITY_CONSUMPTION'
    assert len(list(runner.RUN.glob('ssh-*-reserved.json')))==2
    assert not CONTROL.exists() and not RUN.exists() and not BROWSER.exists()
    CONTROL.mkdir();runner.rollout.gate.approved.f.backup.protect_private(CONTROL)
    old,browser=browser_source();remote=remote_source()
    (CONTROL/'browser.cjs').write_text(browser,encoding='utf-8',newline='\n')
    (CONTROL/'remote.py').write_text(remote,encoding='utf-8',newline='\n')
    (CONTROL/'browser.diff').write_text(''.join(difflib.unified_diff(old.splitlines(True),browser.splitlines(True))),encoding='utf-8')
    runner.save(CONTROL/'binding.json',{'status':'AUTHORIZED_ROUTINE_CLOCK_DOMAIN_REPAIR_WITHIN_EXISTING_SCOPE','user_instruction':'Continue the recommended bounded wallet flow without repeated approval requests','candidate_id':runner.spec.CANDIDATE,'approval_sha256':runner.sha(runner.AUTH),'browser_sha256':runner.sha(CONTROL/'browser.cjs'),'remote_sha256':runner.sha(CONTROL/'remote.py'),'existing_ssh_slots_consumed':2,'additional_ssh_slots_at_most':1,'provider_reads_remaining_at_most':8,'provider_incremental_usd_ceiling':'0.01','signing_or_money_authorized':False,'prior_markers_preserved':True})
    runner.save(CONTROL/'extra-controls.json',{name:runner.sha(runner.HERE/name) for name in ('prepare_clock_resume.py','clock_handoff.py','clock_flow.py','test_clock_handoff.py')})
    verify()
    print(json.dumps({'status':'PASS_APPEND_ONLY_CLOCK_REPAIR_PREPARED','provider_queries':0,'ssh_sessions':0}))

def verify():
    runner.verify();value=json.loads((CONTROL/'binding.json').read_text())
    for name,digest in json.loads((CONTROL/'extra-controls.json').read_text()).items():
        assert runner.sha(runner.HERE/name)==digest
    assert value['approval_sha256']==runner.sha(runner.AUTH)
    assert runner.sha(CONTROL/'browser.cjs')==value['browser_sha256'] and runner.sha(CONTROL/'remote.py')==value['remote_sha256']
    assert (CONTROL/'remote.py').read_text()==remote_source()
    assert (CONTROL/'browser.cjs').read_text()==browser_source()[1]
    return value

if __name__=='__main__':prepare()
