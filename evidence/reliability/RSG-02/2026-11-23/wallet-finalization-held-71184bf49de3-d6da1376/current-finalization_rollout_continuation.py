"""One separately journaled recovery continuation; no wallet/provider operation.

Preserve the failed export and successful original-API recovery. A new bounded
backup is allowed only after that recovery and rejection of the incomplete local
archive. This controller never changes the application source or image.
"""
import argparse
import json
import pathlib
import finalization_rollout as original

ROOT, BASE, HERE = original.ROOT, original.BASE, original.HERE
PRIOR = original.RUN
RUN = BASE / 'staging-schema71-continuation'
artifact = original.artifact


def remote_source():
    text = original.remote_source()
    marker = "    phase=name;save(name+'.json',{'phase':name,'at_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'provider_requests':0})"
    assert text.count(marker) == 1
    text = text.replace(marker, marker + "\n    print(json.dumps({'stage':name,'provider_requests':0}),file=sys.stderr,flush=True)")
    compile(text, 'bounded_schema71_continuation', 'exec')
    return text


def controller_source():
    text = (HERE / 'registration_reopen_rollout.py').read_text()
    start = text.index('def program(report):\n')
    stop = text.index("\n\nif __name__ == '__main__':", start)
    text = text[start:stop]
    text = text.replace('registration_reopen_grants_delta.sql', 'finalization_grants_delta.sql')
    text = text.replace('preparation70_', 'preparation71_').replace('SCHEMA70', 'SCHEMA71')
    text = text.replace("proof['migrations_before'] == 69 and proof['migrations_after'] == 70", "proof['migrations_before'] == 70 and proof['migrations_after'] == 71")
    text = text.replace('schema69-to70 API-only repair', 'schema70-to71 accepted-passkey API-only repair')
    text = text.replace('Founder request reopen it then;', 'Founder instruction finish wallet creation;')
    # This is a new explicit 300-second export bound, not a claim that the
    # previous 180-second gate passed. The remote pg_dump remains <=150 seconds.
    assert text.count('archive, key, seconds=180)') == 1
    text = text.replace('archive, key, seconds=180)', 'archive, key, seconds=300)')
    compile(text, 'bounded_schema71_continuation_controller', 'exec')
    return text


def execute(action, folder):
    recovery = json.loads((PRIOR / 'recover-result.json').read_text())
    assert recovery['status'] == 'RECOVERED_ORIGINAL_SCHEMA70_API_UPGRADE_NOT_ACCEPTED'
    rejected = json.loads((PRIOR / 'interrupted-archive-local-check.json').read_text())
    assert rejected['status'] == 'INTERRUPTED_ARCHIVE_NOT_ACCEPTED'
    assert not (PRIOR / 'install-result.json').exists()
    namespace = {**vars(original.original), 'ROOT': ROOT, 'BASE': BASE, 'HERE': HERE, 'RUN': RUN,
                 'release': original.release, 'clone': original.clone,
                 'artifact': original.artifact, 'service_source': original.service_source,
                 'remote_source': remote_source}
    exec(compile(controller_source(), 'bounded_schema71_continuation_controller', 'exec'), namespace)
    return namespace['execute'](action, folder)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', nargs='?', default='scope', choices=['scope', 'backup', 'install', 'recover'])
    parser.add_argument('folder', nargs='?', type=pathlib.Path)
    args = parser.parse_args()
    if args.action == 'scope':
        print(json.dumps({'status': 'INERT_BOUNDED_SCHEMA71_CONTINUATION', 'maximum_ssh_sessions': 3,
                          'maintenance_seconds': 1800, 'export_deadline_seconds': 300,
                          'maximum_export_bytes': 256 * 1024**2, 'provider_requests': 0,
                          'wallet_creation': False, 'old_evidence_preserved': True}))
    else:
        assert args.folder
        execute(args.action, args.folder)
