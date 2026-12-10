"""Approved one-wallet coordinator. No synthetic passkeys or automatic retry.

Waits for human readiness with no active provider window. Runs the tested Rust
operator once, then waits for the real Turnkey and customer passkey interactions.
"""
import datetime
import hashlib
import json
import pathlib
import subprocess
import sys
import time
import local

CASE=local.CASE
PROVIDER=CASE/'provider-browser-workflow'
SCRIPT=pathlib.Path(__file__).with_name('local.py')
FLAGS=['--preparation',str(local.ORDINAL),'--transport-run',str(local.TRANSPORT_RUN)]
CHILDREN=[]
STATE={'status':'PREPARED_WAITING_FOR_HUMAN_READINESS','window_issued':False,'creation_submitted':False,'ownership_verified':False}


def read(path):
    from ipc_read import read_json
    return read_json(path)


def save_new(path,value):
    with path.open('x',encoding='utf-8') as output:json.dump(value,output,indent=2)


def progress(status,**facts):
    STATE.update(status=status,observed_utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),**facts)
    path=CASE/'workflow-state.json';temp=CASE/'workflow-state.next'
    temp.write_text(json.dumps(STATE,indent=2),encoding='utf-8');temp.replace(path)
    print(json.dumps({'status':status,**facts}),flush=True)


def wait_file(path,seconds=90):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if path.exists():return read(path)
        time.sleep(.2)
    raise TimeoutError('Bounded step did not finish; no automatic retry')


def inbox(folder,action,seconds=45,**fields):
    stem=str(time.time_ns())
    save_new(folder/(stem+'.command.json'),{'action':action,**fields})
    value=wait_file(folder/(stem+'.result.json'),seconds)
    if value['status']!='complete':raise ValueError('Device/customer step held; inspect without retry')
    return value['result']


def operator(action,seconds=90,**fields):
    save_new(CASE/(str(time.time_ns())+'.command.json'),{'action':action,**fields})
    result=wait_file(CASE/(action+'-result.json'),seconds)
    if result['status']!='complete':raise ValueError('Private operator held')
    return result['result']


def queue_relay_once():
    # Persist uncertainty before IPC can allow the external effect. Never leave
    # a false "not submitted" claim after a lost process/transport response.
    progress('AWAITING_ORIGINAL_SUBMISSION_RESULT',creation_submitted=None,submission_state='possibly_submitted')
    save_new(CASE/(str(time.time_ns())+'.command.json'),{'action':'relay'})


def child(args,log):
    output=log.open('xb');process=subprocess.Popen(args,stdout=output,stderr=subprocess.STDOUT)
    CHILDREN.append((process,output));return process


def ensure_customer():
    # Reuse a still-authenticated genuine customer browser, never copy cookies.
    prior=local.ROOT/'.local/rsg02/20261121T222247Z-5e023960/unused-native-preparation-local/customer-workflow'
    candidates=[prior,*sorted(local.BASE.glob('customer-workflow-[123]-[123]'))]
    live=[p for p in candidates if (p/'public-state.json').exists() and read(p/'public-state.json').get('phase')=='customer_wallet_open']
    if live:
        folder=live[0]
    else:
        folder=local.BASE/('customer-workflow-'+str(local.ORDINAL)+'-'+str(local.TRANSPORT_RUN))
        assert not folder.exists(),'Preserve earlier customer browser'
        source=(local.ROOT/'.local/rsg02/20261121T222247Z-5e023960/native-stamp-completion-local/native72-customer-2.cjs').read_text(encoding='utf-8')
        anchor="const folder=BASE+'/customer-connection-2';";assert source.count(anchor)==1
        target=folder.with_suffix('.cjs')
        source=source.replace('const lifetime=setTimeout(()=>context.close(),60*60*1000);','const lifetime=setTimeout(()=>context.close(),3*60*60*1000);')
        target.write_text(source.replace(anchor,'const folder='+__import__('json').dumps(str(folder).replace('\\','/'))+';'),encoding='utf-8')
        child(['node',str(target),'--open'],CASE/'customer-workflow.log')
        wait_file(folder/'public-state.json',90)
    end=time.monotonic()+900
    while time.monotonic()<end:
        value=inbox(folder,'status')
        if value.get('founder_authenticated') and value.get('mfa_verified') and value.get('workspace_member'):
            assert value['owner_id']==local.read(CASE/'server-config.json').get('owner_id','163af4f1-ed18-4aad-ba8f-a791e2464c2e')
            assert value['organization_id']=='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
            return folder
        inbox(PROVIDER,'notice',phase='login');inbox(folder,'focus');time.sleep(5)
    raise TimeoutError('Genuine founder sign-in remains required; no window issued')


def main():
    acceptance=read(CASE/'coordinator-local-acceptance.json')
    from acceptance import validate
    validate(acceptance)
    save_new(CASE/'workflow-once.json',{'approved_decision_sha256':local.sha(local.ROOT/'docs/rsg02/bounded-setup-execution-decision.json'),
                                      'creation_limit':1,'source_sha256':local.rollout.SOURCE,'automatic_creation_retry':False,
                                      'operator_source_sha256':local.sha(pathlib.Path(__file__).with_name('remote.py'))})
    from check_cleanup_process import main as check_cleanup_process
    checked=check_cleanup_process()
    save_new(CASE/'cleanup-preflight.json',checked)
    progress('WAITING_FOR_REAL_DEVICE_READINESS')
    while True:
        state=read(PROVIDER/'state.json')
        if state.get('user_device_ready'):
            assert time.time()*1000-state['device_ready_epoch_ms']<300000, 'Fresh human readiness required'
            break
        # A real reply in chat may also be recorded by the primary agent.
        if (CASE/'readiness-chat-response.json').exists():
            response=read(CASE/'readiness-chat-response.json');assert response['actual_user_response'] and time.time()-response['observed_epoch']<300
            break
        if state['phase']=='closed':raise ValueError('Device view closed before readiness; no window issued')
        time.sleep(.5)
    inbox(PROVIDER,'notice',phase='checking');progress('CHECKING_FOUNDER_SESSION_NO_WINDOW')
    customer=ensure_customer()
    validate(acceptance)
    child([sys.executable,str(SCRIPT),*FLAGS,'serve'],CASE/'private-operator.log')
    preflight=wait_file(CASE/'preflight-result.json',90)
    assert preflight['status']=='complete' and preflight['result']['window_started'] is False
    offset=preflight['result']['server_epoch']-time.time()
    assert abs(offset)<=30, 'Clock preflight failed before issuing authority'
    save_new(CASE/'clock-preflight.json',{'offset_seconds':offset,'maximum_absolute_offset':30,'authority_issued':False})
    progress('FRESH_PROVIDER_RECONCILIATION_AND_WINDOW_PREPARATION',window_issued=None)
    prepared=operator('prepare')
    assert prepared['window_id']==local.W and prepared['creation_submitted'] is False
    progress('SERVER_WINDOW_PREPARED_CHECKING_FROZEN_REVIEW',window_issued=True,creation_submitted=False)
    try:
        result=subprocess.run([sys.executable,str(SCRIPT),*FLAGS,'activate-review'],capture_output=True,timeout=45)
    except subprocess.TimeoutExpired as error:
        with (CASE/'activate-review.private.stderr').open('xb') as log:log.write(error.stderr or b'')
        raise
    with (CASE/'activate-review.private.stderr').open('xb') as log:log.write(result.stderr)
    assert result.returncode==0, 'Exact frozen native review must pass; inspect retained private diagnostic'
    review=read(CASE/'active-review.json');progress('WINDOW_ISSUED_WAITING_NATIVE_APPROVAL',window_issued=True,expires_epoch=review['expires_epoch'])
    child([sys.executable,str(SCRIPT),*FLAGS,'cleanup'],CASE/'envelope-cleanup.log')
    wait_file(CASE/'cleanup-heartbeat.json',10)
    inbox(PROVIDER,'arm');inbox(PROVIDER,'notice',phase='approve');inbox(PROVIDER,'focus')
    while time.time()<review['expires_epoch']-365:
        phase=inbox(PROVIDER,'status')['phase']
        if phase=='ENCRYPTED_ONE_WORKSPACE_APPROVAL_READY':break
        if 'FAILED' in phase or 'REJECTED' in phase:raise ValueError('Native approval did not complete; no creation retry')
        time.sleep(1)
    else:raise TimeoutError('Native device approval did not arrive within dispatch margin')
    inbox(PROVIDER,'capture')
    queue_relay_once()
    submit=wait_file(CASE/'submit-result.json',90)['result']
    assert submit['provider_submissions']==1 and submit['wallet_accepted'] is False
    STATE.update(creation_submitted=True,submission_state='reported_submitted')
    activity=submit.get('provider_activity')
    assert activity and 200<=submit['http_status']<300, 'Original submission requires reconciliation; no retry'
    progress('VERIFYING_ACTUAL_PROVIDER_RESULT',creation_submitted=True,provider_activity=activity)
    resolution=operator('reconcile',activity_id=activity)
    assert all(resolution.get(k) is True for k in ['customer_root_verified','exactly_one_child_added','delegated_policies_absent'])
    operator('connect-reader')
    connected=inbox(customer,'connect-original',seconds=90);assert connected['connected'] and connected['connected_wallet_accounts']==2
    inbox(customer,'prepare-ownership');inbox(PROVIDER,'notice',phase='ownership');inbox(customer,'focus')
    progress('WAITING_FOR_CUSTOMER_SAVED_PASSKEY_PROOF')
    end=time.monotonic()+900
    while time.monotonic()<end:
        wallets=inbox(customer,'wallets')
        if wallets['ownership_verified']:break
        time.sleep(2)
    else:raise TimeoutError('Creation retained; genuine customer possession proof still required')
    accepted=operator('finish');assert accepted['status']=='PASS_FIRST_CUSTOMER_WALLET_CREATED_CONNECTED_AND_OWNERSHIP_VERIFIED'
    save_new(CASE/'workflow-accepted.json',accepted)
    inbox(PROVIDER,'notice',phase='accepted')
    progress('PASS_GENUINE_WALLET_CREATION_AND_OWNERSHIP',ownership_verified=True,accounts=2,funds_moved=False)


if __name__=='__main__':
    try:main()
    except Exception as error:
        progress('HELD_INSPECT_ORIGINAL_RESULT_NO_RETRY',error_type=type(error).__name__)
        try:inbox(PROVIDER,'notice',phase='held')
        except Exception:pass
        if (CASE/'prepare-result.json').exists() and not (CASE/'close-result.json').exists():
            try:operator('close',seconds=30)
            except Exception:pass
        raise
