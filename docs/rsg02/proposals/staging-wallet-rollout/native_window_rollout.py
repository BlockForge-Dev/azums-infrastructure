"""Inert, API-only schema71 ->72 rollout. Separate execution approval required.

Reuses the previously tested pinned SSH, encrypted export and local restore
transport. No provider adapter or native creation command is reachable here.
"""
import argparse
import base64
import hashlib
import json
import re
from pathlib import Path

import registration_reopen_rollout as previous
import native_window_clone as clone
import native_window_release as release

ROOT, BASE, HERE = release.ROOT, release.BASE, release.validation.HERE
RUN = BASE/'staging-schema72-rollout'
OLD_IMAGE = 'sha256:5e698770d0255398c35b5fc51d6ddd861f345e736c60f34b59d7a6a9ebed0c8d'
OLD_SOURCE = '71184bf49de35d9848dc709ca88c544716ef8335a8188abb034ab59557b07637'
PREVIOUS_OPERATION = 'preparation71_dfea7e03fbed4faf83e7e168ab397502'
SOURCE = '6feb75ca9ac0e45b9154efbc663d952574ac9a7843fa0da0af0a7a6207ce758c'


def need(ok, message):
    if not ok:
        raise ValueError(message)


def replace_once(text, before, after):
    need(text.count(before) == 1, 'reviewed adapter anchor changed')
    return text.replace(before, after)


def service_source(source_sha):
    need(source_sha == SOURCE, 'exact source required')
    text = (HERE/'native_window_service_spec.py').read_text()
    text = replace_once(text, 'from finalization_wallet_reader import prepare as existing_reader\n', '')
    text = text[:text.index('\n\ndef prepare_reader(')]
    compile(text, 'native72_api_only_spec', 'exec')
    return text


def remote_source():
    text = (HERE/'replacement_rollout_remote.py').read_text()
    text = re.sub(r'\b(68|69)\b', lambda m: {'68':'71','69':'72'}[m[0]], text)
    for before, after in [('schema69','schema72'),('schema68','schema71'),
                          ('SCHEMA69','SCHEMA72'),('SCHEMA68','SCHEMA71'),
                          ('preparation69','preparation72'),('prep69','prep72'),('api69','api72')]:
        text = text.replace(before, after)
    text = text.replace('sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b', OLD_IMAGE)
    text = replace_once(text, "base=json.loads((foundation/'api.compose.json').read_text());common=base['services']['api']",
                        "previous=BASE/'"+PREVIOUS_OPERATION+"';assert json.loads((previous/'completed.json').read_text())['status']=='PASS_APPROVED_SCHEMA71_API_UPGRADE'\n    base=json.loads((previous/'api71.compose.json').read_text());common=base['services']['api']")
    text = text.replace("str(foundation/'api.compose.json')", "str(BASE/'"+PREVIOUS_OPERATION+"'/'api71.compose.json')")
    start, end = text.index('def canonical_before():\n'), text.index('\ndef same_identity_boundary(')
    text = text[:start]+'''def canonical_before():
    assert sql("SELECT count(*)||'|'||max(version)||'|'||count(*) FILTER(WHERE NOT success) FROM _sqlx_migrations;")=='71|71|0'
    assert sql("SELECT state||'|'||dispatch_attempts||'|'||(closed_at IS NOT NULL)::text FROM turnkey_oneoff_creations WHERE id='314db30e-3943-47f9-9409-8db7f479451b';")=='unknown|1|true'
    assert sql("SELECT count(*) FROM native_wallet_enrollments WHERE id='9742feda-e642-423e-b492-e6fbecb075f3' AND manual_attempt_id='314db30e-3943-47f9-9409-8db7f479451b' AND organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8' AND created_by='163af4f1-ed18-4aad-ba8f-a791e2464c2e' AND state IN ('awaiting_manual_approval','expired') AND credential_id IS NOT NULL AND attestation_sha256 IS NOT NULL AND attestation_cipher IS NOT NULL AND dispatch_attempts=0 AND provider_suborganization IS NULL;")=='1'
    assert sql("SELECT count(*) FROM native_wallet_accounts WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';")=='0'
    assert sql("SELECT count(*) FROM turnkey_oneoff_resolutions WHERE attempt_id='314db30e-3943-47f9-9409-8db7f479451b';")=='0'
    assert sql("SELECT to_regclass('public.turnkey_native_device_windows') IS NULL;")=='t'

''' + text[end:]
    # The only changed historical row shape is R's new nullable link. Compare
    # the exact original projection; never hash NULL as a historical mutation.
    start, end = text.index('def snapshot():\n'), text.index('\ndef canonical_before():')
    block = text[start:end]
    block = block.replace('to_jsonb(x)::text', "(CASE WHEN t='turnkey_oneoff_resolutions' THEN to_jsonb(x)-'device_window_id' ELSE to_jsonb(x) END)::text")
    # The table name must be bound to the dynamic query, not a PL/pgSQL symbol.
    block = block.replace("CASE WHEN t='turnkey_oneoff_resolutions'", "CASE WHEN %L='turnkey_oneoff_resolutions'")
    block = replace_once(block, '$q$,t,t);', '$q$,t,t,t,t);')
    text = text[:start]+block+text[end:]
    compile(text, 'native72_rollout_remote', 'exec')
    return text


def artifact(folder):
    folder = folder.resolve()
    need(folder == BASE/'linux-6feb75ca9ac0-1ed876bd', 'exact tested image folder required')
    report = json.loads((ROOT/'docs/rsg02/native-window-artifact-local-result.json').read_text())
    pointer = json.loads((ROOT/'docs/rsg02/native-window-artifact-packet.json').read_text())
    need(report['source_sha256'] == SOURCE == release.approved.f.fingerprint(release.manifest()), 'source drift blocks rollout')
    packet = ROOT/pointer['packet']
    need(previous.release.helper.sha(packet/'index.json') == pointer['index_sha256'], 'sealed artifact packet required')
    need(all(previous.release.helper.sha(packet/name) == digest for name,digest in json.loads((packet/'index.json').read_text()).items()), 'artifact packet drift')
    need(previous.release.helper.sha(ROOT/'docs/rsg02/native-window-artifact-local-result.json') == previous.release.helper.sha(packet/'artifact-result.json'), 'live artifact pointer must match sealed report')
    need(previous.release.helper.sha(ROOT/report['archive']) == report['archive_sha256'], 'archive drift')
    portable = json.loads((folder/'portable-load-proof.json').read_text())
    need(previous.release.helper.sha(folder/'portable-load-proof.json') == previous.release.helper.sha(packet/'portable-load-proof.json'), 'portable load proof drift')
    need(portable['verified_local_image_ids'] == report['verified_local_image_ids'], 'actual portable load evidence required')
    controls = json.loads((ROOT/'docs/rsg02/native-window-rollout-controls.json').read_text())
    need(controls['status'] == 'PASS_LOCAL_NATIVE72_ROLLOUT_CONTROLS' and controls['source_sha256'] == SOURCE, 'source-bound rollout control tests required')
    need(all(previous.release.helper.sha(HERE/name) == digest for name,digest in controls['helper_hashes'].items()), 'rollout helper drift')
    need(previous.release.helper.sha(ROOT/controls['log']) == controls['log_sha256'], 'rollout test log drift')
    return {**report, 'image_id':report['portable_loaded_image_id'],
            'verified_loadable_image_ids':report['verified_local_image_ids'],
            'tag':'azums-native-window:6feb75ca9ac0'}


def program(report):
    spec = service_source(report['source_sha256']).encode()
    grants = (HERE/'native_window_grants_delta.sql').read_bytes()
    approved = {'source_sha256':report['source_sha256'], 'image_ids':report['verified_loadable_image_ids'],
                'tag':report['tag'], 'archive_sha256':report['archive_sha256'],
                'archive_bytes':report['archive_bytes'], 'binary_sha256':report['linux_binary_sha256'],
                'dump_program_hex':previous.release.helper.backup.REMOTE.encode().hex(),
                'service_spec_hex':spec.hex(), 'service_spec_sha256':hashlib.sha256(spec).hexdigest(),
                'grant_delta_base64':base64.b64encode(grants).decode(), 'grant_delta_sha256':hashlib.sha256(grants).hexdigest()}
    return ('APPROVED='+repr(approved)+'\n'+remote_source()).encode()


def controller_source():
    # Preserve the tested transport budget, export encryption and isolated local
    # restore. Replace obsolete baseline/version/standing-authority anchors.
    text = (HERE/'registration_reopen_rollout.py').read_text()
    text = text[text.index('def execute(action, folder):\n'):text.index("\n\nif __name__ == '__main__':")]
    text = text.replace('preparation70_', 'preparation72_').replace('SCHEMA70', 'SCHEMA72')
    text = text.replace("proof['migrations_before'] == 69 and proof['migrations_after'] == 70", "proof['migrations_before'] == 71 and proof['migrations_after'] == 72")
    text = replace_once(text, "'authority': 'Founder request reopen it then; standing direction to continue recommended routine wallet work without repeated approval requests'", "'authority': 'Exact founder execution decision '+decision['decision_reference']")
    text = replace_once(text, "'authorization_kind': 'Standing user instruction; no fabricated approval response'", "'authorization_kind': 'Explicit source-bound staging-only rollout approval', 'request_sha256': decision['request_sha256']")
    text = text.replace('schema69-to70 API-only repair', 'schema71-to72 native-window foundation API-only repair')
    text = replace_once(text, 'archive, key, seconds=180)', 'archive, key, seconds=300)')
    compile(text, 'approved_native72_rollout_transport', 'exec')
    return text


def execute(action, folder, approval_path):
    decision = json.loads(approval_path.read_text())
    request = ROOT/'docs/rsg02/NATIVE-WINDOW-STAGING-ROLLOUT-APPROVAL.md'
    need(decision.get('status') == 'APPROVED_EXACT_NATIVE72_STAGING_ROLLOUT', 'execution decision required; policy approval is insufficient')
    need(decision.get('request_sha256') == hashlib.sha256(request.read_bytes()).hexdigest(), 'exact execution request required')
    need(decision.get('decision_reference') and decision.get('answer'), 'actual founder answer required')
    need(decision.get('provider_calls_authorized') is False and decision.get('creation_authorized') is False, 'API-only rollout approval required')
    namespace = {**vars(previous), 'ROOT':ROOT, 'BASE':BASE, 'HERE':HERE, 'RUN':RUN,
                 'clone':clone, 'artifact':artifact, 'program':program, 'decision':decision}
    exec(compile(controller_source(), 'approved_native72_rollout_transport', 'exec'), namespace)
    namespace['execute'](action, folder)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', nargs='?', default='scope', choices=['scope','backup','install','recover','inspect'])
    parser.add_argument('--folder', type=Path)
    parser.add_argument('--approval', type=Path)
    args = parser.parse_args()
    if args.action == 'scope':
        print(json.dumps({'status':'INERT_NATIVE72_STAGING_ROLLOUT_ONLY', 'provider_requests':0, 'ssh_sessions':0, 'wallet_creation_authorized':False}))
    else:
        need(args.folder is not None and args.approval is not None, 'explicit folder and actual execution approval required')
        execute(args.action, args.folder, args.approval)
