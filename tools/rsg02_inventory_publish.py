"""Seal a separate read-only inventory packet; never connects to any host."""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import shutil
import stat

from rsg02_release import ROOT, PACKET, ACCEPTED, fingerprint


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + '\n', encoding='utf-8')


def main(folder):
    folder = folder.resolve()
    assert folder.is_relative_to(ROOT / '.local/rsg02')
    source = json.loads((PACKET / 'source-hashes.json').read_text())
    assert fingerprint(source) == ACCEPTED
    assert all(sha(ROOT / name) == digest for name, digest in source.items())
    previous = ROOT / 'evidence/reliability/RSG-02/2026-11-21/40eb75a2baa1-234719Z'
    assert sha(previous / 'index.json') == '3259fd09be14ef04b7b33ac94af0ca9c02c80b5097d449d36b82c456561bbd7a'
    for packet in (PACKET, previous):
        index = json.loads((packet / 'index.json').read_text())
        assert all(sha(packet / name) == digest for name, digest in index.items())
    inventory = folder / 'host-inventory.json'
    assert sha(inventory) == '6f3be43a13b911d776fb7a249370681661accf3b35c4b799dc47623aabe81bd6'
    observed = json.loads(inventory.read_text())
    assert observed['provider_requests'] == 0 and not observed['deployed']
    assert not observed['credentials_emitted']
    compatibility = json.loads((folder / 'host-migration-compatibility.json').read_text())
    assert compatibility['raw_matches'] == 45 and compatibility['all_successful']
    runtime = json.loads((folder / 'runtime-7329ee32/validation.json').read_text())
    assert runtime['seeded_prefix'] == 45 and all(f['status'] == 'PASS' for f in runtime['facts'])
    target = ROOT / 'evidence/reliability/RSG-02/2026-11-22/host-inventory-6f3be43a13b9'
    assert not target.exists(), 'Never overwrite sealed evidence'
    target.mkdir(parents=True)
    # This record was constructed remotely from whitelisted static metadata only.
    # Keep network topology/listeners/timers and the destination IP in the private original.
    sanitized = {k: v for k, v in observed.items() if k not in ('host', 'scope')}
    sanitized['scope'] = {k: v for k, v in observed['scope'].items() if k != 'destination'}
    sanitized['host'] = {k: v for k, v in observed['host'].items() if k not in ('listeners', 'timer_names', 'containers')}
    write(target / 'inventory-metadata.json', sanitized)
    shutil.copyfile(folder / 'host-migration-compatibility.json', target / 'migration-checksums.json')
    shutil.copyfile(folder / 'runtime-7329ee32/validation.json', target / 'local-45-to-66-validation.json')
    for name in ('rsg02_host_inventory.py', 'rsg02_host_inventory_native.py', 'rsg02_runtime.py', 'rsg02_inventory_publish.py'):
        shutil.copyfile(ROOT / 'tools' / name, target / name)
    for name in ('HOSTINGER-INVENTORY-RESULTS.md', 'PREDEPLOYMENT-READONLY-APPROVAL.md'):
        shutil.copyfile(ROOT / 'docs/rsg02' / name, target / name)
    manifest = {
        'operation': 'RSG02-HOST-INVENTORY-20261122',
        'sealed_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'application_source_sha256': ACCEPTED,
        'build_checkpoint': '40eb75a2baa12bc120183fe64ec5bfcccf0f6a28',
        'reviewed_local_handoff': '1163f9313894328df361b2cbe8de4fa451e70ec0',
        'private_inventory_sha256': sha(inventory),
        'executed_ssh_sessions': 1,
        'vps_accessed': True,
        'hosted_changes': False,
        'deployed': False,
        'pushed': False,
        'provider_requests_initiated_by_this_operation': 0,
        'prior_release_packet_verified_unchanged': True,
        'accepted_application_files_verified_unchanged': len(source),
        'migration_checksums_matched': 45,
        'local_upgrade_and_synthetic_restore': 'PASS_EXECUTED_SCOPE_ONLY',
        'hosted_customer_data_migration': 'NOT_TESTED',
        'hosted_reliability': 'NOT_TESTED',
        'provider_acceptance': 'NOT_TESTED_IN_THIS_OPERATION',
        'production_readiness': 'NOT_ACCEPTED',
        'next_configuration_security_scope': 'PROPOSED_NOT_APPROVED_OR_EXECUTED',
        'preconnection_failure': 'Original Paramiko helper could not import paramiko; no connection attempted. Native pinned SSH ran the identical reviewed remote script.',
        'limitations': ['Metadata is one point-in-time observation, not capacity certification.', 'Existing background service/provider activity was neither stopped nor measured.', 'UFW inactive does not prove absence of all filtering.', 'Local migration used a source-seeded database, not hosted customer data.'],
    }
    write(target / 'manifest.json', manifest)
    write(ROOT / 'docs/rsg02/host-inventory-manifest.json', {**manifest, 'evidence_packet': target.relative_to(ROOT).as_posix()})
    index = {p.name: sha(p) for p in sorted(target.iterdir())}
    write(target / 'index.json', index)
    (target / 'index.sha256').write_text(sha(target / 'index.json') + '  index.json\n', encoding='ascii')
    assert all(sha(target / name) == digest for name, digest in index.items())
    for path in target.iterdir():
        path.chmod(stat.S_IREAD)
    print(json.dumps({'packet': target.relative_to(ROOT).as_posix(), 'artifacts': len(index), 'index_sha256': sha(target / 'index.json'), 'status': 'PASS_READBACK'}, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('folder', type=Path)
    main(parser.parse_args().folder)
