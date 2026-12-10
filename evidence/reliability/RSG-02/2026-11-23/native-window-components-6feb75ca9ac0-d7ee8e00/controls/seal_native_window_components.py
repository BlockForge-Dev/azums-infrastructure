"""Create a new hash-sealed component packet; never overwrite prior evidence."""
import difflib
import hashlib
import json
import re
import shutil
import uuid
import zipfile
from pathlib import Path
import validate_native_window as gate


def read(path):
    return json.loads(path.read_text())


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, value):
    with path.open('x', encoding='utf-8') as output:
        json.dump(value, output, indent=2)


def main():
    source = gate.manifest()
    fingerprint = gate.previous.helper.fingerprint(source)
    assert fingerprint == '6feb75ca9ac0e45b9154efbc663d952574ac9a7843fa0da0af0a7a6207ce758c'
    core_dir = gate.BASE/'validation-4e6e2eb2c1'
    core = read(core_dir/'complete.json')
    assert core['status'] == 'PASS_LOCAL_NATIVE_DEVICE_WINDOW_CORE' and core['source_sha256'] == fingerprint
    assert len(core['stages']) == 5 and all(s['exit_code'] == 0 and s['source_unchanged'] for s in core['stages'])
    assert read(core_dir/'source-hashes.json') == source
    storage_dir = gate.BASE/'storage-0e1a12d993'
    storage = read(storage_dir/'result.json')
    binding = read(gate.ROOT/'docs/rsg02/native-window-storage-source-binding.json')
    assert storage['status'] == 'PASS_LOCAL_NATIVE_DEVICE_WINDOW_STORAGE' and storage['source_unchanged']
    assert len(storage['facts']) == 34 and all(f['status'] == 'PASS' for f in storage['facts'])
    assert binding['source_sha256'] == fingerprint and binding['storage_result_sha256'] == sha(storage_dir/'result.json')
    handoff_dir = gate.BASE/'handoff-171e6f6819'
    matching = [(p.parent, read(p)) for p in gate.BASE.glob('commands-*/result.json')]
    matching = [(p,r) for p,r in matching if r.get('status') == 'PASS_LOCAL_NATIVE_OPERATOR_COMMAND_WIRING'
                and r.get('source_sha256') == fingerprint
                and all(sha(gate.HERE/n) == digest for n,digest in r['helper_hashes'].items())]
    assert matching, 'Current source-bound operator contract check required'
    commands_dir, commands = max(matching, key=lambda item: item[0].stat().st_mtime)
    handoff = read(handoff_dir/'result.json')
    assert handoff['status'] == 'PASS_LOCAL_NATIVE_WINDOW_HANDOFF_ONLY' and handoff['source_sha256'] == fingerprint
    assert commands['status'] == 'PASS_LOCAL_NATIVE_OPERATOR_COMMAND_WIRING' and commands['source_sha256'] == fingerprint
    assert all(sha(gate.HERE/n) == digest for r in [handoff, commands] for n, digest in r['helper_hashes'].items())
    decision_path = gate.ROOT/'docs/rsg02/native-create-policy-review-decision.json'
    policy_path = gate.ROOT/'docs/rsg02/NATIVE-CREATE-WINDOW-REVIEW.md'
    decision = read(decision_path)
    assert decision['status'] == 'FOUNDER_APPROVED_POLICY_AND_METHOD_ONLY' and decision['policy_sha256'] == sha(policy_path)
    assert decision['policy_sha256'] == commands['policy_sha256']
    baseline = read(gate.BASE/'base-source-hashes.json')
    assert baseline.keys() <= source.keys()
    assert all(source[n] == digest for n,digest in baseline.items() if n.startswith(('apps/web/', 'sdk/', 'docs/contracts/')))
    packet = gate.ROOT/'evidence/reliability/RSG-02/2026-11-23'/('native-window-components-'+fingerprint[:12]+'-'+uuid.uuid4().hex[:8])
    packet.mkdir(exist_ok=False)
    for name, value in [('source-hashes.json', source), ('baseline-hashes.json', baseline), ('core.json', core),
                        ('storage.json', storage), ('storage-source-binding.json', binding), ('handoff.json', handoff), ('commands.json', commands)]:
        save(packet/name, value)
    for stage in core['stages']:
        p = core_dir/(stage['stage']+'.log')
        assert sha(p) == stage['log_sha256']
        shutil.copyfile(p, packet/('core-'+p.name))
    for record, folder in [(handoff, handoff_dir), (commands, commands_dir)]:
        if 'stages' in record:
            for stage in record['stages']:
                p = folder/(stage['stage']+'.log')
                assert sha(p) == stage['log_sha256']
                shutil.copyfile(p, packet/('handoff-'+p.name))
        else:
            p = folder/'tests.log'
            assert sha(p) == record['log_sha256']
            shutil.copyfile(p, packet/'command-tests.log')
    for p in [policy_path, decision_path, gate.ROOT/'docs/rsg02/native-stamp-transport-result.json']:
        shutil.copyfile(p, packet/p.name)
    changes = []
    original = gate.BASE.parent/'accepted-passkey-finalization-local/source'
    for name, digest in source.items():
        if baseline.get(name) == digest:
            continue
        before = (original/name).read_text(encoding='utf-8') if name in baseline else ''
        changes.extend(difflib.unified_diff(before.splitlines(True), (gate.SOURCE/name).read_text(encoding='utf-8').splitlines(True), fromfile='schema71/'+name, tofile='schema72/'+name))
    (packet/'source.patch').write_text(''.join(changes), encoding='utf-8')
    controls = sorted(set(handoff['helper_hashes']) | set(commands['helper_hashes']) | {'validate_native_window.py', 'check_native_window_storage.py', 'seal_native_window_components.py', 'native_stamp_window.sql', 'wire_native_window_source.py', 'apply_native_window_final_fixes.py'})
    (packet/'controls').mkdir()
    for name in controls:
        shutil.copyfile(gate.HERE/name, packet/'controls'/name)
    save(packet/'control-hashes.json', {n:sha(gate.HERE/n) for n in controls})
    archive = gate.BASE/('source-'+fingerprint[:16]+'.zip')
    if not archive.exists():
        with zipfile.ZipFile(archive, 'x', compression=zipfile.ZIP_DEFLATED) as zipped:
            for name, digest in source.items():
                assert sha(gate.SOURCE/name) == digest
                zipped.write(gate.SOURCE/name, name)
    with zipfile.ZipFile(archive) as zipped:
        assert zipped.testzip() is None
        assert set(zipped.namelist()) == set(source)
        assert all(hashlib.sha256(zipped.read(n)).hexdigest() == digest for n,digest in source.items())
    count = sum(int(v) for v in re.findall(r'test result: ok\. (\d+) passed;', (core_dir/'rust_tests.log').read_text()))
    verdict = {'status':'PASS_LOCAL_NATIVE_WINDOW_COMPONENT_GATES','source_sha256':fingerprint,'source_files':len(source),
               'rust_tests_passed':count,'storage_checks_passed':34,'handoff_tests_passed':29,'command_wiring_tests_passed':6,
               'policy_and_method_approved':True,'real_execution_authorized':False,'provider_queries_in_local_gates':0,'ssh_sessions':0,
               'wallet_created':False,'genuine_wallet_acceptance':False,'deployed':False,'production_changed':False,'pushed':False,
               'frontend_and_public_contract_source_unchanged':True,'archive':archive.relative_to(gate.ROOT).as_posix(),
               'archive_sha256':sha(archive),'linux_artifact_acceptance':'NOT_EXECUTED','hosted_wallet_acceptance':'NOT_EXECUTED',
               'rust_configured_timeout_seconds':1800,'rust_observed_seconds':core['stages'][0]['seconds'],
               'strict_local_process_timeout_certified':False,
               'limitations':['Component functional evidence only; not full RSG-02, wallet ownership or production certification.',
                              'The Rust process returned zero after exceeding its configured timeout; the cause was not established. This is not timing or capacity evidence.',
                              'Linux image/runtime, actual staging backup/upgrade and genuine provider/device acceptance remain separate gates.']}
    save(packet/'verdict.json', verdict)
    save(packet/'index.json', {p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    pointer={**verdict,'packet':packet.relative_to(gate.ROOT).as_posix(),'packet_index_sha256':sha(packet/'index.json')}
    (gate.ROOT/'docs/rsg02/native-window-local-result.json').write_text(json.dumps(pointer,indent=2))
    print(json.dumps(pointer),flush=True)


if __name__ == '__main__':
    main()
