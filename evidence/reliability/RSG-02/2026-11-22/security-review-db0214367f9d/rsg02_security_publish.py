"""Seal approved security-review metadata; no host or provider connections."""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys

from rsg02_release import ROOT, PACKET, ACCEPTED, fingerprint


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + '\n', encoding='utf-8')


def main(folder):
    folder = folder.resolve()
    assert folder.is_relative_to(ROOT / '.local/rsg02')
    private = folder / 'security-inventory.json'
    assert sha(private) == 'db0214367f9d3bc34777a0c7afc22e635c48b20992fa208996e3f467220ad17e'
    d = json.loads(private.read_text())
    assert d['ssh_sessions'] == 1 and len(d['anonymous_https']) == 2
    assert d['provider_requests'] == 0 and not d['remote_mutations']
    assert d['operator_sha256'] == sha(ROOT / 'tools/rsg02_security_inventory.py')
    assert [h['status'] for h in d['anonymous_https']] == [200, 403]
    assert all(h['tls_verified'] and not h['credentials_sent'] and not h['redirect_followed'] for h in d['anonymous_https'])
    accepted = json.loads((PACKET / 'source-hashes.json').read_text())
    assert fingerprint(accepted) == ACCEPTED
    assert all(sha(ROOT / name) == digest for name, digest in accepted.items())
    historical = [PACKET, ROOT / 'evidence/reliability/RSG-02/2026-11-21/40eb75a2baa1-234719Z', ROOT / 'evidence/reliability/RSG-02/2026-11-22/host-inventory-6f3be43a13b9']
    for packet in historical:
        index = json.loads((packet / 'index.json').read_text())
        assert sha(packet / 'index.json') == (packet / 'index.sha256').read_text().split()[0]
        assert all(sha(packet / name) == digest for name, digest in index.items())
    checked = subprocess.run([sys.executable, str(ROOT / 'tools/check_rsg02_security_inventory.py')], capture_output=True, text=True, timeout=20, check=True)
    test = json.loads(checked.stdout)
    assert test['status'] == 'PASS_ISOLATED_METADATA_REDACTION_AND_BOUNDS'
    rules = d['packet_filter'].get('configuration', {}).get('nftables', [])
    # Publish aggregate filtering facts; retain IP addresses, networks and timers privately.
    filtering = {'backend': d['packet_filter']['backend'], 'chain_count': sum('chain' in r for r in rules), 'rule_count': sum('rule' in r for r in rules), 'input_chain_present': any(r.get('chain', {}).get('hook') == 'input' for r in rules), 'forward_policies': [{'family': r['chain']['family'], 'policy': r['chain'].get('policy')} for r in rules if r.get('chain', {}).get('hook') == 'forward']}
    containers = [{k: v for k, v in c.items() if k not in ('networks', 'network_mode')} for c in d['staging_containers']]
    public = {'operation': d['operation'], 'observed_utc': d['observed_utc'], 'ssh': d['ssh'], 'ufw': d['ufw'], 'filtering_summary': filtering, 'staging_containers': containers, 'provider_metadata': d['provider_metadata'], 'gateway': d['gateway'], 'database_metadata': d['database_metadata'], 'backup_config_found_in_bounded_scan': bool(d['backup_config_metadata']), 'documented_backup_directories_found': sum(b['exists'] for b in d['named_backup_directories']), 'anonymous_https': d['anonymous_https'], 'limitations': d['limitations'], 'provider_requests': 0, 'remote_mutations': False}
    assert not re.search(r'(?:sk_(?:test|live)_)[A-Za-z0-9_]{16,}|-----BEGIN .*PRIVATE KEY-----', json.dumps(public)), 'Secret-shaped value in public metadata'
    target = ROOT / 'evidence/reliability/RSG-02/2026-11-22/security-review-db0214367f9d'
    assert not target.exists(), 'Do not overwrite historical evidence'
    target.mkdir(parents=True)
    write(target / 'sanitized-metadata.json', public)
    write(target / 'collector-validation.json', test)
    for name in ('rsg02_security_inventory.py', 'check_rsg02_security_inventory.py', 'rsg02_security_publish.py'):
        shutil.copyfile(ROOT / 'tools' / name, target / name)
    for name in ('STAGING-SECURITY-REVIEW-RESULTS.md', 'STAGING-REMEDIATION-PROPOSAL.md', 'PREDEPLOYMENT-READONLY-APPROVAL.md'):
        shutil.copyfile(ROOT / 'docs/rsg02' / name, target / name)
    manifest = {'operation': d['operation'], 'sealed_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'application_source_sha256': ACCEPTED, 'unchanged_accepted_application_files': len(accepted), 'private_inventory_sha256': sha(private), 'approval_reference': d['approval_reference'], 'ssh_sessions': 1, 'anonymous_https_requests': 2, 'provider_requests_initiated_by_operation': 0, 'host_changes': False, 'deployed': False, 'pushed': False, 'real_funds_moved': False, 'provider_credentials_returned': False, 'historical_packets_verified_unchanged': len(historical), 'read_only_review': 'COMPLETE_EXECUTED_SCOPE', 'isolated_collector_validation': test['status'], 'staging_security_readiness': 'BLOCKED_FINDINGS_UNREMEDIATED', 'hosted_reliability': 'NOT_TESTED', 'provider_workflow_acceptance': 'NOT_TESTED_IN_THIS_OPERATION', 'production_readiness': 'NOT_ACCEPTED', 'next_backup_and_restore': 'PROPOSED_NOT_APPROVED_OR_EXECUTED'}
    write(target / 'manifest.json', manifest)
    write(ROOT / 'docs/rsg02/security-review-manifest.json', {**manifest, 'evidence_packet': target.relative_to(ROOT).as_posix()})
    index = {p.name: sha(p) for p in sorted(target.iterdir())}
    write(target / 'index.json', index)
    (target / 'index.sha256').write_text(sha(target / 'index.json') + '  index.json\n', encoding='ascii')
    assert all(sha(target / name) == digest for name, digest in index.items())
    for path in target.iterdir():
        path.chmod(stat.S_IREAD)
    print(json.dumps({'status': 'PASS_SEALED_READBACK', 'packet': target.relative_to(ROOT).as_posix(), 'artifacts': len(index), 'index_sha256': sha(target / 'index.json'), 'source_unchanged': len(accepted)}, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('folder', type=Path)
    main(parser.parse_args().folder)
