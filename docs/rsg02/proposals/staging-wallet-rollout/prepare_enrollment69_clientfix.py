"""Prepare an isolated client-UID correction; never execute external actions."""
import difflib,json,pathlib
import enrollment69_run as previous
import enrollment69_display as display

NEW='17ef648e-f797-4556-b96f-25e988862b78'
APPROVAL='966e19b6-b420-4176-8bb7-eec2c8409635'
ABANDONMENT='73791aac-4585-4bf1-bef8-8f2f1e6c891e'

def main():
    previous.verify()
    proof=json.loads((previous.RUN/'failure-readback-result.json').read_text())
    assert proof['status']=='PASS_FAILED_PREFLIGHT_RECONCILED_NO_REPLACEMENT_DISPATCH'
    assert proof['result']['metadata']['prior_unused'] and proof['result']['metadata']['replacement_rows']==0
    target=previous.HERE/'enrollment69_clientfix';assert not target.exists();target.mkdir()
    files={}
    for name in ['enrollment69_spec.py','enrollment69_run.py','enrollment69_remote.py','test_enrollment69.py','enrollment_preflight_v2.py','test_enrollment_preflight_v2.py']:
        files[name]=(previous.HERE/name).read_text()
    files['enrollment69_browser.cjs']=display.adapted()[1]
    changes={previous.spec.CANDIDATE:NEW,previous.spec.CONTINUATION:APPROVAL,previous.spec.ABANDONMENT:ABANDONMENT,
       'wallet-enrollment69-authorization.json':'wallet-enrollment69-clientfix-authorization.json',
       'WALLET-ENROLLMENT69-APPROVAL.md':'WALLET-ENROLLMENT69-CLIENTFIX-APPROVAL.md',
       'wallet-enrollment69-inputs.json':'wallet-enrollment69-clientfix-inputs.json'}
    for name,raw in files.items():
        original=raw
        for a,b in changes.items():raw=raw.replace(a,b)
        if name=='enrollment69_run.py':
            needle='import replacement_rollout as rollout';assert raw.count(needle)==1
            raw=raw.replace(needle,"sys.path.insert(1,str(pathlib.Path(__file__).resolve().parent.parent))\n"+needle)
            needle='HERE=rollout.HERE';assert raw.count(needle)==1
            raw=raw.replace(needle,'HERE=pathlib.Path(__file__).resolve().parent')
        if name=='enrollment69_browser.cjs':
            raw=raw.replace(NEW+'-visible-v2',NEW)
            raw=raw.replace('founder_unfunded_9402a069','founder_unfunded_17ef648e')
        if name=='enrollment69_remote.py':
            needle="'--label','azums.test=rsg02-enrollment69-runtime-read','--network'";assert raw.count(needle)==1
            raw=raw.replace(needle,"'--label','azums.test=rsg02-enrollment69-runtime-read','--user','10001:10001','--network'")
            needle='    runtime=runtime_metadata(common,backend)';assert raw.count(needle)==1
            raw=raw.replace(needle,"    mark('runtime_readonly_client_preflight')\n"+needle)
            needle='def verify_unused():\n';assert raw.count(needle)==1
            extra='''    failed=BASE/'enrollment_9402a069-8dda-4b91-991a-a3f910ab6ee0'
    assert json.loads((failed/'closed.json').read_text())['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    assert not any((failed/n).exists() for n in ('replacement_observation_dispatched_once.json','authorization.json','manual-scope.json','opened.json'))
    assert sql("SELECT (SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id='9402a069-8dda-4b91-991a-a3f910ab6ee0')+(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='9402a069-8dda-4b91-991a-a3f910ab6ee0')+(SELECT count(*) FROM turnkey_continuation_approvals WHERE candidate_id='9402a069-8dda-4b91-991a-a3f910ab6ee0');")=='0'
'''
            raw=raw.replace(needle,needle+extra)
        if name.endswith('.py'):compile(raw,name,'exec')
        (target/name).write_text(raw,encoding='utf-8',newline='\n')
        (target/(name+'.diff')).write_text(''.join(difflib.unified_diff(original.splitlines(True),raw.splitlines(True),fromfile='previous-preparation/'+name,tofile='client-uid-correction/'+name)),encoding='utf-8')
    previous.save(target/'preparation.json',{'status':'PREPARED_NOT_AUTHORIZED','candidate_id':NEW,'continuation_id':APPROVAL,'abandonment_id':ABANDONMENT,'old_attempt_preserved':True,'prior_preparation_still_unused':True,'provider_queries':0,'ssh_sessions':0,'wallets_created':0,'database_or_financial_source_changed':False})
    print(json.dumps({'status':'PASS_ISOLATED_CLIENT_UID_CORRECTION_PREPARED','folder':str(target),'provider_queries':0}),flush=True)

if __name__=='__main__':main()
