"""Inert schema73 ->74 API-only rollout, requiring a new exact review."""
import argparse,base64,hashlib,json,re
from pathlib import Path
import release
import clone
import native_window_rollout as prior

ROOT,HERE,BASE=release.ROOT,release.HERE,release.BASE
SOURCE='943ecdab33bea97f62f9cdff167b0a93fda59e61bb40c94d88d6032a101bc646'
OLD_SOURCE='f351454ff6321d386baecee28e7da0e9cfb2cdd9c55d37740e4d5bb1f5b50e3b'
OLD_IMAGE='sha256:0bc1c214e106021325430f492c457e66a41a61f1e0c72f9570be6bcd4579ec9e'
PREVIOUS_OPERATION='preparation73_0128d04a8d24414dbabcb4a69df6919f'
RUN=BASE/'staging-schema74-rollout'
REQUEST=ROOT/'docs/rsg02/BOUNDED-WALLET-SETUP-EXECUTION.md'
helper=prior.previous.release.helper
previous=prior.previous

def need(ok,message):
    if not ok:raise ValueError(message)

def service_source():
    text=(HERE/'service_spec.py').read_text(encoding='utf-8').replace('from finalization_wallet_reader import prepare as existing_reader\n','')
    text=text[:text.index('\n\ndef prepare_reader(')];compile(text,'schema74_api_only_spec','exec');return text

def remote_source():
    text=prior.remote_source()
    text=re.sub(r'\b(71|72)\b',lambda m:{'71':'73','72':'74'}[m[0]],text)
    for before,after in [('schema72','schema74'),('schema71','schema73'),('SCHEMA72','SCHEMA74'),('SCHEMA71','SCHEMA73'),
                         ('preparation72','preparation74'),('api72','api74'),('api71','api73')]:text=text.replace(before,after)
    text=text.replace(prior.PREVIOUS_OPERATION,PREVIOUS_OPERATION).replace(prior.OLD_IMAGE,OLD_IMAGE)
    original=(release.OLD_HERE/'replacement_rollout_remote.py').read_text(encoding='utf-8')
    block=original[original.index('def snapshot():\n'):original.index('\ndef canonical_before():')]
    projection="(CASE WHEN %L IN ('turnkey_device_request_dispositions','turnkey_native_device_windows') THEN to_jsonb(x)-'setup_session_id' ELSE to_jsonb(x) END)::text"
    assert block.count('to_jsonb(x)::text')==2
    block=block.replace('to_jsonb(x)::text',projection).replace('$q$,t,t);','$q$,t,t,t,t);')
    start,end=text.index('def snapshot():\n'),text.index('\ndef canonical_before():')
    text=text[:start]+block+text[end:]
    start,end=text.index('def canonical_before():\n'),text.index('\ndef same_identity_boundary(')
    canonical='''def canonical_before():
    assert sql("SELECT count(*)||'|'||max(version)||'|'||count(*) FILTER(WHERE NOT success) FROM _sqlx_migrations;")=='73|73|0'
    assert sql("SELECT state||'|'||dispatch_attempts||'|'||(closed_at IS NOT NULL)::text FROM turnkey_oneoff_creations WHERE id='314db30e-3943-47f9-9409-8db7f479451b';")=='unknown|1|true'
    assert sql("SELECT count(*) FROM native_wallet_enrollments WHERE id='9742feda-e642-423e-b492-e6fbecb075f3' AND manual_attempt_id='314db30e-3943-47f9-9409-8db7f479451b' AND organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8' AND created_by='163af4f1-ed18-4aad-ba8f-a791e2464c2e' AND state IN ('awaiting_manual_approval','expired') AND credential_id IS NOT NULL AND attestation_sha256 IS NOT NULL AND attestation_cipher IS NOT NULL AND dispatch_attempts=0 AND provider_suborganization IS NULL;")=='1'
    assert sql("SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id='314db30e-3943-47f9-9409-8db7f479451b';")=='2'
    assert sql("SELECT count(*) FROM turnkey_native_device_windows WHERE id IN('e285f262-5e19-464c-a2d4-526b01feec1c','f304f991-ba19-400b-85e6-334f6a06808c') AND state='expired' AND closed_at IS NOT NULL AND dispatch_attempts=0 AND reserved_at IS NULL AND dispatch_started_at IS NULL AND provider_activity IS NULL;")=='2'
    assert sql("SELECT count(*) FROM turnkey_native_provider_replies;")=='0'
    assert sql("SELECT count(*) FROM turnkey_oneoff_resolutions WHERE attempt_id='314db30e-3943-47f9-9409-8db7f479451b';")=='0'
    assert sql("SELECT count(*) FROM native_wallet_accounts WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';")=='0'
    assert sql("SELECT to_regclass('public.turnkey_native_setup_sessions') IS NULL;")=='t'

'''
    text=text[:start]+canonical+text[end:]
    compile(text,'schema74_rollout_remote','exec');return text

def controller_source():
    text=prior.controller_source();text=re.sub(r'\b(71|72)\b',lambda m:{'71':'73','72':'74'}[m[0]],text)
    text=text.replace('preparation72_','preparation74_').replace('SCHEMA72','SCHEMA74').replace('schema71-to72','schema73-to74')
    compile(text,'schema74_rollout_transport','exec');return text

def artifact(folder):
    folder=folder.resolve();need(folder.is_relative_to(BASE),'isolated candidate required')
    image=json.loads((folder/'accepted-image.json').read_text());portable=json.loads((folder/'portable-load-proof.json').read_text())
    pointer=json.loads((ROOT/'docs/rsg02/bounded-setup-artifact-packet.json').read_text());packet=ROOT/pointer['packet']
    need(helper.sha(packet/'index.json')==pointer['index_sha256'],'sealed evidence required')
    need(all(helper.sha(packet/name)==value for name,value in json.loads((packet/'index.json').read_text()).items()),'evidence drift')
    need(image['source_sha256']==SOURCE==release.approved.f.fingerprint(release.manifest()),'source drift')
    need(image['status']=='PASS_LOCAL_NATIVE_LINUX_ARTIFACT_AND_RUNTIME_ONLY','actual runtime gate required')
    need(portable['status']=='PASS_LOCAL_NATIVE_PORTABLE_IMAGE_LOAD' and portable['source_sha256']==SOURCE,'actual portable load proof required')
    need(helper.sha(ROOT/image['archive'])==image['archive_sha256'],'archive drift')
    for name in ['accepted-image.json','portable-load-proof.json']:
        need(helper.sha(folder/name)==helper.sha(packet/name),'sealed artifact mismatch')
    controls=json.loads((packet/'execution-controls.json').read_text())
    need(controls['status']=='PASS_LOCAL_BOUNDED_SETUP_EXECUTION_CONTROLS_ONLY','complete helper controls required')
    need(set(controls['helper_hashes'])=={p.name for p in HERE.iterdir() if p.is_file()},'complete helper set required')
    need(set(controls['inherited_helper_hashes'])=={p.name for p in release.OLD_HERE.iterdir() if p.is_file()},'complete inherited helper set required')
    need(all(helper.sha(HERE/name)==value for name,value in controls['helper_hashes'].items()),'helper drift')
    need(all(helper.sha(release.OLD_HERE/name)==value for name,value in controls['inherited_helper_hashes'].items()),'inherited helper drift')
    return {**image,'image_id':portable['portable_loaded_image_id'],'verified_loadable_image_ids':portable['verified_local_image_ids']}

def program(report):
    spec=service_source().encode();grants=(HERE/'grants.sql').read_bytes()
    approved={'source_sha256':SOURCE,'image_ids':report['verified_loadable_image_ids'],'tag':report['tag'],'archive_sha256':report['archive_sha256'],
      'archive_bytes':report['archive_bytes'],'binary_sha256':report['linux_binary_sha256'],'dump_program_hex':helper.backup.REMOTE.encode().hex(),
      'service_spec_hex':spec.hex(),'service_spec_sha256':hashlib.sha256(spec).hexdigest(),'grant_delta_base64':base64.b64encode(grants).decode(),'grant_delta_sha256':hashlib.sha256(grants).hexdigest()}
    return ('APPROVED='+repr(approved)+'\n'+remote_source()).encode()

def validate_decision(decision):
    need(decision.get('status')=='APPROVED_EXACT_BOUNDED_WALLET_SETUP_EXECUTION','new specific decision required; old approval forbids a third window')
    need(decision.get('request_sha256')==hashlib.sha256(REQUEST.read_bytes()).hexdigest(),'exact reviewed request required')
    need(decision.get('source_sha256')==SOURCE and decision.get('one_unfunded_creation_limit')==1,'exact one-wallet source scope required')
    need(decision.get('scope_sha256')==helper.sha(HERE/'scope.json'),'exact three-preparation scope required')
    need(decision.get('answer') and decision.get('decision_reference'),'actual founder answer required')
    pointer=json.loads((ROOT/'docs/rsg02/bounded-setup-artifact-packet.json').read_text())
    need(decision.get('artifact_index_sha256')==pointer['index_sha256'],'exact sealed artifact decision required')
    text=REQUEST.read_text(encoding='utf-8');need(pointer['index_sha256'] in text and pointer['packet'] in text,'request must bind immutable packet')

def execute(action,folder,approval):
    decision=json.loads(approval.read_text());validate_decision(decision)
    namespace={**vars(prior.previous),'ROOT':ROOT,'BASE':BASE,'HERE':release.OLD_HERE,'RUN':RUN,'clone':clone,'artifact':artifact,'program':program,'decision':decision}
    exec(compile(controller_source(),'schema74_rollout_transport','exec'),namespace);namespace['execute'](action,folder)

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('action',nargs='?',default='scope',choices=['scope','backup','install','inspect','recover']);parser.add_argument('--folder',type=Path);parser.add_argument('--approval',type=Path);args=parser.parse_args()
    if args.action=='scope':print(json.dumps({'status':'INERT_LOCAL_SETUP_SESSION_ROLLOUT_PROPOSAL','provider_queries':0,'ssh_sessions':0,'wallet_creation_authorized':False}))
    else:
        need(args.folder is not None and args.approval is not None,'exact tested artifact and actual new approval required');execute(args.action,args.folder,args.approval)
