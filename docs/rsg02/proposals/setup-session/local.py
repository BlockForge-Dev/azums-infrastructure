"""Private finite session controller; default scope mode is inert."""
import argparse
import base64
import datetime
import hashlib
import importlib.util
import json
import pathlib
import queue
import secrets
import shlex
import subprocess
import sys
import threading
import time

ROOT=pathlib.Path(__file__).resolve().parents[4]
HERE=ROOT/'docs/rsg02/proposals/staging-wallet-rollout'
sys.path.insert(0,str(HERE))
import rollout
SCOPE=json.loads((pathlib.Path(__file__).parent/'scope.json').read_text())
ORDINAL=int(sys.argv[sys.argv.index('--preparation')+1]) if '--preparation' in sys.argv else 1
TRANSPORT_RUN=int(sys.argv[sys.argv.index('--transport-run')+1]) if '--transport-run' in sys.argv else 1
assert 1<=ORDINAL<=3 and 1<=TRANSPORT_RUN<=3
PLAN=SCOPE['preparations'][ORDINAL-1]
from capsule_binding import capsule
from detached_transport import dpapi
from recovery_install import LOADER

W=PLAN['window_id']
BASE=rollout.BASE
CONTINUE_UNARMED='--continue-unarmed' in sys.argv
CASE=BASE/('native-create-'+W+'-transport-'+str(TRANSPORT_RUN))
assert capsule.BASE==BASE and pathlib.Path(capsule.__file__).resolve()==pathlib.Path(__file__).with_name('native_create_capsule.py').resolve()



def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_text())


def save(path,value):
    with path.open('x',encoding='utf-8') as output:
        json.dump(value,output,indent=2)
        output.flush();__import__('os').fsync(output.fileno())


def validate_unarmed_previous(prior):
    assert type(read(prior/'session-result.json')['exit_code']) is int
    result=read(prior/'preflight-result.json')
    assert result['status']=='complete' and result['result']['window_started'] is False and result['result']['provider_reads']==0
    assert not any((prior/name).exists() for name in ['prepare-result.json','active-review.json','relay-once.json','creation-capsule.json'])
    assert not list(prior.glob('*.command.json')) and not list(prior.glob('*.processing'))


def private_ssh_args():
    args=rollout.previous.release.helper.controller.ssh_args()
    assert 'StrictHostKeyChecking=yes' in args and 'ForwardAgent=no' in args
    # Keep the transport alive during the human's native device interaction.
    # This does not renew any server window or permit a reconnect/resubmission.
    return args[:-1]+['-o','ServerAliveInterval=15','-o','ServerAliveCountMax=2']+args[-1:]


def prepare():
    if TRANSPORT_RUN>1:
        previous=BASE/('native-create-'+W+'-transport-'+str(TRANSPORT_RUN-1))
        result=read(previous/'session-result.json')
        assert type(result['exit_code']) is int,'Preserved prior transport result required'
        assert not any((previous/name).exists() for name in ['prepare-result.json','active-review.json','relay-once.json','creation-capsule.json']),'Only conclusively unarmed transport may resume'
        assert not list(previous.glob('*.command.json')) and not list(previous.glob('*.processing')),'No queued or uncertain operator action may be replayed'
    from cryptography.hazmat.primitives.asymmetric import rsa
    from cryptography.hazmat.primitives.serialization import Encoding,PrivateFormat,NoEncryption,load_der_private_key
    if CONTINUE_UNARMED:validate_unarmed_previous(BASE/('native-create-'+W))
    partial=CASE.exists()
    if partial:
        assert CONTINUE_UNARMED and {p.name for p in CASE.iterdir()}=={'temporary-creation-envelope-key.dpapi','unarmed-card.json'}, 'Preserve previous prepared or attempted native execution'
    else:
        CASE.mkdir();rollout.previous.release.helper.backup.protect_private(CASE)
    decision=read(ROOT/'docs/rsg02/bounded-setup-execution-decision.json')
    assert decision['status']=='APPROVED_EXACT_BOUNDED_WALLET_SETUP_EXECUTION' and decision['one_unfunded_creation_limit']==1 and not decision['funds_authorized']
    rollout.validate_decision(decision)
    assert int(datetime.datetime.fromisoformat(decision['observed_utc']).timestamp())+3600>int(time.time())+360,'Approved execution expired; no authority issued'
    installed=read(BASE/'staging-schema74-rollout/install-result.json')
    assert installed['status']=='PASS_APPROVED_SCHEMA74_API_UPGRADE'
    roots=read(ROOT/'.local/launch/provider-acceptance-private/turnkey-root-public-credentials.json')
    assert roots['organization_id']=='60d45888-5f74-48f4-bfcf-104c6ff09050' and len(roots['credential_ids'])==1
    key=load_der_private_key(dpapi((CASE/'temporary-creation-envelope-key.dpapi').read_bytes(),False),password=None) if partial else rsa.generate_private_key(public_exponent=65537,key_size=2048)
    numbers=key.public_key().public_numbers()
    b64=lambda raw:base64.urlsafe_b64encode(raw).rstrip(b'=').decode()
    public={'kty':'RSA','n':b64(numbers.n.to_bytes(256,'big')),'e':b64(numbers.e.to_bytes(3,'big')),'alg':'RSA-OAEP-256','ext':True}
    if partial:
        unarmed=read(CASE/'unarmed-card.json')
        assert unarmed['public_key']==public and unarmed['window_id']==W and unarmed['credentials']==roots['credential_ids'] and unarmed['activation_pending'] is True
        save(CASE/'local-partial-preparation-recovered.json',{'provider_calls':0,'window_issued':False,'temporary_key_and_public_card_retained':True})
    else:
        protected=dpapi(key.private_bytes(Encoding.DER,PrivateFormat.PKCS8,NoEncryption()),True)
        with (CASE/'temporary-creation-envelope-key.dpapi').open('xb') as output:output.write(protected)
        unarmed={'activation_pending':True,'nonce':secrets.token_hex(16),'window_id':W,'parent':roots['organization_id'],
                 'attempt_id':'314db30e-3943-47f9-9409-8db7f479451b','credentials':roots['credential_ids'],'public_key':public}
        save(CASE/'unarmed-card.json',unarmed)
    config={'source_sha256':rollout.SOURCE,'policy_sha256':'028af872183c371c4b075d86a89b34178d5a1bf3944a36237e93a7dab776f1dc',
            'window_id':W,'disposition_id':PLAN['disposition_id'],
            'image_id':installed['result']['image_id'],'rollout_operation':read(BASE/'staging-schema74-rollout/execution.json')['operation'],
            'founder_decision_sha256':sha(ROOT/'docs/rsg02/bounded-setup-execution-decision.json'),
            'root_credential_sha256':hashlib.sha256(roots['credential_ids'][0].encode()).hexdigest(),
            'transport_evidence_sha256':sha(ROOT/'docs/rsg02/native-stamp-transport-result.json')}
    config.update(setup_session_id=SCOPE['session_id'],preparation_ordinal=ORDINAL,transport_run=TRANSPORT_RUN,unarmed_preflight_continuation=TRANSPORT_RUN>1,execution_expires_epoch=int(datetime.datetime.fromisoformat(decision['observed_utc']).timestamp())+3600)
    config['libraries']={}
    if CONTINUE_UNARMED:
        config['unarmed_preflight_continuation']=True
    for name,filename in [('operator','operator_command.py'),('reader','finalization_wallet_reader.py'),('service','service_spec.py')]:
        raw=((pathlib.Path(__file__).parent if name in ['operator','service'] else HERE)/filename).read_bytes();config['libraries'][name]={'hex':raw.hex(),'sha256':hashlib.sha256(raw).hexdigest()}
    save(CASE/'server-config.json',config)
    # AST-equivalent single-line expression prevents UIA multiline truncation.
    producer=r"""import fs from'node:fs';import{pathToFileURL}from'node:url';import{createRequire}from'node:module';const require=createRequire(import.meta.url);const acorn=require(process.argv[2]);const{installDetachedNativeCreate}=await import(pathToFileURL(process.argv[1]));const review=JSON.parse(fs.readFileSync(process.argv[3],'utf8'));const original='('+installDetachedNativeCreate.toString()+')('+JSON.stringify(review)+')';const normal=v=>Array.isArray(v)?v.map(normal):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).filter(([k])=>!['start','end','loc','raw'].includes(k)).map(([k,x])=>[k,normal(x)])):v;const ast=s=>JSON.stringify(normal(acorn.parse(s,{ecmaVersion:'latest'})));const compact=[...acorn.tokenizer(original,{ecmaVersion:'latest'})].filter(t=>t.type.label!=='eof').map(t=>original.slice(t.start,t.end)).join(' ');if(ast(original)!==ast(compact)||compact.includes('\n'))throw Error('AST mismatch');fs.writeFileSync(process.argv[4],compact,{flag:'wx'});"""
    subprocess.run(['node','--input-type=module','-e',producer,str(HERE/'detached_native_create.mjs'),str(ROOT/'.local/frontend-audit/bun-cache/acorn@8.18.0@@@1/dist/acorn.js'),str(CASE/'unarmed-card.json'),str(CASE/'install-unarmed.js')],check=True,capture_output=True,timeout=20)
    save(CASE/'prepared.json',{'status':'PREPARED_NO_TIMER_OR_DEVICE_REQUEST','native_window_id':W,'unarmed_script_sha256':sha(CASE/'install-unarmed.js'),'temporary_envelope_key_sha256':sha(CASE/'temporary-creation-envelope-key.dpapi'),'provider_requests':0})
    print(json.dumps({'status':'PREPARED_NO_TIMER_OR_DEVICE_REQUEST','case':str(CASE),'provider_requests':0}))


def reserve_then_submit(send,receive,record,window,stdin):
    assert window==W and isinstance(stdin,bytes) and 0<len(stdin)<=65536,'Only the validated exact capsule may claim'
    send({'action':'reserve'})
    reserved=receive()
    assert reserved['action']=='reserve' and reserved['status']=='complete' and reserved['result'].get('reserved') is True,'Durable reservation required before submission'
    record(reserved)
    send({'action':'submit','stdin_base64':base64.b64encode(stdin).decode()})
    response=receive();assert response['action']=='submit' and response['status']=='complete';record(response)
    return response['result']


def serve():
    decision=read(ROOT/'docs/rsg02/bounded-setup-execution-decision.json');rollout.validate_decision(decision)
    checked=read(CASE/'cleanup-preflight.json')
    assert checked['status']=='PASS_ACTUAL_PRIVATE_CASE_WATCHDOG_SUBPROCESS_AND_EXPIRY' and checked['capsule_source_sha256']==sha(pathlib.Path(capsule.__file__)) and checked['scope_base']==str(BASE),'Actual local cleanup process must pass before SSH'
    assert not (CASE/'ssh-reserved.json').exists()
    claimed=False
    for slot in range(1,4):
        try:
            save(BASE/('native-ssh-slot-'+str(slot)+'.json'),{'window_id':W,'preparation_ordinal':ORDINAL,'transport_run':TRANSPORT_RUN,'reserved_before_connection':True})
            claimed=True;break
        except FileExistsError:pass
    assert claimed,'Three-session native SSH budget exhausted; no new connection' 
    config=read(CASE/'server-config.json')
    library=pathlib.Path(__file__).with_name('remote.py').read_text()
    program="ns={'__name__':'reviewed_native74_remote'}\nexec(compile("+repr(library)+",'reviewed_native74_remote','exec'),ns)\ntry:\n ns['run']("+repr(config)+")\nexcept BaseException as error:\n print(__import__('json').dumps({'status':'held','action':'held','error_type':type(error).__name__,'details_omitted':True}),flush=True)\n raise SystemExit(1)\n"
    save(CASE/'ssh-reserved.json',{'remote_sha256':hashlib.sha256(program.encode()).hexdigest(),'maximum_seconds':1800,'one_session':True,'automatic_retry':False,'provider_read_ceiling':40,'provider_creation_ceiling':1})
    process=subprocess.Popen(private_ssh_args()+['python3 -c '+shlex.quote(LOADER)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    output=queue.Queue();errors=bytearray()
    def collect():
        for line in iter(process.stdout.readline,b''):output.put(line)
        output.put(None)
    def collect_errors():
        for chunk in iter(lambda:process.stderr.read(4096),b''):
            if len(errors)<65536:errors.extend(chunk[:65536-len(errors)])
    threading.Thread(target=collect,daemon=True).start();threading.Thread(target=collect_errors,daemon=True).start()
    process.stdin.write(program.encode().hex().encode()+b'\n');process.stdin.flush()
    end=time.monotonic()+min(1800,config['execution_expires_epoch']-time.time())
    def send(value):
        process.stdin.write(json.dumps(value,separators=(',',':')).encode()+b'\n');process.stdin.flush()
    def receive(seconds=90):
        line=output.get(timeout=seconds)
        assert line is not None and len(line)<=131072, 'private session ended; inspect without retry'
        result=json.loads(line)
        if result.get('status')=='held':
            save(CASE/('held-'+str(time.time_ns())+'.json'),result)
            raise ValueError('private native session held; no submission retry')
        return result
    def record(value):
        action=value['action']
        save(CASE/(action+'-result.json'),value)
        print(json.dumps({'action':action,'status':value['status'],'window_id':W}),flush=True)
    try:
        record(receive())
        while time.monotonic()<end:
            pending=sorted(CASE.glob('*.command.json'))
            if not pending:
                if process.poll() is not None:break
                time.sleep(.15);continue
            path=pending[0];working=path.with_suffix('.processing');path.rename(working);command=read(working)
            if command['action']=='relay':
                review=read(CASE/'active-review.json')
                def submit_once(window,stdin):
                    return reserve_then_submit(send,receive,record,window,stdin)
                result=capsule.relay(CASE,review,submit_once)
                print(json.dumps({'action':'relay','status':result['status'],'provider_activity':result.get('provider_activity')}),flush=True)
                continue
            assert command['action'] in ['prepare','reserve','status','reconcile','connect-reader','finish','close']
            send(command);response=receive();assert response['action']==command['action'];record(response)
            if command['action'] in ['finish','close']:break
        process.stdin.close()
        code=process.wait(timeout=75)
        save(CASE/'session-result.json',{'exit_code':code,'stderr_sha256':hashlib.sha256(errors).hexdigest(),'original_window_only':True,'creation_retry_authorized':False})
        assert code==0, 'Private session ended unsuccessfully; inspect original result without submission retry'
    finally:
        (CASE/'temporary-creation-envelope-key.dpapi').unlink(missing_ok=True)
        if process.poll() is None:
            try:process.stdin.close();process.wait(timeout=75)
            except Exception:process.terminate()


def activate_review():
    prepared=read(CASE/'prepare-result.json')['result']
    unarmed=read(CASE/'unarmed-card.json');config=read(CASE/'server-config.json')
    review={'environment':'staging','native_origin':'https://app.turnkey.com','window_id':W,'attempt_id':unarmed['attempt_id'],'nonce':unarmed['nonce'],
            'body':prepared['body'],'request_sha256':prepared['request_sha256'],'issued_epoch':prepared['issued_epoch'],'expires_epoch':prepared['expires_epoch'],
            'founder_decision_sha256':config['founder_decision_sha256'],'reviewed_policy_sha256':config['policy_sha256'],
            'root_credential_sha256':config['root_credential_sha256'],'transport_evidence_sha256':config['transport_evidence_sha256'],
            'encrypted_native_handoff_approved':True,'one_unfunded_creation_only':True,
            'temporary_key_sha256':sha(CASE/'temporary-creation-envelope-key.dpapi')}
    from clock_binding import align
    alignment=align(review['issued_epoch'],review['expires_epoch'])
    save(CASE/'clock-alignment.json',alignment)
    capsule.checked_scope(review,int(time.time()))
    save(CASE/'active-review.json',review)
    arm={k:review[k] for k in ['window_id','nonce','body','request_sha256','issued_epoch','expires_epoch','founder_decision_sha256']}
    script="document.getElementById('azums-native-create').dispatchEvent(new CustomEvent('azums-arm-native-create',{detail:"+json.dumps(arm,separators=(',',':'))+"}));"
    (CASE/'arm.js').write_text(script,encoding='utf-8')
    print(json.dumps({'review_ready':True,'expires_lagos':datetime.datetime.fromtimestamp(review['expires_epoch'],datetime.timezone(datetime.timedelta(hours=1))).isoformat(),'request_sha256':review['request_sha256']}))


if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--continue-unarmed',action='store_true');parser.add_argument('--preparation',type=int,choices=[1,2,3],default=1);parser.add_argument('--transport-run',type=int,choices=[1,2,3],default=1);parser.add_argument('action',nargs='?',default='scope',choices=['scope','prepare','serve','activate-review','cleanup','queue']);parser.add_argument('command',nargs='?');parser.add_argument('activity',nargs='?');args=parser.parse_args()
    if args.action=='scope':print(json.dumps({'status':'INERT_NO_EXTERNAL_ACTION'}))
    elif args.action=='prepare':prepare()
    elif args.action=='serve':serve()
    elif args.action=='activate-review':activate_review()
    elif args.action=='cleanup':capsule.run_cleanup_watchdog(CASE,read(CASE/'active-review.json'))
    else:
        assert args.command in ['prepare','reserve','status','reconcile','connect-reader','finish','close','relay']
        command={'action':args.command}
        if args.activity is not None:command['activity_id']=args.activity
        save(CASE/(str(time.time_ns())+'.command.json'),command)
        print(json.dumps({'queued':args.command,'window_id':W}))
