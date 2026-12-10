"""Inert by default; exact accepted-key API repair, never a wallet operation."""
import argparse
import json
import re
import finalization_release as release
import finalization_clone as clone
import registration_reopen_rollout as original

ROOT, BASE, HERE = release.ROOT, release.BASE, release.HERE
RUN = BASE / 'staging-schema71-rollout'
OLD_IMAGE = 'sha256:2d66c59acf234235c68565c63ad980903fa9cefd3b1da7d4406e9862932b9cf8'
OLD_SOURCE = '73d76a5a0ffb1470521328148f0517baa9bb532e5a6c2e12f289c2deade597e8'
PREVIOUS_OPERATION = 'preparation70_f2bdaf8e501244139c6c1532490d0787'


def service_source(source_sha):
    text = original.service_source(source_sha)
    assert original.OLD_IMAGE in text
    text = text.replace(original.OLD_IMAGE, OLD_IMAGE).replace('schema70', 'schema71')
    text = text.replace("'REOPEN_ENABLED'", "'REOPEN_ENABLED','FINALIZATION_ENABLED'")
    compile(text, 'accepted_key_api71_spec', 'exec')
    return text


def remote_source():
    text = original.remote_source()
    text = re.sub(r'\b(69|70)\b', lambda m: {'69': '70', '70': '71'}[m[0]], text)
    for before, after in [('schema70', 'schema71'), ('schema69', 'schema70'),
                          ('SCHEMA70', 'SCHEMA71'), ('SCHEMA69', 'SCHEMA70'),
                          ('preparation70', 'preparation71'), ('prep70', 'prep71'), ('api70', 'api71')]:
        text = text.replace(before, after)
    text = text.replace(original.OLD_IMAGE, OLD_IMAGE)
    text = text.replace(original.PREVIOUS_OPERATION, PREVIOUS_OPERATION)
    # The previous rollout operation and compose file remain schema70, while
    # this rollout writes a distinct api71 file. Never rewrite prior evidence.
    text = text.replace("previous/'api69.compose.json'", "previous/'api70.compose.json'")
    text = text.replace("'" + PREVIOUS_OPERATION + "'/'api69.compose.json'", "'" + PREVIOUS_OPERATION + "'/'api70.compose.json'")
    marker = 'def canonical_before():\n'
    assert text.count(marker) == 1
    checks = '''    assert sql("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.id='9742feda-e642-423e-b492-e6fbecb075f3' AND e.manual_attempt_id='314db30e-3943-47f9-9409-8db7f479451b' AND e.created_by='163af4f1-ed18-4aad-ba8f-a791e2464c2e' AND e.organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8' AND e.state IN ('awaiting_manual_approval','expired') AND e.expires_at<=clock_timestamp() AND e.credential_id IS NOT NULL AND e.attestation_sha256 IS NOT NULL AND e.attestation_cipher IS NOT NULL AND e.dispatch_attempts=0 AND e.provider_suborganization IS NULL AND e.provider_wallet IS NULL AND e.provider_customer_root IS NULL AND e.provider_activity IS NULL AND EXISTS(SELECT 1 FROM iam_audit a WHERE a.organization_id=e.organization_id AND a.actor_id=e.created_by AND a.object_id=e.id AND a.action='wallet.manual_passkey_ready' AND a.created_at>=e.created_at AND a.created_at<=e.expires_at));")=='t'
    assert sql("SELECT count(*) FROM turnkey_oneoff_creations WHERE id='314db30e-3943-47f9-9409-8db7f479451b';")=='0'
    assert sql("SELECT count(*) FROM turnkey_continuation_intents;")=='0'
'''
    text = text.replace(marker, marker + checks)
    compile(text, 'accepted_key_schema71_rollout', 'exec')
    return text


def artifact(folder):
    # Bind the existing verified-OCI and immutable-packet checks to schema71.
    text = (HERE / 'registration_reopen_rollout.py').read_text()
    start = text.index('def artifact(folder):\n')
    stop = text.index('\n\ndef program(', start)
    text = text[start:stop]
    text = text.replace('registration-reopen-local-result.json', 'accepted-passkey-finalization-local-result.json')
    text = text.replace('PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_REPAIR_ONLY', 'PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_REPAIR_ONLY')
    # New controller acceptance is separately tested and frozen before use.
    first = text.index('    matching_controls = []\n')
    last = text.index("    assert release.helper.sha(ROOT / local['packet']", first)
    text = text[:first] + '''    proofs=[json.loads(p.read_text()) for p in BASE.glob('controls-*/result.json')]
    matching=[p for p in proofs if p.get('status')=='PASS_LOCAL_FINALIZATION_ROLLOUT_CONTROLS'
      and p.get('source_sha256')==report['source_sha256']
      and all(release.helper.sha(HERE/name)==digest for name,digest in p['controls'].items())
      and release.helper.sha(ROOT/p['log'])==p['log_sha256']]
    assert matching,'Current tested controller proof required; do not deploy'
''' + text[last:]
    namespace = {'BASE': BASE, 'ROOT': ROOT, 'HERE': HERE, 'release': release,
                 'json': json, 'shutil': original.shutil}
    exec(compile(text, 'accepted_key_artifact_gate', 'exec'), namespace)
    return namespace['artifact'](folder)


def execute(action, folder):
    # Reuse the tested transport, budget and forward-recovery orchestration.
    text = (HERE / 'registration_reopen_rollout.py').read_text()
    start = text.index('def program(report):\n')
    stop = text.index("\n\nif __name__ == '__main__':", start)
    text = text[start:stop]
    text = text.replace('registration_reopen_grants_delta.sql', 'finalization_grants_delta.sql')
    text = text.replace('preparation70_', 'preparation71_').replace('SCHEMA70', 'SCHEMA71')
    text = text.replace("proof['migrations_before'] == 69 and proof['migrations_after'] == 70", "proof['migrations_before'] == 70 and proof['migrations_after'] == 71")
    text = text.replace('schema69-to70 API-only repair', 'schema70-to71 accepted-passkey API-only repair')
    text = text.replace('Founder request reopen it then;', 'Founder instruction finish wallet creation;')
    namespace = {**vars(original), 'ROOT': ROOT, 'BASE': BASE, 'HERE': HERE, 'RUN': RUN,
                 'release': release, 'clone': clone, 'artifact': artifact,
                 'service_source': service_source, 'remote_source': remote_source}
    exec(compile(text, 'accepted_key_rollout_transport', 'exec'), namespace)
    return namespace['execute'](action, folder)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', nargs='?', default='scope', choices=['scope', 'backup', 'install', 'recover'])
    parser.add_argument('folder', nargs='?', type=original.pathlib.Path)
    args = parser.parse_args()
    if args.action == 'scope':
        print(json.dumps({'status': 'INERT_LOCAL_FINALIZATION_ROLLOUT_PREPARED', 'provider_requests': 0, 'ssh_sessions': 0}))
    else:
        assert args.folder
        execute(args.action, args.folder)
