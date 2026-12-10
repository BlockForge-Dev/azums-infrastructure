"""Finite operator session. Default is inert; never submits a provider create."""
import argparse
import datetime
import hashlib
import json
import pathlib
import queue
import shlex
import subprocess
import threading
import time
import finalization_rollout_continuation as rollout
import finalization_release as release
from recovery_install import LOADER

ROOT, BASE, HERE = release.ROOT, release.BASE, release.HERE
CONTROL = BASE / 'device-control'
CANDIDATE = '314db30e-3943-47f9-9409-8db7f479451b'
ENROLLMENT = '9742feda-e642-423e-b492-e6fbecb075f3'
INTENT = '98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'


def canonical(value):
    return json.dumps(value,sort_keys=True,separators=(',',':'),ensure_ascii=False)


def prepare(artifact_folder):
    image=rollout.artifact(artifact_folder)
    assert not CONTROL.exists()
    CONTROL.mkdir()
    release.helper.backup.protect_private(CONTROL)
    original=release.candidate.prep.previous.BASE / ('enrollment-'+CANDIDATE) / 'registration-reopen/directory-preflight-resume/frozen-plan.json'
    plan=json.loads(original.read_text())
    assert plan['id']==CANDIDATE and plan['enrollment_id']==ENROLLMENT
    assert hashlib.sha256(canonical(plan['parameters']).encode()).hexdigest()==INTENT
    roots_path=ROOT/'.local/launch/provider-acceptance-private/turnkey-root-public-credentials.json'
    roots=json.loads(roots_path.read_text())
    assert roots['root_user_id']=='97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
    assert roots['organization_id']=='60d45888-5f74-48f4-bfcf-104c6ff09050'
    assert isinstance(roots['credential_ids'],list) and 0<len(roots['credential_ids'])<=20
    release.helper.controller.save(CONTROL/'existing-frozen-plan.json',plan)
    release.helper.controller.save(CONTROL/'existing-public-root-ids.json',roots)
    names=['finalization_session.py','finalization_device_remote.py','finalization_device_protocol.py',
           'finalization_wallet_reader.py','finalization_device_execute.ps1','finalization_customer.cjs',
           'check_turnkey_device_surface.ps1','test_finalization_device_controls.py','test_finalization_reader.py',
           'test_finalization_protocol.py']
    hashes={n:release.helper.sha(HERE/n) for n in names}
    for name in names:
        (CONTROL/name).write_bytes((HERE/name).read_bytes())
    scope={'status':'PREPARED_ONE_UNFUNDED_DEVICE_FLOW_NOT_ARMED',
        'source_sha256':image['source_sha256'],'image_id':image['image_id'],
        'verified_image_ids':image['verified_loadable_image_ids'],
        'candidate_id':CANDIDATE,'enrollment_id':ENROLLMENT,'intent_sha256':INTENT,
        'wallets_to_create':1,'funding_authorized':False,'new_provider_permission':False,
        'native_device_approval_required':True,'maximum_creation_window_seconds':900,
        'primary_ssh_sessions':1,'session_timeout_seconds':1020,
        'direct_operator_read_query_upper_bound':223,'customer_connection_read_query_upper_bound':6,
        'browser_dashboard_metadata_requests':'normal authenticated UI requests, not separately metered',
        'wallet_signatures':0,'expected_additional_provider_spend_usd':0,
        'pricing_basis':'One wallet; no paid signatures, onchain services or plan purchases; normal account terms apply',
        'existing_frozen_plan_sha256':hashlib.sha256(canonical(plan).encode()).hexdigest(),
        'provider_create_submitted_by_server':False,'user_device_readiness_reference_required':True,
        'controls':hashes,'provider_queries_during_preparation':0}
    release.helper.controller.save(CONTROL/'scope.json',scope)
    print(json.dumps({'status':scope['status'],'candidate_id':CANDIDATE,'provider_queries':0}),flush=True)


def binding():
    value=json.loads((CONTROL/'scope.json').read_text())
    assert value['status']=='PREPARED_ONE_UNFUNDED_DEVICE_FLOW_NOT_ARMED'
    assert all(release.helper.sha(HERE/n)==h and release.helper.sha(CONTROL/n)==h for n,h in value['controls'].items())
    assert value['source_sha256']==release.helper.fingerprint(release.candidate.manifest())
    return value


def fresh(path, age):
    value=json.loads(path.read_text())
    stamp=datetime.datetime.fromisoformat(value['observed_utc'].replace('Z','+00:00'))
    elapsed=(datetime.datetime.now(datetime.timezone.utc)-stamp).total_seconds()
    assert 0<=elapsed<=age,'Refresh the visible/session proof before opening the short scope'
    return value


def serve():
    # A visible console and correct origin do not prove that CSP/CORS permit
    # the exact submit transport. The consumed 23 November attempt is retained.
    # Reject before any SSH reservation or timer until a supported transport is
    # independently verified. A CSP-only HEAD check can never satisfy this gate.
    transport=fresh(CONTROL/'verified-native-transport.json',30)
    assert transport['status']=='PASS_EXACT_NATIVE_TRANSPORT_LOCALLY_AND_EXTERNALLY_VERIFIED'
    assert transport['origin']=='https://app.turnkey.com' and transport['browser_security_bypassed'] is False
    scope=binding()
    assert not (CONTROL/'ssh-session-reserved.json').exists(),'Do not reconnect or rearm after an uncertain session'
    installed=json.loads((rollout.RUN/'install-result.json').read_text())
    assert installed['status']=='PASS_APPROVED_SCHEMA71_API_UPGRADE'
    result=installed['result']
    assert result['source_sha256']==scope['source_sha256'] and result['image_id'] in scope['verified_image_ids']
    execution=json.loads((rollout.RUN/'execution.json').read_text())
    ready=fresh(CONTROL/'user-device-ready.json',300)
    assert ready['candidate_id']==CANDIDATE and ready['intent_sha256']==INTENT
    assert ready['ready_for_native_prompts'] is True and ready['user_response_reference']
    surface=fresh(CONTROL/'surface-ready.json',30)
    assert surface['status']=='PASS_NORMAL_PROVIDER_DEVICE_SURFACE_READY'
    assert surface['handle']==57412282 and surface['origin']=='https://app.turnkey.com'
    owner=fresh(BASE/'customer-connection/public-state.json',30)
    assert owner['founder_authenticated'] is True and owner['mfa_verified'] is True and owner['workspace_member'] is True
    assert owner['owner_id']=='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
    assert owner['organization_id']=='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
    config={k:scope[k] for k in ('candidate_id','intent_sha256','wallets_to_create','funding_authorized',
        'new_provider_permission','source_sha256','image_id','existing_frozen_plan_sha256')}
    config['image_id']=result['image_id']
    config.update(schema=71,rollout_operation=execution['operation'],
        standing_decision_sha256=hashlib.sha256(canonical({'scope':scope,'fresh_device_readiness':ready}).encode()).hexdigest())
    library=(CONTROL/'finalization_device_remote.py').read_text(encoding='utf-8')
    reader=(CONTROL/'finalization_wallet_reader.py').read_text(encoding='utf-8')
    protocol=(CONTROL/'finalization_device_protocol.py').read_text(encoding='utf-8')
    remote="namespace={'__name__':'prepared_finite_device_protocol'}\nexec(compile("+repr(protocol)+",'prepared_finite_device_protocol','exec'),namespace)\ntry:\n namespace['run']("+repr(library)+','+repr(reader)+")\nexcept BaseException as error:\n print(__import__('json').dumps({'status':'HELD_FINITE_DEVICE_SESSION','error_type':type(error).__name__,'no_creation_retry_authorized':True}),flush=True)\n raise SystemExit(1)\n"
    compile(remote,'frozen_finite_device_remote','exec')
    header={'config':config,'library_sha256':hashlib.sha256(library.encode()).hexdigest(),
            'reader_sha256':hashlib.sha256(reader.encode()).hexdigest()}
    release.helper.controller.save(CONTROL/'ssh-session-reserved.json',{
        'state':'ONE_FINITE_PINNED_WALLET_SESSION_RESERVED','user_response_reference':ready['user_response_reference'],
        'candidate_id':CANDIDATE,'remote_sha256':hashlib.sha256(remote.encode()).hexdigest(),
        'maximum_seconds':1020,'provider_create_submitted_by_server':False,'no_automatic_retry':True})
    process=subprocess.Popen(release.helper.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],
        stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    output=queue.Queue();stderr=bytearray()
    def collect():
        for line in iter(process.stdout.readline,b''):
            output.put(line)
        output.put(None)
    def errors():
        for chunk in iter(lambda:process.stderr.read(4096),b''):
            if len(stderr)<65536:stderr.extend(chunk[:65536-len(stderr)])
    threading.Thread(target=collect,daemon=True).start();threading.Thread(target=errors,daemon=True).start()
    process.stdin.write(remote.encode().hex().encode()+b'\n'+json.dumps(header).encode()+b'\n');process.stdin.flush()
    end=time.monotonic()+1020
    try:
        while time.monotonic()<end:
            try:
                line=output.get(timeout=.2)
                if line is None:break
                assert len(line)<=65536
                value=json.loads(line)
                name='prepared' if value.get('status')=='PASS_ONEOFF_FINALIZATION_PREPARED' else value.get('action','held')
                assert name in ('prepared','reserve','reconcile','connect-reader','finish','close','held')
                release.helper.controller.save(CONTROL/(name+'-result.json'),value)
                print(json.dumps({'status':value.get('status'),'action':name,
                    'candidate_id':CANDIDATE,'creation_submitted_by_server':False}),flush=True)
                if name in ('finish','close','held'):break
            except queue.Empty:
                pass
            pending=sorted(CONTROL.glob('*.command.json'))
            if pending:
                target=pending[0];working=target.with_suffix('.processing')
                target.rename(working)
                value=json.loads(working.read_text())
                assert value['action'] in ('reserve','reconcile','connect-reader','finish','close')
                process.stdin.write(json.dumps(value).encode()+b'\n');process.stdin.flush()
        else:
            raise TimeoutError('Finite wallet session elapsed; original result must be reconciled')
        process.stdin.close()
        code=process.wait(timeout=75)
        release.helper.controller.save(CONTROL/'session-result.json',{
            'exit_code':code,'stderr_sha256':hashlib.sha256(stderr).hexdigest(),
            'original_attempt_only':True,'new_creation_retry_authorized':False})
        assert code==0
    finally:
        if process.poll() is None:
            try:process.stdin.close()
            except Exception:pass
            try:process.wait(timeout=60)
            except subprocess.TimeoutExpired:process.terminate()


def queue_command(action, activity=None):
    binding()
    command={'action':action}
    if activity is not None:command['activity_id']=activity
    release.helper.controller.save(CONTROL/(str(time.time_ns())+'.command.json'),command)
    print(json.dumps({'status':'QUEUED_EXISTING_FINITE_SESSION','action':action}),flush=True)


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('action',nargs='?',default='scope',choices=['scope','prepare','serve','reserve','reconcile','connect-reader','finish','close'])
    parser.add_argument('argument',nargs='?')
    args=parser.parse_args()
    if args.action=='scope':print(json.dumps({'status':'INERT_NO_EXTERNAL_ACTION'}))
    elif args.action=='prepare':
        assert args.argument;prepare(pathlib.Path(args.argument))
    elif args.action=='serve':serve()
    else:queue_command(args.action,args.argument)
