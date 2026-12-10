"""Inert API-only schema72 ->73 repair, gated by a fresh exact execution decision."""
import argparse
import base64
import hashlib
import json
import re
from pathlib import Path
import release
import clone
import native_window_rollout as prior

ROOT,HERE,BASE=release.ROOT,release.HERE,release.BASE
SOURCE='f351454ff6321d386baecee28e7da0e9cfb2cdd9c55d37740e4d5bb1f5b50e3b'
OLD_SOURCE=prior.SOURCE
OLD_IMAGE='sha256:f5efd2ded0f8b70618db4340409f8132b7b3562df73ce4ea926091ecd8a28eac'
PREVIOUS_OPERATION='preparation72_c5efe260ea4942fb9aae1d9d479b76fd'
RUN=BASE/'staging-schema73-rollout'
REQUEST=ROOT/'docs/rsg02/UNUSED-NATIVE-PREPARATION-EXECUTION.md'
helper=prior.previous.release.helper
previous=prior.previous


def need(ok,message):
    if not ok:raise ValueError(message)


def service_source():
    text=(release.OLD_HERE/'native_window_service_spec.py').read_text()
    text=text.replace('from finalization_wallet_reader import prepare as existing_reader\n','')
    text=text[:text.index('\n\ndef prepare_reader(')]
    for name,value in [('SOURCE',SOURCE),('OLD_SOURCE',OLD_SOURCE),('OLD_IMAGE',OLD_IMAGE)]:
        text,count=re.subn(r'^'+name+r" = '[a-z0-9:]+'$",name+' = '+repr(value),text,flags=re.M)
        assert count==1,name
    compile(text,'reviewed_schema73_api_only_spec','exec')
    return text


def remote_source():
    text=prior.remote_source()
    text=re.sub(r'\b(71|72)\b',lambda m:{'71':'72','72':'73'}[m[0]],text)
    for before,after in [('schema72','schema73'),('schema71','schema72'),('SCHEMA72','SCHEMA73'),('SCHEMA71','SCHEMA72'),
                         ('preparation72','preparation73'),('api72','api73')]:
        text=text.replace(before,after)
    text=text.replace(prior.PREVIOUS_OPERATION,PREVIOUS_OPERATION)
    text=text.replace('preparation71_dfea7e03fbed4faf83e7e168ab397502',PREVIOUS_OPERATION)
    text=text.replace("previous/'api71.compose.json'","previous/'api72.compose.json'")
    text=text.replace("'api71.compose.json'","'api72.compose.json'")
    text=text.replace(prior.OLD_IMAGE,OLD_IMAGE)
    start,end=text.index('def snapshot():\n'),text.index('\ndef canonical_before():')
    # Schema73 adds a new table/indexes; all existing columns are unchanged.
    snapshot=(release.OLD_HERE/'replacement_rollout_remote.py').read_text()
    snapshot=snapshot[snapshot.index('def snapshot():\n'):snapshot.index('\ndef canonical_before():')]
    text=text[:start]+snapshot+text[end:]
    start,end=text.index('def canonical_before():\n'),text.index('\ndef same_identity_boundary(')
    original=text[start:end]
    original=original.replace("assert sql(\"SELECT to_regclass('public.turnkey_native_device_windows') IS NULL;\")=='t'",'''assert sql("SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id='314db30e-3943-47f9-9409-8db7f479451b';")=='1'
    assert sql("SELECT count(*) FROM turnkey_native_device_windows WHERE id='e285f262-5e19-464c-a2d4-526b01feec1c' AND state='expired' AND closed_at IS NOT NULL AND dispatch_attempts=0 AND reserved_at IS NULL AND dispatch_started_at IS NULL AND provider_activity IS NULL;")=='1'
    assert sql("SELECT count(*) FROM turnkey_native_provider_replies;")=='0'
    assert sql("SELECT count(*) FROM turnkey_device_request_dispositions WHERE attempt_id='314db30e-3943-47f9-9409-8db7f479451b';")=='1'
    assert sql("SELECT to_regclass('public.turnkey_native_unused_preparation_reviews') IS NULL;")=='t' ''')
    assert 'oneoff_resolutions' in original and 'native_unused_preparation_reviews' in original
    text=text[:start]+original+text[end:]
    compile(text,'reviewed_schema73_rollout_remote','exec')
    return text


def artifact(folder):
    folder=folder.resolve();need(folder.is_relative_to(BASE),'isolated candidate required')
    report=json.loads((folder/'accepted-image.json').read_text())
    portable=json.loads((folder/'portable-load-proof.json').read_text())
    pointer=json.loads((ROOT/'docs/rsg02/unused-native-preparation-artifact-packet.json').read_text())
    packet=ROOT/pointer['packet']
    need(helper.sha(packet/'index.json')==pointer['index_sha256'],'sealed packet required')
    need(all(helper.sha(packet/name)==digest for name,digest in json.loads((packet/'index.json').read_text()).items()),'packet drift')
    need(report['source_sha256']==SOURCE==release.approved.f.fingerprint(release.manifest()),'source drift')
    need(report['status']=='PASS_LOCAL_NATIVE_LINUX_ARTIFACT_AND_RUNTIME_ONLY','runtime gate incomplete')
    need(portable['status']=='PASS_LOCAL_NATIVE_PORTABLE_IMAGE_LOAD' and portable['source_sha256']==SOURCE,'actual portable load proof required')
    need(helper.sha(ROOT/report['archive'])==report['archive_sha256'],'archive drift')
    need(helper.sha(folder/'accepted-image.json')==helper.sha(packet/'accepted-image.json'),'packet/report mismatch')
    need(helper.sha(folder/'portable-load-proof.json')==helper.sha(packet/'portable-load-proof.json'),'packet/portable mismatch')
    controls=json.loads((packet/'execution-controls.json').read_text())
    need(controls['status']=='PASS_LOCAL_SCHEMA73_EXECUTION_CONTROLS_ONLY','execution controls untested')
    need(all(helper.sha(HERE/name)==digest for name,digest in controls['helper_hashes'].items()),'execution helper drift')
    need(all(helper.sha(release.OLD_HERE/name)==digest for name,digest in controls['inherited_helper_hashes'].items()),'inherited helper drift')
    return {**report,'image_id':portable['portable_loaded_image_id'],'verified_loadable_image_ids':portable['verified_local_image_ids']}


def program(report):
    spec=service_source().encode();grants=(HERE/'grants.sql').read_bytes()
    approved={'source_sha256':SOURCE,'image_ids':report['verified_loadable_image_ids'],'tag':report['tag'],
      'archive_sha256':report['archive_sha256'],'archive_bytes':report['archive_bytes'],'binary_sha256':report['linux_binary_sha256'],
      'dump_program_hex':helper.backup.REMOTE.encode().hex(),'service_spec_hex':spec.hex(),'service_spec_sha256':hashlib.sha256(spec).hexdigest(),
      'grant_delta_base64':base64.b64encode(grants).decode(),'grant_delta_sha256':hashlib.sha256(grants).hexdigest()}
    return ('APPROVED='+repr(approved)+'\n'+remote_source()).encode()


def controller_source():
    text=prior.controller_source()
    text=re.sub(r'\b(71|72)\b',lambda m:{'71':'72','72':'73'}[m[0]],text)
    text=text.replace('preparation72_','preparation73_').replace('SCHEMA72','SCHEMA73')
    text=text.replace('schema71-to72','schema72-to73')
    compile(text,'reviewed_schema73_transport','exec')
    return text


def validate_decision(decision):
    need(decision.get('status')=='APPROVED_EXACT_UNUSED_NATIVE_PREPARATION_EXECUTION','fresh founder decision required')
    need(decision.get('request_sha256')==hashlib.sha256(REQUEST.read_bytes()).hexdigest(),'exact reviewed execution required')
    need(decision.get('decision_reference') and decision.get('answer'),'actual founder reply required')
    need(decision.get('source_sha256')==SOURCE and decision.get('one_unfunded_creation_limit')==1,'exact scope required')
    pointer=json.loads((ROOT/'docs/rsg02/unused-native-preparation-artifact-packet.json').read_text())
    need(decision.get('artifact_index_sha256')==pointer['index_sha256'],'exact sealed artifact decision required')
    request=REQUEST.read_text(encoding='utf-8')
    need(pointer['index_sha256'] in request and pointer['packet'] in request,'request must bind immutable evidence')


def execute(action,folder,approval):
    decision=json.loads(approval.read_text());validate_decision(decision)
    namespace={**vars(prior.previous),'ROOT':ROOT,'BASE':BASE,'HERE':release.OLD_HERE,'RUN':RUN,'clone':clone,
               'artifact':artifact,'program':program,'decision':decision}
    exec(compile(controller_source(),'reviewed_schema73_transport','exec'),namespace)
    namespace['execute'](action,folder)


if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('action',nargs='?',default='scope',choices=['scope','backup','install','recover','inspect'])
    parser.add_argument('--folder',type=Path);parser.add_argument('--approval',type=Path);args=parser.parse_args()
    if args.action=='scope':print(json.dumps({'status':'INERT_LOCAL_SCHEMA73_ROLLOUT_PROPOSAL','ssh_sessions':0,'provider_queries':0}))
    else:
        need(args.folder is not None and args.approval is not None,'exact artifact and approval required');execute(args.action,args.folder,args.approval)
