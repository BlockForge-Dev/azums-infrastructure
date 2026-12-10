"""Local-only 45/68 -> 69 clone probe, retaining the existing audited algorithm."""
import difflib,json,pathlib,time,uuid
import validate_replacement_local as gate

def adapted():
    original=(gate.approved.HERE/'clone_acceptance.py').read_text()
    replacements={
      "assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='45'":"before_version=int(sql('SELECT count(*) FROM _sqlx_migrations WHERE success;'));assert before_version in (45,68)\n        sequence_before=json.loads(sql(\"SELECT coalesce(json_agg(row_to_json(s) ORDER BY sequencename),'[]'::json) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public') s\"))",
      "assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='68'":"assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='69'",
      "where=' WHERE version<=45' if table=='_sqlx_migrations' else ''":"where=' WHERE version<='+str(before_version) if table=='_sqlx_migrations' else ''",
      'facts.update(migrations_before=45,migrations_after=68,':'''sequence_names=','.join("'"+row['sequencename'].replace("'","''")+"'" for row in sequence_before)
            sequence_after=json.loads(sql("SELECT coalesce(json_agg(row_to_json(s) ORDER BY sequencename),'[]'::json) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public' AND sequencename=ANY(ARRAY["+sequence_names+"]::text[])) s"))
            assert sequence_after==sequence_before,'Original sequence values changed'
            facts.update(original_sequences_unchanged=True,migrations_before=before_version,migrations_after=69,'''}
    result=original
    for old,new in replacements.items():assert result.count(old)==1;result=result.replace(old,new)
    compile(result,'local_schema69_clone_probe','exec')
    return original,result

def make_probe(folder,deadline,image,expected_snapshot=None):
    original,changed=adapted()
    namespace={'__name__':'local_schema69_probe','__file__':str(gate.approved.HERE/'clone_acceptance.py')}
    exec(compile(changed,'local_schema69_clone_probe','exec'),namespace)
    namespace.update(ROOT=gate.SOURCE,IMAGE=image,SOURCE=gate.approved.f.fingerprint(gate.manifest()))
    return namespace['make_probe'](folder,deadline,expected_snapshot)

def main(backup_folder,linux_folder):
    backup_folder=backup_folder.resolve();linux_folder=linux_folder.resolve()
    assert backup_folder.parent==gate.approved.BASE and linux_folder.is_relative_to(gate.BASE)
    artifact=json.loads((linux_folder/'release-image.json').read_text())
    assert artifact['source_sha256']==gate.approved.f.fingerprint(gate.manifest())
    record_path=backup_folder/'validation.json'
    if not record_path.exists():record_path=backup_folder/'foundation-validation.json'
    previous=json.loads(record_path.read_text())
    assert previous['status'] in ('PASS_EXECUTED_STAGING_DATABASE_EXPORT_AND_LOCAL_RESTORE_ONLY','PASS_EXECUTED_FRESH_STAGING_BACKUP_RESTORE_AND_CLONE_ACCEPTANCE')
    expected=previous.get('restore') or {name:previous[name] for name in ('tables','sequences_sha256')}
    archive=backup_folder/'database.pgcustom.azenc'
    assert gate.approved.f.sha(archive)==previous['encrypted_archive_sha256']
    original,changed=adapted()
    folder=gate.BASE/('clone69-'+uuid.uuid4().hex[:10]);folder.mkdir();gate.approved.f.backup.protect_private(folder)
    (folder/'probe.diff').write_text(''.join(difflib.unified_diff(original.splitlines(True),changed.splitlines(True),fromfile='retained-audited-clone-probe',tofile='schema69-clone-probe')),encoding='utf-8')
    backup=gate.approved.f.backup
    key=backup.dpapi((gate.approved.BASE/'backup-key-vault'/(backup_folder.name+'.dpapi')).read_bytes(),False)
    probe=make_probe(folder,time.monotonic()+900,artifact['image_id'],expected)
    status='FAIL'
    try:
        backup.restore(archive,key,folder,time.monotonic()+900,post_restore=probe)
        status='PASS_RETAINED_ACTUAL_COPY_LOCAL_SCHEMA69_UPGRADE'
    finally:
        record={'status':status,'source_sha256':artifact['source_sha256'],'image_id':artifact['image_id'],
            'archive_sha256':gate.approved.f.sha(archive),'facts':probe.facts,'provider_requests':0,'ssh_sessions':0,
            'live_data_changed':False,'identity':'disposable clone key; historical decryption not tested'}
        gate.approved.f.controller.save(folder/'result.json',record)
        print(json.dumps({'status':status,'folder':str(folder)}),flush=True)

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser();parser.add_argument('backup_folder',type=pathlib.Path);parser.add_argument('linux_folder',type=pathlib.Path)
    args=parser.parse_args();main(args.backup_folder,args.linux_folder)
