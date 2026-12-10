"""Bounded staging API-only repair under the founder's standing wallet instruction.

Default is inert. Build, local acceptance, final source hashes and fresh encrypted
backup/clone acceptance must pass before the install step. No provider calls.
"""
import argparse
import base64
import datetime
import hashlib
import json
import pathlib
import re
import secrets
import shlex
import shutil
import subprocess
import uuid
import registration_reopen_release as release
import registration_reopen_clone as clone
import encrypted_transport as transport
from recovery_install import LOADER

ROOT, BASE, HERE = release.ROOT, release.BASE, release.HERE
RUN = BASE / 'staging-schema70-rollout'
OLD_IMAGE = 'sha256:e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337'
OLD_SOURCE = '26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702'
PREVIOUS_OPERATION = 'preparation69_63a3f4543eab448d81c3c0bf94f64485'
REMOTE_BASE = '/opt/azums/rsg02/staging-wallet-activation/'


def service_source(source_sha):
    text = (HERE / 'replacement_service_spec.py').read_text()
    text = text.replace(OLD_SOURCE, source_sha)
    text = text.replace('sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b', OLD_IMAGE)
    text = text.replace('schema69', 'schema70')
    text = text.replace("'REPLACEMENT_ENABLED'", "'REPLACEMENT_ENABLED','REOPEN_ENABLED'")
    compile(text, 'registration_reopen_api_spec', 'exec')
    return text


def remote_source():
    text = (HERE / 'replacement_rollout_remote.py').read_text()
    # Match version tokens, never substrings inside UUIDs or image digests.
    text = re.sub(r'\b(68|69)\b', lambda m: {'68': '69', '69': '70'}[m[0]], text)
    for before, after in [('schema69', 'schema70'), ('schema68', 'schema69'),
                          ('SCHEMA69', 'SCHEMA70'), ('SCHEMA68', 'SCHEMA69'),
                          ('preparation69', 'preparation70'), ('prep69', 'prep70'), ('api69', 'api70')]:
        text = text.replace(before, after)
    text = text.replace('sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b', OLD_IMAGE)
    old = "base=json.loads((foundation/'api.compose.json').read_text());common=base['services']['api']"
    new = "previous=BASE/'" + PREVIOUS_OPERATION + "';assert json.loads((previous/'completed.json').read_text())['status']=='PASS_APPROVED_SCHEMA69_API_UPGRADE'\n    base=json.loads((previous/'api69.compose.json').read_text());common=base['services']['api']"
    assert text.count(old) == 1
    text = text.replace(old, new)
    # Recover the exact previous schema69 API, preserving foundation credentials.
    text = text.replace("str(foundation/'api.compose.json')", "str(BASE/'" + PREVIOUS_OPERATION + "'/'api69.compose.json')")
    # Retain the expired unsigned enrollment as part of the migration projection.
    needle = "def canonical_before():\n"
    assert text.count(needle) == 1
    # The eligibility function is introduced in migration70. On schema69 check
    # only existing immutable facts; the fresh local clone exercises full SQL70.
    assertions = '''    assert sql("SELECT state||'|'||dispatch_attempts||'|'||(credential_id IS NULL)::text||'|'||(attestation_cipher IS NULL)::text||'|'||(provider_suborganization IS NULL)::text FROM native_wallet_enrollments WHERE id='c0337663-6346-4a2d-8739-2fe73091302d' AND manual_attempt_id='17ef648e-f797-4556-b96f-25e988862b78' AND expires_at<=clock_timestamp();")=='expired|0|true|true|true'
    assert sql("SELECT count(*) FROM turnkey_oneoff_creations WHERE id='17ef648e-f797-4556-b96f-25e988862b78';")=='0'
'''
    text = text.replace(needle, needle + assertions)
    compile(text, 'registration_reopen_api_rollout', 'exec')
    return text


def artifact(folder):
    folder = folder.resolve()
    assert folder.is_relative_to(BASE)
    report = json.loads((folder / 'accepted-image.json').read_text())
    assert report['image_id'] in {report['oci_manifest_digest'], report['oci_config_digest']} and report['oci_loaded_locally']
    assert report['same_runtime_config'] and report['same_runtime_rootfs']
    assert report['status'] == 'BUILT_PENDING_RUNTIME_AND_FINAL_ACCEPTANCE' and report['source_unchanged']
    assert report['source_sha256'] == release.helper.fingerprint(release.candidate.manifest())
    local = json.loads((ROOT / 'docs/rsg02/registration-reopen-local-result.json').read_text())
    assert local['status'] == 'PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_REPAIR_ONLY'
    assert local['source_sha256'] == report['source_sha256']
    matching_controls = []
    for proof_path in BASE.glob('controls-*/result.json'):
        proof = json.loads(proof_path.read_text())
        if (proof.get('status') == 'PASS_LOCAL_REGISTRATION_REOPEN_CONTROLS' and proof.get('tests_run') == 16
            and proof.get('source_sha256') == report['source_sha256']
            and all(release.helper.sha(HERE / name) == digest for name, digest in proof['controls'].items())
            and release.helper.sha(ROOT / proof['log']) == proof['log_sha256']):
            matching_controls.append(proof)
    assert matching_controls, 'No source-bound passing controller proof; keep staging unchanged'
    assert release.helper.sha(ROOT / local['packet'] / 'index.json') == local['index_sha256']
    assert all(release.helper.sha(ROOT / local['packet'] / name) == digest
               for name, digest in json.loads((ROOT / local['packet'] / 'index.json').read_text()).items())
    runtime = json.loads((folder / 'linux-runtime-result.json').read_text())
    assert runtime['status'] == 'PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP'
    assert runtime['image_id'] == report['image_id']
    archive = ROOT / report['archive']
    assert archive.is_relative_to(BASE) and archive.stat().st_size == report['archive_bytes'] <= 128 * 2**20
    assert release.helper.sha(archive) == report['archive_sha256']
    assert shutil.disk_usage(ROOT).free > 3 * 2**30
    return report


def program(report):
    spec = service_source(report['source_sha256']).encode()
    grants = (HERE / 'registration_reopen_grants_delta.sql').read_bytes()
    approved = {'source_sha256': report['source_sha256'], 'image_ids': report['verified_loadable_image_ids'],
                'tag': report['tag'], 'archive_sha256': report['archive_sha256'],
                'archive_bytes': report['archive_bytes'], 'binary_sha256': report['linux_binary_sha256'],
                'dump_program_hex': release.helper.backup.REMOTE.encode().hex(),
                'service_spec_hex': spec.hex(), 'service_spec_sha256': hashlib.sha256(spec).hexdigest(),
                'grant_delta_base64': base64.b64encode(grants).decode(), 'grant_delta_sha256': hashlib.sha256(grants).hexdigest()}
    return ('APPROVED=' + repr(approved) + '\n' + remote_source()).encode()


def execute(action, folder):
    report = artifact(folder)
    if action == 'backup':
        assert not RUN.exists()
        RUN.mkdir()
        release.helper.backup.protect_private(RUN)
        start = datetime.datetime.now(datetime.timezone.utc)
        release.helper.controller.save(RUN / 'execution.json', {
            'operation': 'preparation70_' + uuid.uuid4().hex,
            'started_utc': start.isoformat(), 'deadline_utc': (start + datetime.timedelta(seconds=1800)).isoformat(),
            'authority': 'Founder request reopen it then; standing direction to continue recommended routine wallet work without repeated approval requests',
            'authorization_kind': 'Standing user instruction; no fabricated approval response',
            'max_ssh_sessions': 3, 'provider_requests': 0, 'wallet_creation_authorized': False,
            'scope': 'One encrypted staging backup/local restore, schema69-to70 API-only repair, preserve Lovable UI and paused workers',
            'source_sha256': report['source_sha256'], 'image_id': report['image_id']})
    execution = json.loads((RUN / 'execution.json').read_text())
    deadline = datetime.datetime.fromisoformat(execution['deadline_utc'])
    remaining = (deadline - datetime.datetime.now(datetime.timezone.utc)).total_seconds()
    assert remaining > (1200 if action == 'backup' else 0)
    assert execution['source_sha256'] == report['source_sha256'] and execution['image_id'] == report['image_id']
    slot = len(list(RUN.glob('ssh-*-reserved.json'))) + 1
    assert slot <= 3
    release.helper.controller.save(RUN / ('ssh-' + str(slot) + '-reserved.json'),
                                   {'action': action, 'reserved_once_no_retry': True, 'provider_requests': 0})
    code = program(report)
    header = {'action': action, 'operation': execution['operation'], 'deadline_utc': deadline.isoformat(),
              'foundation_operation': 'foundation_continuation_9d4e66ebd0cd'}
    command = release.helper.controller.ssh_args() + ['python3 -c ' + shlex.quote(LOADER)]
    if action == 'backup':
        backup = release.helper.backup
        vault = BASE / 'rollout-key-vault'
        vault.mkdir(exist_ok=True)
        backup.protect_private(vault)
        key = secrets.token_bytes(32)
        keypath = vault / (execution['operation'] + '.dpapi')
        with keypath.open('xb') as out:
            out.write(backup.dpapi(key, True))
        assert backup.dpapi(keypath.read_bytes(), False) == key
        archive = RUN / 'database.pgcustom.azenc'
        result = {'status': 'FAIL_OR_UNCERTAIN_NO_RETRY', 'provider_requests': 0}
        try:
            result['export'] = transport.export(command, code.hex().encode() + b'\n' + json.dumps(header).encode() + b'\n', archive, key, seconds=180)
            import time
            probe = clone.make_probe(RUN, time.monotonic() + 900, report['image_id'])
            result['restore'] = backup.restore(archive, key, RUN, time.monotonic() + 900, post_restore=probe)
            proof = result['restore']['post_restore_probe']
            assert proof['migrations_before'] == 69 and proof['migrations_after'] == 70
            assert proof['original_column_values_unchanged'] and proof['original_sequences_unchanged']
            result.update(status='PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA70_PROOF', archive_sha256=backup.sha(archive))
        except transport.ExportFailure as error:
            result['transport'] = error.facts
        finally:
            release.helper.controller.save(RUN / 'backup-result.json', result)
            print(json.dumps({'status': result['status'], 'provider_requests': 0}), flush=True)
        assert result['status'] == 'PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA70_PROOF'
        return
    if action == 'install':
        backup = json.loads((RUN / 'backup-result.json').read_text())
        assert backup['status'] == 'PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA70_PROOF'
        assert release.helper.sha(RUN / 'database.pgcustom.azenc') == backup['archive_sha256']
        header['clone_before_snapshot'] = {name: backup['restore'][name] for name in ('tables', 'sequences_sha256')}
    payload = code.hex().encode() + b'\n' + json.dumps(header).encode() + b'\n'
    if action == 'install':
        payload += (ROOT / report['archive']).read_bytes()
    result = {'status': 'FAIL_OR_UNCERTAIN_NO_RETRY', 'provider_requests': 0}
    try:
        process = subprocess.run(command, input=payload, capture_output=True, timeout=min(600 if action == 'install' else 180, remaining))
        result.update(exit_code=process.returncode, stderr_sha256=hashlib.sha256(process.stderr).hexdigest())
        assert len(process.stdout) <= 100000
        if process.returncode == 0:
            result['result'] = json.loads(process.stdout)
            result['status'] = result['result']['status']
    finally:
        release.helper.controller.save(RUN / (action + '-result.json'), result)
        print(json.dumps(result), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', nargs='?', default='scope', choices=['scope', 'backup', 'install', 'recover'])
    parser.add_argument('folder', nargs='?', type=pathlib.Path)
    args = parser.parse_args()
    if args.action == 'scope':
        print(json.dumps({'status': 'INERT_PREPARED_LOCAL_ONLY', 'provider_requests': 0, 'ssh_sessions': 0}))
    else:
        assert args.folder
        execute(args.action, args.folder)
