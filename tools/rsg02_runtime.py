"""Network-isolated release-image/migration checks; no providers or live data."""
from pathlib import Path
import argparse,hashlib,json,secrets,subprocess,time,uuid
from rsg02_release import ROOT,sha,write
NODE='node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9'
PG='postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'
def main(folder,prefix=40):
    folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
    ident=json.loads((folder/'checkpoint.json').read_text());backend=json.loads((folder/'backend-image.json').read_text());image=backend['image_id']
    assert backend['exit_code']==0 and backend['source_commit']==ident['checkpoint_commit']
    evidence=folder/('runtime-'+uuid.uuid4().hex[:8]);evidence.mkdir()
    runid=evidence.name;network='azums-rsg02-'+uuid.uuid4().hex[:8];db=network+'-pg';api=network+'-api';user='azums_rsg02'
    started=[];facts=[]
    def command(args,input=None,timeout=90,check=True):
        r=subprocess.run(args,input=input,capture_output=True,timeout=timeout)
        if check and r.returncode:
            (evidence/'last-command-error.log').write_bytes(r.stderr[:24000]);raise RuntimeError('local runtime command failed; inspect private log')
        return r
    def sql(statement,database=user):
        return command(['docker','exec','-i',db,'psql','-X','-q','-At','-v','ON_ERROR_STOP=1','-U',user,'-d',database],input=statement.encode()).stdout.decode().strip()
    def snapshot(database):
        return json.loads(sql("""CREATE TEMP TABLE rsg02_facts(name text,n bigint,digest text);
        DO $body$ DECLARE n text; BEGIN
        FOR n IN SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename LOOP
        EXECUTE format($q$ INSERT INTO pg_temp.rsg02_facts SELECT %L,count(*),encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(t)::text,E'\\n' ORDER BY to_jsonb(t)::text COLLATE "C"),''),'UTF8')),'hex') FROM public.%I t $q$,n,n);
        END LOOP; END $body$;
        SELECT json_object_agg(name,json_build_object('rows',n,'sha256',digest)) FROM pg_temp.rsg02_facts;""",database))
    def fact(name,start,**data):
        entry={'check':name,'status':'PASS','elapsed_seconds':round(time.perf_counter()-start,3),**data};facts.append(entry)
        write(evidence/'progress.json',{'facts':facts,'provider_requests':0});print(json.dumps(entry),flush=True)
    def launch(database):
        config=evidence/database;config.mkdir(exist_ok=True)
        (config/'database_url').write_text(f'postgres://{user}:{password}@{db}:5432/{database}')
        for name in ['identity_key','sandbox_token']:
            if not (config/name).exists():(config/name).write_text(secrets.token_hex(32))
        args=['docker','run','-d','--name',api,'--label','azums.test=rsg02-runtime','--network',network,'--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--memory','512m','--cpus','0.75','--pids-limit','128','--tmpfs','/tmp:size=32m','--mount','type=bind,source='+str(config)+',target=/run/secrets,readonly']
        values={'AZUMS_ENV':'staging','AZUMS_API_BIND':'0.0.0.0:8080','AZUMS_BROWSER_ORIGIN':'https://staging.getazums.com','AZUMS_HOSTED_ORIGIN':'https://staging.getazums.com','AZUMS_TRUSTED_PROXY_IP':'172.29.45.10','AZUMS_MAIL_DELIVERY':'smtp','AZUMS_MAIL_RECIPIENTS':'support@getazums.com','AZUMS_FAULTS_ENABLED':'false','AZUMS_LAB_ENABLED':'false','AZUMS_SIGNER_FIXTURE_ENABLED':'false','AZUMS_PAYSTACK_ENABLED':'false','AZUMS_DATABASE_URL_FILE':'/run/secrets/database_url','AZUMS_IDENTITY_KEY_FILE':'/run/secrets/identity_key','AZUMS_SANDBOX_TOKEN_FILE':'/run/secrets/sandbox_token'}
        for k,v in values.items():args+=['-e',k+'='+v]
        command(args+[image]);started.append(api)
        probe="""let ok=false;for(let i=0;i<40;i++){try{const r=await fetch('http://%s:8080/health/ready');if(r.status===200){console.log(JSON.stringify({ready_status:r.status,scope:'database_ready_only'}));ok=true;break}}catch{}await new Promise(r=>setTimeout(r,500))}if(!ok)process.exit(1);for(const path of ['/v1/sandbox/jobs','/site']){const r=await fetch('http://%s:8080'+path);if(r.status!==404)throw Error('Legacy fixture route present: '+path)}"""%(api,api)
        result=command(['docker','run','--rm','--network',network,'--memory','128m','--pids-limit','64',NODE,'node','--input-type=module','-e',probe],check=False,timeout=60)
        if result.returncode:
            (evidence/'api-start-error.log').write_bytes(command(['docker','logs','--tail','50',api],check=False).stdout)
            raise RuntimeError('candidate API not ready; inspect private startup log')
    def stop_api():
        command(['docker','stop','--time','10',api]);command(['docker','rm',api]);started.remove(api)
    password=secrets.token_hex(32);(evidence/'password').write_text(password)
    status='FAIL'
    try:
        start=time.perf_counter()
        command(['docker','network','create','--internal','--label','azums.test=rsg02-runtime',network])
        command(['docker','run','-d','--name',db,'--network',network,'--label','azums.test=rsg02-runtime','--memory','768m','--cpus','0.75','--pids-limit','128','-e','POSTGRES_USER='+user,'-e','POSTGRES_DB='+user,'-e','POSTGRES_PASSWORD_FILE=/run/secrets/password','--mount','type=bind,source='+str(evidence/'password')+',target=/run/secrets/password,readonly',PG]);started.append(db)
        deadline=time.monotonic()+60
        while command(['docker','exec',db,'pg_isready','-h','127.0.0.1','-U',user,'-d',user],check=False,timeout=8).returncode:
            assert time.monotonic()<deadline,'local PostgreSQL startup deadline';time.sleep(.3)
        sql('CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), success BOOLEAN NOT NULL, checksum BYTEA NOT NULL, execution_time BIGINT NOT NULL);')
        paths=sorted((folder/'checkpoint/migrations').glob('*.sql'));assert len(paths)==66
        for p in paths:
            version=int(p.name.split('_')[0])
            if version>prefix:break
            raw=p.read_bytes();description=p.stem.split('_',1)[1].replace('_',' ').replace("'","''")
            sql("BEGIN;\n"+raw.decode()+"\nINSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES ("+str(version)+",'"+description+"',true,decode('"+hashlib.sha384(raw).hexdigest()+"','hex'),0); COMMIT;")
        assert sql('SELECT count(*) FROM _sqlx_migrations')==str(prefix)
        prefix_tables=int(sql("SELECT count(*) FROM pg_tables WHERE schemaname='public'"))
        launch(user)
        assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success')=='66'
        fact(f'local_prefix_{prefix}_to_66',start,all_candidate_migrations_applied=True,seeded_prefix=prefix,seeded_prefix_tables=prefix_tables,actual_hosted_data_tested=False)
        stop_api()
        start=time.perf_counter()
        packet=json.loads((ROOT/'evidence/reliability/RSG-01/2026-11-21/56d13ddd2f251780/validation.json').read_text())
        validation=ROOT/packet['restore_validation'];prior=json.loads(validation.read_text());backup=validation.parent/'private-financial-backup.dump'
        assert prior['status']=='PASS' and sha(backup)==prior['backup_sha256']
        sql('CREATE DATABASE azums_release_restore;')
        with backup.open('rb') as source:
            r=subprocess.run(['docker','exec','-i',db,'pg_restore','-U',user,'-d','azums_release_restore','--no-owner','--exit-on-error'],stdin=source,capture_output=True,timeout=90)
        assert r.returncode==0,'accepted financial dump restore failed'
        restored=snapshot('azums_release_restore');assert len(restored)==214
        assert {k:{'rows':v['rows'],'sha256':v['sha256']} for k,v in restored.items()}==prior['snapshot']['tables']
        # The accepted direct-handler QA dump has no service environment row.
        # Initialize only this disposable clone's empty operational binding;
        # never relabel a database already assigned to another environment.
        assert restored['azums_environment']['rows']==0
        sql("INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');",'azums_release_restore')
        before=snapshot('azums_release_restore')
        assert all(before[n]==restored[n] for n in restored if n!='azums_environment')
        launch('azums_release_restore');after=snapshot('azums_release_restore');assert before==after,'candidate changed restored records'
        stop_api();launch('azums_release_restore');assert before==snapshot('azums_release_restore')
        fact('accepted_financial_restore_and_candidate_restart',start,all_214_public_tables_identical_after_controlled_clone_binding=True,restored_tables_match_original_backup_before_binding=True,expected_fixture_preparation='empty azums_environment initialized to staging in disposable clone only; existing bindings cannot change',backup_sha256=sha(backup),migrations=66,older_hosted_binary_rollback_tested=False)
        start=time.perf_counter();stop_api()
        deny=command(['docker','run','--rm','--network','none','-e','AZUMS_ENV=staging','-e','AZUMS_SANDBOX_TOKEN='+secrets.token_hex(32),'-e','AZUMS_DATABASE_URL=postgres://127.0.0.1/invalid','-e','AZUMS_FAULTS_ENABLED=true',image],check=False,timeout=20)
        assert deny.returncode!=0 and b'invalid_configuration' in deny.stdout+deny.stderr
        fact('staging_fixture_startup_rejected_without_network',start,exit_code=deny.returncode)
        status='PASS_EXECUTED_LOCAL_IMAGE_AND_MIGRATION_CHECKS'
    finally:
        for name in reversed(started):
            try:command(['docker','stop','--time','10',name],timeout=30)
            except Exception:pass
        write(evidence/'validation.json',{'status':status,'operation':runid,'source_commit':ident['checkpoint_commit'],'backend_image_id':image,'seeded_prefix':prefix,'operator_sha256':sha(Path(__file__)),'facts':facts,'provider_requests':0,'network':'internal; no published ports','real_funds_moved':False,'vps_used':False,'limitations':[f'Prefix {prefix} is seeded from source in a disposable local database, not from hosted customer data.','Candidate restart preserves restored financial records; older hosted application rollback compatibility remains untested.','Health and row preservation do not verify historical user-record decryption or customer login. Actual hosted identity keys must be preserved independently.','No off-VPS encrypted backup or production RPO/RTO certification.']})
    print(json.dumps({'status':status,'folder':str(evidence.relative_to(ROOT))}),flush=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=Path);p.add_argument('--prefix',type=int,choices=[40,45],default=40);a=p.parse_args();main(a.folder,a.prefix)
