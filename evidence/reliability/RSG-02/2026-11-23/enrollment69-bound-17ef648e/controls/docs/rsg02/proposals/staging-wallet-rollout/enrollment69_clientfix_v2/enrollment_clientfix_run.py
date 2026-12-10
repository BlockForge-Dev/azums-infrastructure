"""Finite replacement preparation; no provider wallet submission or arming."""
import argparse,datetime,hashlib,json,pathlib,queue,shlex,subprocess,sys,threading,time
sys.path.insert(1,str(pathlib.Path(__file__).resolve().parent.parent))
import replacement_rollout as rollout
import enrollment_clientfix_spec as spec
import wallet_foreground
from recovery_install import LOADER
ROOT=rollout.ROOT;BASE=rollout.BASE;HERE=pathlib.Path(__file__).resolve().parent
AUTH=ROOT/'docs/rsg02/wallet-enrollment69-clientfix-v2-authorization.json'
REQUEST=ROOT/'docs/rsg02/WALLET-ENROLLMENT69-CLIENTFIX-V2-APPROVAL.md'
INPUTS=ROOT/'docs/rsg02/wallet-enrollment69-clientfix-v2-inputs.json'
RUN=BASE/('enrollment-'+spec.CANDIDATE)
BROWSER=BASE/('customer-enrollment-'+spec.CANDIDATE)
sha=rollout.gate.approved.f.sha
save=rollout.gate.approved.f.controller.save

def verify():
    assert pathlib.Path(spec.__file__).resolve().parent==HERE
    assert spec.CANDIDATE=='17ef648e-f797-4556-b96f-25e988862b78'
    assert spec.CONTINUATION=='966e19b6-b420-4176-8bb7-eec2c8409635'
    assert spec.ABANDONMENT=='73791aac-4585-4bf1-bef8-8f2f1e6c891e'
    a=json.loads(AUTH.read_text());assert a['status']=='APPROVED_EXACT_SCHEMA69_REPLACEMENT_PREPARATION_ONLY'
    assert sha(REQUEST)==a['request_sha256'] and sha(INPUTS)==a['inputs_sha256']
    b=json.loads(INPUTS.read_text());assert sha(INPUTS) in REQUEST.read_text()
    assert all(sha(ROOT/n)==v for n,v in b['controls'].items())
    assert b['candidate_id']==spec.CANDIDATE and b['continuation_id']==spec.CONTINUATION
    assert b['abandonment_id']==spec.ABANDONMENT and b['source_sha256']==spec.SOURCE
    installed=json.loads((ROOT/'docs/rsg02/preparation-replacement-staging-result.json').read_text())
    assert sha(ROOT/'docs/rsg02/preparation-replacement-staging-result.json')==b['staging_result_sha256']
    assert installed['status']=='PASS_APPROVED_SCHEMA69_API_UPGRADE' and installed['image_id']==spec.IMAGE
    assert rollout.gate.approved.f.fingerprint(rollout.gate.manifest())==spec.SOURCE
    return a,b

def command(action):
    assert action in ('status','focus','begin','passkey','verify_saved','close','capture')
    assert BROWSER.is_dir()
    key=str(time.time_ns());path=BROWSER/(key+'.command.json');save(path,{'action':action})
    end=time.monotonic()+20
    while time.monotonic()<end:
        result=BROWSER/(key+'.result.json')
        if result.exists():
            value=json.loads(result.read_text());assert value['status']=='complete','browser command held; no automatic retry'
            return value['result']
        time.sleep(.15)
    raise TimeoutError('browser result uncertain; do not repeat passkey or begin')

def browser_proof():
    command('status')
    state=json.loads((BROWSER/'public-state.json').read_text())
    wallet_foreground.FOLDER=BROWSER;foreground=wallet_foreground.measure()
    epoch=lambda value:int(datetime.datetime.fromisoformat(value.replace('Z','+00:00')).timestamp())
    browser={k:state[k] for k in ('owner_id','organization_id','founder_authenticated','mfa_verified','workspace_member','browser_pid')}
    browser['observed_epoch']=epoch(state['observed_utc'])
    foreground['observed_epoch']=epoch(foreground['observed_utc'])
    now=int(time.time())
    assert all(browser[k] is True for k in ('founder_authenticated','mfa_verified','workspace_member'))
    assert browser['owner_id']==spec.OWNER and browser['organization_id']==spec.ORG
    assert foreground['foreground_matches_controlled_chrome'] is True
    assert foreground['controlled_browser_pid']==browser['browser_pid']
    assert 0<=now-browser['observed_epoch']<=10 and 0<=now-foreground['observed_epoch']<=5
    return {'browser':browser,'foreground':foreground}

def reserve(action,a):
    execution=json.loads((RUN/'execution.json').read_text())
    assert time.time()<execution['deadline_epoch'],'preparation allowance expired'
    used=len(list(RUN.glob('ssh-*-reserved.json')));assert used<3
    value={'slot':used+1,'action':action,'approval_reference':a['approval_reference'],'maximum_provider_queries':8 if action=='open' else 0,'state':'RESERVED_ONCE_NO_RETRY'}
    save(RUN/('ssh-'+str(used+1)+'-reserved.json'),value)
    save(RUN/(action+'-dispatch.json'),value)
    return execution

def remote_program():
    raw=b'\n'.join((HERE/n).read_bytes() for n in ('enrollment_clientfix_spec.py','enrollment_clientfix_preflight.py','enrollment_clientfix_remote.py'))
    compile(raw,'exact_enrollment69_preparation','exec');return raw

def execute(action,a):
    if action=='open':
        browser_proof();assert not RUN.exists();RUN.mkdir();rollout.gate.approved.f.backup.protect_private(RUN)
        save(RUN/'execution.json',{'started_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'deadline_epoch':int(time.time())+1800,'approval_reference':a['approval_reference']})
    execution=reserve(action,a)
    if action=='freeze':assert json.loads((RUN/'open-result.json').read_text())['status']=='PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN'
    raw=remote_program()
    header={'action':action,'candidate_id':spec.CANDIDATE,'founder_approval_sha256':a['request_sha256'],'rollout_operation':'preparation69_63a3f4543eab448d81c3c0bf94f64485','foundation_operation':'foundation_continuation_9d4e66ebd0cd'}
    output=queue.Queue(maxsize=8);errors=[];stderr_hash=hashlib.sha256()
    process=subprocess.Popen(rollout.gate.approved.f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    def reader():
        try:
            while True:
                line=process.stdout.readline(100001)
                if not line:break
                if len(line)>100000:raise ValueError('unexpected output size')
                output.put(json.loads(line),timeout=1)
        except BaseException as error:errors.append(type(error).__name__)
        finally:
            try:output.put(None,timeout=1)
            except queue.Full:errors.append('bounded_output_queue_full')
    def err_reader():
        for block in iter(lambda:process.stderr.read(4096),b''):stderr_hash.update(block)
    t=threading.Thread(target=reader,daemon=True);e=threading.Thread(target=err_reader,daemon=True)
    t.start();e.start();result={'status':'HELD_NO_RETRY','action':action,'provider_creation_submitted':False}
    end=min(time.monotonic()+180,time.monotonic()+execution['deadline_epoch']-time.time())
    proof_sent=False
    try:
        process.stdin.write(raw.hex().encode()+b'\n'+json.dumps(header).encode()+b'\n');process.stdin.flush()
        while True:
            message=output.get(timeout=max(.01,end-time.monotonic()))
            if message is None:break
            if message.get('status')=='NEED_FRESH_BROWSER_PROOF':
                assert action=='open' and not proof_sent;proof=browser_proof();proof_sent=True
                process.stdin.write(json.dumps(proof).encode()+b'\n');process.stdin.flush();process.stdin.close()
            else:
                assert result['status']=='HELD_NO_RETRY';result=message
        process.wait(timeout=max(.01,end-time.monotonic()));assert not errors
        result['exit_code']=process.returncode
        assert process.returncode==0
    except BaseException as error:
        observed=result
        result={'status':'HELD_NO_RETRY','action':action,'failure_type':type(error).__name__,'provider_creation_submitted':False,'remote_observation':observed}
        if process.poll() is None:process.kill();process.wait(timeout=5)
    finally:
        if process.stdin and not process.stdin.closed:process.stdin.close()
        t.join(timeout=2);e.join(timeout=2)
        process.stdout.close();process.stderr.close()
        result['stderr_sha256']=stderr_hash.hexdigest();save(RUN/(action+'-result.json'),result)
    print(json.dumps({k:v for k,v in result.items() if k!='plan'}),flush=True)
    if action=='freeze' and result['status']=='PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED':save(RUN/'frozen-plan.json',result['plan'])
    assert result['status'].startswith('PASS_'),'held; inspect and use only the separately bounded cleanup'

def main(action='scope'):
    if action=='scope':
        print(json.dumps({'status':'SEPARATE_EXACT_REPLACEMENT_PREPARATION_APPROVAL_REQUIRED','provider_requests':0,'wallet_creation_authorized':False,'candidate_id':spec.CANDIDATE}));return
    a,b=verify()
    if action=='browser-open':
        assert not BROWSER.exists()
        subprocess.run(['node',str(HERE/'enrollment_clientfix_browser.cjs'),'--open'],check=True);return
    if action in ('status','focus','begin','passkey','verify_saved','capture','browser-close'):
        if action in ('begin','passkey'):browser_proof()
        print(json.dumps(command('close' if action=='browser-close' else action)));return
    assert action in ('open','freeze','close');execute(action,a)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('action',nargs='?',default='scope',choices=['scope','browser-open','browser-close','status','focus','begin','passkey','verify_saved','capture','open','freeze','close']);main(p.parse_args().action)
