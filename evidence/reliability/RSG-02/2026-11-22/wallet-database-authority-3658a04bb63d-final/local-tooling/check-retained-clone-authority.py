"""Check the new image against the already approved encrypted staging copy, locally."""
import json,os,pathlib,secrets,subprocess,sys,time,uuid
ROOT=pathlib.Path.cwd().resolve();BASE=pathlib.Path(__file__).resolve().parent;sys.path.insert(0,str(ROOT/'tools'))
import rsg02_encrypted_backup as backup
from rsg01_baseline import protect_private,sources
from rsg02_release import sha,write,fingerprint

def main():
    candidate=BASE/'wallet-linux-3658a04bb63d';image=json.loads((candidate/'release-image.json').read_text())
    assert fingerprint(sources())==image['source_sha256']
    original=BASE/'staging-backup-f708bb0be9';prior=json.loads((original/'validation.json').read_text())
    archive=original/'database.pgcustom.azenc'
    assert prior['status']=='PASS_EXECUTED_STAGING_DATABASE_EXPORT_AND_LOCAL_RESTORE_ONLY' and sha(archive)==prior['encrypted_archive_sha256']
    key=backup.dpapi((BASE/'backup-key-vault/staging-backup-f708bb0be9.dpapi').read_bytes(),False)
    folder=BASE/('retained-clone-authority-'+uuid.uuid4().hex[:10]);folder.mkdir();protect_private(folder)
    deadline=time.monotonic()+900;facts={};status='FAIL'
    def command(args,**kw):
        p=subprocess.run(args,capture_output=True,timeout=min(kw.pop('timeout',90),max(1,deadline-time.monotonic())),**kw)
        assert p.returncode==0,'Isolated retained-copy check failed; no raw records or credentials emitted'
        return p
    def probe(container,user,before):
        assert before['tables']==prior['restore']['tables'] and before['sequences_sha256']==prior['restore']['sequences_sha256']
        def sql(text,db='azums_staging'):
            return command(['docker','exec','-i',container,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U',user,'-d',db],input=text.encode()).stdout.decode().strip()
        assert user=='azums_rsg02_restore'
        sql('ALTER DATABASE azums_rsg02_restore RENAME TO azums_staging;','postgres')
        assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='45'
        columns=json.loads(sql("SELECT json_object_agg(tablename,columns) FROM (SELECT table_name AS tablename,json_agg(column_name ORDER BY ordinal_position) AS columns FROM information_schema.columns WHERE table_schema='public' AND table_name IN (SELECT tablename FROM pg_tables WHERE schemaname='public') GROUP BY table_name)x;"))
        sql((ROOT/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text())
        settings=folder/'settings';settings.mkdir()
        for role in ['azums_staging_migrator','azums_staging_runtime']:
            password=secrets.token_hex(32);sql(f"ALTER ROLE {role} PASSWORD '{password}';")
            (settings/role).write_text(f'postgres://{role}:{password}@127.0.0.1:5432/azums_staging')
        (settings/'identity').write_text(secrets.token_hex(32));(settings/'token').write_text(secrets.token_hex(32))
        values={'AZUMS_ENV':'staging','AZUMS_BROWSER_ORIGIN':'https://staging.getazums.com','AZUMS_HOSTED_ORIGIN':'https://staging.getazums.com','AZUMS_TRUSTED_PROXY_IP':'172.29.45.10','AZUMS_API_BIND':'127.0.0.1:8080','AZUMS_MAIL_DELIVERY':'smtp','AZUMS_MAIL_RECIPIENTS':'restore-proof@example.invalid','AZUMS_IDENTITY_KEY_FILE':'/run/secrets/identity','AZUMS_SANDBOX_TOKEN_FILE':'/run/secrets/token','AZUMS_DATABASE_URL_FILE':'/run/secrets/azums_staging_migrator','AZUMS_NATIVE_WALLETS_ENABLED':'false','AZUMS_PAYSTACK_ENABLED':'false'}
        args=['docker','run','--pull=never','--rm','--network','container:'+container,'--memory','384m','--cpus','0.5','--pids-limit','128','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=32m','--mount','type=bind,source='+str(settings)+',target=/run/secrets,readonly']
        for k,v in values.items():args+=['-e',k+'='+v]
        command(args+[image['image_id'],'azums-api','database-migrate'],timeout=120)
        assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='68'
        sql((ROOT/'infra/rsg02/staging-database-roles.grants.sql').read_text()+(ROOT/'infra/rsg02/staging-runtime-tables.sql').read_text()+'\nCOMMIT;')
        statements=['CREATE TEMP TABLE original_row_proof(name text,n bigint,h text);']
        quote=lambda s:'"'+s.replace('"','""')+'"'
        for table,names in sorted(columns.items()):
            selection=','.join(quote(n) for n in names);where=' WHERE version<=45' if table=='_sqlx_migrations' else ''
            statements.append("INSERT INTO original_row_proof SELECT '"+table.replace("'","''")+"',count(*),encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(t)::text,E'\\n' ORDER BY to_jsonb(t)::text COLLATE \"C\"),''),'UTF8')),'hex') FROM (SELECT "+selection+' FROM public.'+quote(table)+where+')t;')
        statements.append("SELECT json_object_agg(name,json_build_object('rows',n,'sha256',h)) FROM original_row_proof;")
        projected=json.loads(sql('\n'.join(statements)))
        assert projected==before['tables'],'Existing record projection changed; no live rollout is permitted'
        runtime_args=args.copy();position=runtime_args.index('AZUMS_DATABASE_URL_FILE=/run/secrets/azums_staging_migrator');runtime_args[position]='AZUMS_DATABASE_URL_FILE=/run/secrets/azums_staging_runtime'
        # Timeout worker is finite and verifies exact schema and actual runtime authority.
        command(runtime_args+[image['image_id'],'azums-api','provider-oneoff','watchdog'],timeout=30)
        facts.update(schema_before=45,schema_after=68,original_tables_verified=len(projected),all_original_column_values_unchanged=True,prior_migration_checksums_unchanged=True,restricted_migrator_and_runtime_executed=True,provider_settings_mounted=False,api_or_financial_workers_started=False,network='disabled PostgreSQL namespace',historical_identity_decryption=False)
        return facts
    try:
        backup.restore(archive,key,folder,deadline,post_restore=probe)
        assert sha(archive)==prior['encrypted_archive_sha256']
        status='PASS_RETAINED_ACTUAL_COPY_MIGRATION_45_TO_68_RESTRICTED_AUTHORITY'
    finally:
        write(folder/'validation.json',{'status':status,'source_sha256':image['source_sha256'],'image_id':image['image_id'],'historical_encrypted_backup_sha256':sha(archive),'facts':facts,'provider_requests':0,'new_vps_access':False,'new_data_export':False,'live_records_modified':False,'operator_sha256':sha(pathlib.Path(__file__)),'limits':['Existing approved historical backup, not a new quiesced staging snapshot.','Identity key replaced with a disposable key; historical customer/session decryption is not tested.','No providers, user passkeys or genuine wallet creation tested.']})
        print(json.dumps({'status':status,'result':(folder/'validation.json').relative_to(ROOT).as_posix()}),flush=True)
if __name__=='__main__':main()
