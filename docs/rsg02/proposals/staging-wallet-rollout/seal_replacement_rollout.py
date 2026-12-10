"""Seal executed wallet-foundation evidence without contacting staging/providers."""
import datetime,json,pathlib,shutil,stat
import replacement_rollout as rollout

def main():
    root,run=rollout.ROOT,rollout.RUN
    a,b=rollout.verify()
    backup=json.loads((run/'backup-result.json').read_text())
    installed=json.loads((run/'install-result.json').read_text())
    assert backup['status']=='PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA69_PROOF'
    assert installed['status']=='PASS_APPROVED_SCHEMA69_API_UPGRADE'
    facts=backup['restore']['post_restore_probe']
    assert facts['migrations_before']==68 and facts['migrations_after']==69
    assert facts['original_column_values_unchanged'] and facts['original_sequences_unchanged']
    assert installed['result']['provider_requests']==installed['result']['wallets_created']==0
    packet=root/'evidence/reliability/RSG-02/2026-11-23/staging-schema69-63a3f4543eab'
    assert not packet.exists();packet.mkdir(parents=True)
    save=rollout.gate.approved.f.controller.save;sha=rollout.gate.approved.f.sha
    for name in ['execution.json','backup-dispatch.json','install-dispatch.json','install-result.json','ssh-1-reserved.json','ssh-2-reserved.json']:
        shutil.copyfile(run/name,packet/name)
    summary={'status':backup['status'],'encrypted_archive_sha256':backup['archive_sha256'],
        'encrypted_archive_bytes':(run/'database.pgcustom.azenc').stat().st_size,
        'export':backup['export'],'restore_acceptance':facts,
        'personal_records_in_packet':False,'key_or_database_dump_in_packet':False}
    save(packet/'backup-summary.json',summary)
    for path in [rollout.AUTH,rollout.REQUEST,rollout.INPUTS]:shutil.copyfile(path,packet/path.name)
    result={**installed['result'],'recorded_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'request_sha256':a['request_sha256'],'inputs_sha256':a['inputs_sha256'],
        'ssh_sessions_consumed':2,'additional_recovery_session_used':False,
        'fresh_clone_original_tables_verified':facts['original_tables_verified'],
        'creation_acceptance':'NOT_EXECUTED','rsg02':'IN_PROGRESS',
        'packet':packet.relative_to(root).as_posix()}
    save(packet/'manifest.json',result)
    save(packet/'index.json',{p.relative_to(packet).as_posix():sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    result['index_sha256']=sha(packet/'index.json')
    (packet/'index.sha256').write_text(result['index_sha256']+'  index.json\n',encoding='ascii')
    assert all(sha(packet/n)==h for n,h in json.loads((packet/'index.json').read_text()).items())
    save(root/'docs/rsg02/preparation-replacement-staging-result.json',result)
    for p in packet.rglob('*'):
        if p.is_file():p.chmod(stat.S_IREAD)
    print(json.dumps(result),flush=True)

if __name__=='__main__':main()
