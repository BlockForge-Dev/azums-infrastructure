"""Append-only correction from preserved source, never reset a prior attempt."""
import hashlib,json,pathlib
import enrollment_clientfix_run as runner
import prepare_clock_resume as previous

CONTROL=runner.BASE/'clock-domain-final-control'
BROWSER=runner.BASE/('customer-enrollment-'+runner.spec.CANDIDATE+'-clock-final')
RUN=runner.RUN/'clock-domain-final'

def remote_source():
    raw=(previous.CONTROL/'remote.py').read_text()
    binding=json.loads((previous.CONTROL/'binding.json').read_text())
    assert hashlib.sha256(raw.encode()).hexdigest()==binding['remote_sha256']
    line="    save('preflight-observations.json',{'server_epoch':int(time.time()),'runtime':runtime,'frontend':frontend,'watchdog':watchdog,'proof':proof})"
    assert raw.count(line)==2 and line+'\n'+line in raw
    fixed=raw.replace(line+'\n'+line,line)
    fixed=fixed.replace('clock-domain-resume','clock-domain-final')
    needle='def verify_unused():\n'
    assert fixed.count(needle)==1
    check='''    previous=BASE/('enrollment_'+CANDIDATE)/'clock-domain-resume'
    assert json.loads((previous/'closed.json').read_text())['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    assert not any((previous/n).exists() for n in ('replacement_observation_dispatched_once.json','authorization.json','manual-scope.json','opened.json'))
'''
    fixed=fixed.replace(needle,needle+check)
    assert fixed.count(line)==1
    compile(fixed,'final_append_only_clock_enrollment','exec');return fixed

def browser_source():
    raw=(previous.CONTROL/'browser.cjs').read_text()
    meta=json.loads((previous.CONTROL/'binding.json').read_text());assert hashlib.sha256(raw.encode()).hexdigest()==meta['browser_sha256']
    return raw.replace('-clock-resume','-clock-final').replace('/clock-domain-resume/open-result.json','/clock-domain-final/open-result.json')

def prepare():
    runner.verify();assert not CONTROL.exists() and not RUN.exists() and not BROWSER.exists()
    failed=json.loads((previous.RUN/'remote-held-result.json').read_text())
    assert failed['phase']=='browser_preflight' and failed['failure_type']=='FileExistsError'
    assert failed['cleanup']['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    assert len(list(runner.RUN.glob('ssh-*-reserved.json')))==3
    CONTROL.mkdir();runner.rollout.gate.approved.f.backup.protect_private(CONTROL)
    (CONTROL/'remote.py').write_text(remote_source(),encoding='utf-8',newline='\n')
    (CONTROL/'browser.cjs').write_text(browser_source(),encoding='utf-8',newline='\n')
    record={'status':'STANDING_FOUNDER_DIRECTION_ROUTINE_REPAIR','authority':'Latest founder instruction: continue recommended wallet work without repeated approval requests; retain one unfunded customer wallet, no signing or funds movement.','authorization_kind':'Agent-bounded continuation under standing instruction, not a fabricated new founder reply','candidate_id':runner.spec.CANDIDATE,'max_new_ssh_sessions':1,'overall_seconds':1200,'maximum_provider_queries':8,'provider_deadline_seconds':20,'incremental_usd_ceiling':'0.01','earlier_provider_queries':0,'earlier_guards_or_enrollments_created':0,'provider_creation_authorized':False,'signing_authorized':False,'funds_authorized':False,'all_previous_records_preserved':True,
      'remote_sha256':runner.sha(CONTROL/'remote.py'),'browser_sha256':runner.sha(CONTROL/'browser.cjs'),'original_authorization_sha256':runner.sha(runner.AUTH)}
    runner.save(CONTROL/'binding.json',record)
    verify();print(json.dumps({'status':'PASS_FINAL_APPEND_ONLY_CONTROL_PREPARED','provider_queries':0,'ssh_sessions':0}))

def verify():
    runner.verify();v=json.loads((CONTROL/'binding.json').read_text())
    assert v['candidate_id']==runner.spec.CANDIDATE=='17ef648e-f797-4556-b96f-25e988862b78'
    assert v['original_authorization_sha256']==runner.sha(runner.AUTH)
    assert runner.sha(CONTROL/'remote.py')==v['remote_sha256'] and runner.sha(CONTROL/'browser.cjs')==v['browser_sha256']
    assert (CONTROL/'remote.py').read_text()==remote_source() and (CONTROL/'browser.cjs').read_text()==browser_source()
    return v

if __name__=='__main__':prepare()
