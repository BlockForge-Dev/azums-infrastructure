"""One remaining SSH connection: nonce handoff, registration wait, freeze, cleanup."""
import argparse,datetime,hashlib,json,pathlib,queue,re,shlex,subprocess,threading,time
import final_clock_control as repair
from recovery_install import LOADER
r=repair.runner
BUDGET=r.BASE/'final-enrollment-one-session-budget'

def header(action,a):
    assert action in ('open','freeze','close')
    return {'action':action,'candidate_id':r.spec.CANDIDATE,'founder_approval_sha256':a['request_sha256'],'rollout_operation':r.spec.ROLLOUT,'foundation_operation':'foundation_continuation_9d4e66ebd0cd'}

def send_command(action):
    repair.verify();assert action in ('freeze','close') and repair.RUN.is_dir()
    r.save(repair.RUN/(action+'-command-once.json'),{'action':action,'at_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()})
    r.save(repair.RUN/(str(time.time_ns())+'.command.json'),{'action':action})
    print(json.dumps({'status':'QUEUED_ON_EXISTING_SESSION','action':action,'additional_ssh_sessions':0}))

def serve():
    repair.verify();a,b=r.verify();r.BROWSER=repair.BROWSER
    r.command('focus');r.browser_proof()
    assert not BUDGET.exists(),'one-session budget already initialized; no retry'
    BUDGET.mkdir();r.rollout.gate.approved.f.backup.protect_private(BUDGET)
    execution={'started_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'deadline_epoch':int(time.time())+1200,'max_ssh_sessions':1,'authority':'standing founder direction to continue routine bounded wallet work without repeated approvals'}
    r.save(BUDGET/'execution.json',execution)
    assert execution['deadline_epoch']-time.time()>1080,'insufficient approved time for scope plus cleanup'
    assert not repair.RUN.exists();repair.RUN.mkdir();r.rollout.gate.approved.f.backup.protect_private(repair.RUN)
    assert not list(BUDGET.glob('ssh-*-reserved.json'))
    r.save(BUDGET/'ssh-1-reserved.json',{'state':'RESERVED_ONCE_NO_RETRY','action':'final-clock-domain-enrollment','maximum_provider_queries':8,'maximum_incremental_usd':'0.01','provider_creation_authorized':False})
    assert len(list(BUDGET.glob('ssh-*-reserved.json')))==1
    r.save(repair.RUN/'execution.json',{'authorization_deadline_epoch':execution['deadline_epoch'],'uses_single_append_only_continuation_slot':True,'provider_queries_at_most':8})
    process=subprocess.Popen(r.rollout.gate.approved.f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    events=queue.Queue(maxsize=20);errors=[];stderr=hashlib.sha256()
    def read():
        try:
            while True:
                line=process.stdout.readline(100001)
                if not line:break
                assert len(line)<=100000
                events.put(json.loads(line),timeout=1)
        except BaseException as e:errors.append(type(e).__name__)
        finally:
            try:events.put(None,timeout=1)
            except queue.Full:errors.append('output_overflow')
    def readerr():
        for block in iter(lambda:process.stderr.read(4096),b''):stderr.update(block)
    t=threading.Thread(target=read,daemon=True);e=threading.Thread(target=readerr,daemon=True);t.start();e.start()
    def write(value):process.stdin.write(json.dumps(value).encode()+b'\n');process.stdin.flush()
    received=[];proof_sent=False;next_sent=False;scope_end=None;closed=False
    r.save(repair.RUN/'serve-started.json',{'pid':process.pid,'candidate_id':r.spec.CANDIDATE})
    try:
        process.stdin.write((repair.CONTROL/'remote.py').read_bytes().hex().encode()+b'\n');write(header('open',a))
        while time.time()<execution['deadline_epoch']:
            try:event=events.get(timeout=.2)
            except queue.Empty:event='PENDING'
            if event is None:break
            if event!='PENDING':
                status=event.get('status');received.append(status)
                if status=='NEED_FRESH_BROWSER_PROOF':
                    assert not proof_sent and event['candidate_id']==r.spec.CANDIDATE and re.fullmatch('[a-f0-9]{64}',event['nonce'])
                    proof=r.browser_proof();proof.update(nonce=event['nonce'],candidate_id=r.spec.CANDIDATE,local_verified_epoch=int(time.time()))
                    proof_sent=True;write(proof)
                elif status=='PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN':
                    r.save(repair.RUN/'open-result.json',event)
                    scope_end=time.monotonic()+event['remaining_seconds']-20
                    print(json.dumps(event),flush=True)
                elif status=='PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED':
                    r.save(repair.RUN/'freeze-result.json',event);r.save(repair.RUN/'frozen-plan.json',event['plan'])
                    print(json.dumps({k:v for k,v in event.items() if k!='plan'}),flush=True)
                elif status=='PASS_ENROLLMENT_SCOPE_REMOVED':
                    r.save(repair.RUN/'close-result.json',event);closed=True;print(json.dumps(event),flush=True)
                else:
                    r.save(repair.RUN/'remote-held-result.json',event);print(json.dumps(event),flush=True)
            if scope_end is not None and not next_sent:
                files=sorted(repair.RUN.glob('*.command.json'))
                if files:
                    command=json.loads(files[0].read_text());assert command['action'] in ('freeze','close')
                    next_sent=True;write(header(command['action'],a))
                elif time.monotonic()>=scope_end:
                    next_sent=True;write(header('close',a))
        if process.poll() is None:
            if not process.stdin.closed:process.stdin.close()
            process.wait(timeout=120)
        else:process.wait(timeout=1)
        assert not errors and process.returncode==0 and closed
    finally:
        if process.poll() is None:process.kill();process.wait(timeout=5)
        if not process.stdin.closed:process.stdin.close()
        t.join(timeout=2);e.join(timeout=2);process.stdout.close();process.stderr.close()
        result={'status':'PASS_FINITE_ENROLLMENT_SESSION_CLOSED' if closed and process.returncode==0 else 'HELD_NO_RETRY','exit_code':process.returncode,'statuses':received,'stderr_sha256':stderr.hexdigest(),'new_ssh_sessions':1,'closed':closed,'provider_creation_submitted':False}
        r.save(repair.RUN/'session-result.json',result);print(json.dumps(result),flush=True)

def main(action):
    if action=='scope':print(json.dumps({'status':'INERT','additional_ssh_sessions_at_most':1}));return
    repair.verify();r.BROWSER=repair.BROWSER
    if action=='browser-open':
        assert not repair.BROWSER.exists();subprocess.run(['node',str(repair.CONTROL/'browser.cjs'),'--open'],check=True);return
    if action=='serve':serve();return
    if action in ('freeze','close'):send_command(action);return
    assert action in ('status','focus','capture','begin','passkey','verify_saved')
    if action in ('begin','passkey'):r.browser_proof()
    print(json.dumps(r.command(action)),flush=True)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('action',nargs='?',default='scope',choices=['scope','browser-open','serve','status','focus','capture','begin','passkey','verify_saved','freeze','close']);main(p.parse_args().action)
