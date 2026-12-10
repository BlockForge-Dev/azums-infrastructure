"""Accept a retained encrypted staging backup on an isolated local clone only.

Never connects to a VPS/provider. Never restores over staging. Ordinary runtime
mounts receive no migrator/operator credential, even for this disposable test.
"""
import argparse,hashlib,json,pathlib,secrets,subprocess,sys,time,uuid
ROOT=pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0,str(ROOT/'tools'))
import rsg02_encrypted_backup as backup
from rsg01_baseline import protect_private,sources
from rsg02_release import fingerprint,sha
BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960'
SOURCE='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
IMAGE='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'
NODE='node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9'

def make_probe(folder,deadline,expected_snapshot=None):
    facts={}
    def command(args,**kw):
        p=subprocess.run(args,capture_output=True,timeout=min(kw.pop('timeout',90),max(1,deadline-time.monotonic())),**kw)
        if p.returncode:raise RuntimeError('Isolated clone acceptance failed; no raw data or credentials emitted')
        return p
    def check(container,user,before):
        if expected_snapshot is not None:
            assert before['tables']==expected_snapshot['tables'] and before['sequences_sha256']==expected_snapshot['sequences_sha256']
        assert user=='azums_rsg02_restore'
        def sql(text,database='azums_staging'):
            return command(['docker','exec','-i',container,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U',user,'-d',database],input=text.encode()).stdout.decode().strip()
        sql('ALTER DATABASE azums_rsg02_restore RENAME TO azums_staging;','postgres')
        assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='45'
        columns=json.loads(sql("SELECT json_object_agg(tablename,columns) FROM (SELECT table_name AS tablename,json_agg(column_name ORDER BY ordinal_position) AS columns FROM information_schema.columns WHERE table_schema='public' AND table_name IN (SELECT tablename FROM pg_tables WHERE schemaname='public') GROUP BY table_name)x;"))
        sql((ROOT/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text(encoding='utf-8'))
        settings=folder/'private';settings.mkdir()
        for role in ['azums_staging_migrator','azums_staging_runtime']:
            secret=secrets.token_hex(32);sql(f"ALTER ROLE {role} PASSWORD '{secret}';")
            (settings/role).write_text(f'postgres://{role}:{secret}@127.0.0.1:5432/azums_staging')
        (settings/'identity_key').write_text(secrets.token_hex(32));(settings/'sandbox_token').write_text(secrets.token_hex(32))
        values={'AZUMS_ENV':'staging','AZUMS_BROWSER_ORIGIN':'https://staging.getazums.com','AZUMS_HOSTED_ORIGIN':'https://staging.getazums.com','AZUMS_TRUSTED_PROXY_IP':'172.29.45.10','AZUMS_API_BIND':'127.0.0.1:8080','AZUMS_MAIL_DELIVERY':'smtp','AZUMS_MAIL_RECIPIENTS':'restore-proof@example.invalid','AZUMS_IDENTITY_KEY_FILE':'/run/secrets/identity_key','AZUMS_SANDBOX_TOKEN_FILE':'/run/secrets/sandbox_token','AZUMS_NATIVE_WALLETS_ENABLED':'false','AZUMS_PAYSTACK_ENABLED':'false','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED':'false'}
        def args(principal):
            assert principal in ['azums_staging_migrator','azums_staging_runtime']
            result=['docker','run','--pull=never','--network','container:'+container,'--memory','384m','--cpus','0.5','--pids-limit','128','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=32m']
            for name in [principal,'identity_key','sandbox_token']:
                result+=['--mount',f'type=bind,source={settings/name},target=/run/secrets/{name},readonly']
            for k,v in {**values,'AZUMS_DATABASE_URL_FILE':'/run/secrets/'+principal}.items():result+=['-e',k+'='+v]
            return result
        for image in [IMAGE,NODE]:command(['docker','image','inspect',image])
        command(args('azums_staging_migrator')+['--rm',IMAGE,'azums-api','database-migrate'],timeout=120)
        assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='68'
        sql((ROOT/'infra/rsg02/staging-database-roles.grants.sql').read_text(encoding='utf-8')+(ROOT/'infra/rsg02/staging-runtime-tables.sql').read_text(encoding='utf-8')+'\nCOMMIT;')
        api='azums-foundation-clone-api-'+uuid.uuid4().hex[:10];running=False
        try:
            command(args('azums_staging_runtime')+['-d','--name',api,'--label','azums.test=foundation-clone-api',IMAGE,'azums-api']);running=True
            inspected=json.loads(command(['docker','inspect',api]).stdout)[0]
            assert inspected['Config']['User']=='10001:10001'
            destinations={m['Destination'] for m in inspected['Mounts']}
            assert '/run/secrets/azums_staging_runtime' in destinations
            assert not any('migrator' in n or 'operator' in n for n in destinations)
            script="for(let i=0;i<60;i++){try{const r=await fetch('http://127.0.0.1:8080/health/ready',{signal:AbortSignal.timeout(1000)});if(r.status===200){console.log('CLONE_READY');process.exit(0)}}catch{}await new Promise(r=>setTimeout(r,200))}process.exit(1)"
            answer=command(['docker','run','--pull=never','--rm','--network','container:'+container,'--read-only','--user','10001:10001','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',NODE,'node','--input-type=module','-e',script],timeout=60)
            assert answer.stdout.strip()==b'CLONE_READY'
            assert int(sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND usename='azums_staging_runtime';"))>=1
            quote=lambda v:'"'+v.replace('"','""')+'"'
            statements=['CREATE TEMP TABLE original_row_proof(name text,n bigint,h text);']
            for table,names in sorted(columns.items()):
                select=','.join(quote(n) for n in names);where=' WHERE version<=45' if table=='_sqlx_migrations' else ''
                statements.append("INSERT INTO original_row_proof SELECT '"+table.replace("'","''")+"',count(*),encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(t)::text,E'\\n' ORDER BY to_jsonb(t)::text COLLATE \"C\"),''),'UTF8')),'hex') FROM (SELECT "+select+' FROM public.'+quote(table)+where+')t;')
            statements.append("SELECT json_object_agg(name,json_build_object('rows',n,'sha256',h)) FROM original_row_proof;")
            projected=json.loads(sql('\n'.join(statements)));assert projected==before['tables'],'Original row projection changed'
            facts.update(migrations_before=45,migrations_after=68,original_tables_verified=len(projected),original_column_values_unchanged=True,prior_migration_journal_unchanged=True,actual_runtime='azums_staging_runtime',actual_readiness_http_status=200,runtime_mounts_exclude_migrator_operator=True,provider_settings_mounted=False,workers_started=False,host_ports_published=False,network='network-disabled PostgreSQL clone namespace')
        finally:
            if running:
                assert command(['docker','inspect','--format','{{index .Config.Labels "azums.test"}}',api]).stdout.strip()==b'foundation-clone-api'
                command(['docker','stop','--time','3',api]);command(['docker','rm',api])
        return facts
    check.facts=facts
    return check

def main(original):
    original=original.resolve()
    assert original.parent==BASE and original.name.startswith('staging-backup-')
    assert fingerprint(sources())==SOURCE
    previous=json.loads((original/'validation.json').read_text(encoding='utf-8'))
    assert previous['status']=='PASS_EXECUTED_STAGING_DATABASE_EXPORT_AND_LOCAL_RESTORE_ONLY'
    archive=original/'database.pgcustom.azenc';assert sha(archive)==previous['encrypted_archive_sha256']
    key=backup.dpapi((BASE/'backup-key-vault'/(original.name+'.dpapi')).read_bytes(),False)
    folder=BASE/('foundation-clone-'+uuid.uuid4().hex[:10]);folder.mkdir();protect_private(folder)
    deadline=time.monotonic()+900;facts={};status='FAIL';started=time.monotonic()
    check=make_probe(folder,deadline,previous['restore'])
    facts=check.facts
    try:
        backup.restore(archive,key,folder,deadline,post_restore=check)
        assert sha(archive)==previous['encrypted_archive_sha256'] and fingerprint(sources())==SOURCE
        status='PASS_LOCAL_ENCRYPTED_CLONE_UPGRADE_AND_RESTRICTED_STARTUP'
    finally:
        report={'status':status,'source_sha256':SOURCE,'image_id':IMAGE,'backup_directory':original.name,'encrypted_archive_sha256':sha(archive),'operator_sha256':sha(pathlib.Path(__file__)),'facts':facts,'elapsed_seconds':round(time.monotonic()-started,3),'provider_requests':0,'vps_used':False,'live_records_modified':False,'limitations':['Retained snapshot unless this is invoked on a separately approved fresh export.','Uses disposable identity secrets; historical account decryption/login remains untested.','No customer device, provider ownership or financial execution demonstrated.']}
        (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(json.dumps({'status':status,'result':(folder/'validation.json').relative_to(ROOT).as_posix()}),flush=True)
if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('backup_directory',type=pathlib.Path);main(parser.parse_args().backup_directory)
