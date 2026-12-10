"""Seal completed backup/clone/provider scopes before any new application repair."""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import shutil
import stat

from rsg02_release import ROOT, PACKET, ACCEPTED, fingerprint, sha, write


def main(base):
    base=base.resolve();assert base.is_relative_to(ROOT/'.local/rsg02')
    source=json.loads((PACKET/'source-hashes.json').read_text())
    assert fingerprint(source)==ACCEPTED and all(sha(ROOT/n)==h for n,h in source.items())
    previous=[PACKET,ROOT/'evidence/reliability/RSG-02/2026-11-21/40eb75a2baa1-234719Z',ROOT/'evidence/reliability/RSG-02/2026-11-22/host-inventory-6f3be43a13b9',ROOT/'evidence/reliability/RSG-02/2026-11-22/security-review-db0214367f9d']
    for folder in previous:
        index=json.loads((folder/'index.json').read_text())
        assert sha(folder/'index.json')==(folder/'index.sha256').read_text().split()[0]
        assert all(sha(folder/n)==h for n,h in index.items())
    def load(name):return json.loads((base/name).read_text())
    backup=load('staging-backup-f708bb0be9/validation.json')
    clone=load('actual-clone-upgrade-5acdd64432/validation.json')
    roles=load('runtime-role-proof-5a94f0b60d/validation.json')
    resources=load('resource-config-0450320cb1/validation.json')
    direct=load('alchemy-identity-3d8d0497d0.json')
    rust=load('rust-readiness-3f83ac7838.json')
    assert backup['status']=='PASS_EXECUTED_STAGING_DATABASE_EXPORT_AND_LOCAL_RESTORE_ONLY'
    assert backup['encrypted_archive_sha256']==sha(base/'staging-backup-f708bb0be9/database.pgcustom.azenc')
    assert clone['status']=='PASS_LOCAL_UPGRADE_OF_APPROVED_STAGING_COPY' and clone['facts']['original_tables_verified']==171
    assert roles['status']=='PASS_EXECUTED_LOCAL_DATABASE_CAPABILITY_PROBES_ONLY'
    assert resources['status']=='PASS_LOCAL_COMPOSE_MODEL_ONLY'
    assert direct['status']=='PASS_TWO_NETWORK_IDENTITIES_ONLY' and direct['requests_attempted']==2
    assert {p['id']:p['connection'] for p in rust['providers']}=={'alchemy':'connected','turnkey':'connected','paystack':'connected','anchain':'not_checked'}
    for data,operator in [(backup,'rsg02_encrypted_backup.py'),(clone,'rsg02_actual_clone_upgrade.py'),(roles,'rsg02_runtime_role_probe.py'),(resources,'rsg02_resource_config_check.py'),(direct,'rsg02_alchemy_identity_probe.py'),(rust,'rsg02_rust_readiness_probe.py')]:
        assert data['operator_sha256']==sha(ROOT/'tools'/operator)
    target=ROOT/'evidence/reliability/RSG-02/2026-11-22/backup-clone-provider-d388b39c2bb7'
    assert not target.exists(),'Never overwrite evidence'
    target.mkdir(parents=True)
    def emit(name,value):write(target/name,value)
    # Actual staging row digests, encrypted archive and protected key stay private.
    sanitized={k:v for k,v in backup.items() if k!='restore'}
    sanitized['restore']={k:v for k,v in backup['restore'].items() if k!='tables'}
    sanitized['restore']['table_count']=len(backup['restore']['tables'])
    sanitized['restore']['all_table_facts_sha256']=hashlib.sha256(json.dumps(backup['restore']['tables'],sort_keys=True,separators=(',',':')).encode()).hexdigest()
    emit('actual-backup-summary.json',sanitized)
    emit('actual-clone-upgrade.json',clone)
    role_summary={k:v for k,v in roles.items() if k!='restore'}
    role_summary['restore_probe']=roles['restore']['post_restore_probe']
    role_summary['verified_original_tables']=len(roles['restore']['tables'])
    emit('local-role-probes.json',role_summary)
    emit('resource-config.json',resources)
    emit('direct-alchemy-identities.json',direct)
    emit('deployed-rust-readiness.json',rust)
    emit('preserved-local-failures.json',{'synthetic_restore_initial':load('local-backup-proof-211cbd77a3/validation.json'),'actual_clone_initial':load('actual-clone-upgrade-dc8d5acb86/validation.json'),'resource_checker_initial_failures':['Strict assertion compared Compose byte-limit strings to integers.','Adding CPU numeric tolerance did not repair the byte-limit type mismatch. Final integer normalization passed without policy changes.']})
    names=['rsg02_progress_publish.py','rsg02_encrypted_backup.py','rsg02_runtime_role_probe.py','rsg02_actual_clone_upgrade.py','rsg02_resource_config_check.py','rsg02_alchemy_identity_probe.py','check_rsg02_alchemy_probe.py','rsg02_rust_readiness_probe.py']
    for name in names:
        dest=target/'tools'/name;dest.parent.mkdir(exist_ok=True);shutil.copyfile(ROOT/'tools'/name,dest)
    for name in ['BACKUP-RESTORE-LOCAL-VALIDATION.md','PROVIDER-CONNECTIVITY-EVIDENCE.md','ALCHEMY-IDENTITY-APPROVAL.md','RUST-PROVIDER-READINESS-APPROVAL.md','WALLET-CONTINUATION-LOCAL-APPROVAL.md']:
        dest=target/'docs/rsg02'/name;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(ROOT/'docs/rsg02'/name,dest)
    manifest={'operation':'RSG02-BACKUP-CLONE-CONNECTIVITY-20261122','sealed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'application_source_sha256':ACCEPTED,'accepted_files_verified_unchanged':len(source),'historical_packets_verified_unchanged':len(previous),'candidate_image':clone['backend_image_id'],'deployed_diagnostic_image':rust['deployed_image_id'],'one_real_staging_export_and_isolated_restore':'PASS_EXECUTED_SCOPE','actual_data_clone_45_to_66_upgrade':'PASS_ORIGINAL_171_TABLES_PRESERVED','local_role_capability_denials':'PASS_NAMED_CASES_ONLY','restricted_role_sqlx_startup':'BLOCKED_CREATE_PERMISSION_REQUIRED','local_resource_compose_model':'PASS_MODEL_ONLY','direct_alchemy_identity_requests':2,'additional_rust_provider_queries_ceiling':5,'additional_rust_queries_independently_metered':False,'actual_provider_cost_independently_measured':False,'backup_operation_provider_requests':0,'financial_operations':0,'host_services_or_permissions_changed':False,'wallets_created':0,'deployed':False,'pushed':False,'rsg02_complete':False,'production_ready':False,'wallet_continuation_local_repair':'APPROVED_SEPARATELY_AFTER_COMPLETED_SCOPES; NO_REAL_CREATION_AUTHORITY'}
    emit('manifest.json',manifest)
    write(ROOT/'docs/rsg02/backup-provider-progress-manifest.json',{**manifest,'evidence_packet':target.relative_to(ROOT).as_posix()})
    index={p.relative_to(target).as_posix():sha(p) for p in sorted(target.rglob('*')) if p.is_file()}
    emit('index.json',index)
    (target/'index.sha256').write_text(sha(target/'index.json')+'  index.json\n',encoding='ascii')
    assert all(sha(target/n)==h for n,h in index.items())
    for p in target.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    print(json.dumps({'status':'PASS_IMMUTABLE_PACKET_READBACK','packet':target.relative_to(ROOT).as_posix(),'artifacts':len(index),'index_sha256':sha(target/'index.json')}))


if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('base',type=Path);main(p.parse_args().base)
