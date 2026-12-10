"""Actual Linux candidate/schema76 role acceptance in owned isolated fixtures.

Default inert. No real database, provider key, live service, port publication,
image pull, DNS, purchase or production action is available.
"""
from pathlib import Path
import argparse, hashlib, json, os, secrets, subprocess, time, uuid
import urllib.request
import remote_candidate as candidate
from grants import combined
from migration_sql import atomic_upgrade
from data_snapshot import snapshot as preserved_snapshot
PG='postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'
PRIVATE=['native_browser_oneoff_scopes','native_browser_oneoff_replies','native_browser_oneoff_resolutions']

def run(folder,image,closed,actual_staging_copy=False):
    accepted=candidate.validate(folder);candidate.client_config(folder);source=folder/'source'
    for identity in [image,closed]:
        assert identity.startswith('sha256:') and candidate.metadata(identity)['Config']['Labels']['com.azums.source-sha256']==accepted['source_fingerprint']
    candidate.metadata(PG)
    work=folder/('runtime-'+uuid.uuid4().hex[:10]);work.mkdir(mode=0o700)
    ident=uuid.uuid4().hex[:10];network='azums-browser76-fixture-'+ident;postgres=network+'-pg';label='com.azums.browser76.fixture'
    created=[];facts=[];status='FAIL_ISOLATED_LINUX_RUNTIME';network_created=False
    password=secrets.token_hex(32);secret=work/'postgres_password';secret.write_text(password);secret.chmod(0o444)
    def command(args,**kwargs):return candidate.command(args,**kwargs)
    def sql(statement,actor='fixture_dba',check=True):
        args=['docker','exec','-i',postgres,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U',actor,'-d','azums_staging']
        if check:return command(args,input=statement.encode()).stdout.decode().strip()
        try:return command(args,input=statement.encode()).returncode
        except subprocess.CalledProcessError as error:return error.returncode
    def snapshot(columns):
        return preserved_snapshot(sql,columns)
    def settings(actor):
        path=work/actor;path.mkdir(exist_ok=True);path.chmod(0o755);url=f'postgres://{actor}:{password}@{postgres}:5432/azums_staging'
        for name,value in [('database_url',url),('identity_key','11'*32),('sandbox_token','22'*32)]:
            file=path/name
            if not file.exists():file.write_text(value);file.chmod(0o444)
        return path
    def api_args(actor,selected,name=None):
        values={'AZUMS_ENV':'staging','AZUMS_API_BIND':'0.0.0.0:8080','AZUMS_BROWSER_ORIGIN':'https://staging.getazums.com','AZUMS_HOSTED_ORIGIN':'https://staging.getazums.com','AZUMS_TRUSTED_PROXY_IP':'172.29.45.10','AZUMS_MAIL_DELIVERY':'smtp','AZUMS_MAIL_RECIPIENTS':'support@getazums.com','AZUMS_DATABASE_URL_FILE':'/run/secrets/database_url','AZUMS_IDENTITY_KEY_FILE':'/run/secrets/identity_key','AZUMS_SANDBOX_TOKEN_FILE':'/run/secrets/sandbox_token','AZUMS_NATIVE_WALLETS_ENABLED':'false','AZUMS_BROWSER_WALLET_KEYS_ENABLED':'false','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED':'false','AZUMS_PAYSTACK_ENABLED':'false','AZUMS_LAB_ENABLED':'false','AZUMS_SIGNER_FIXTURE_ENABLED':'false'}
        args=['docker','run','--pull=never','--network',network,'--label',label+'='+ident,'--user','10001:10001','--memory','512m','--memory-swap','512m','--cpus','0.5','--pids-limit','128','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:rw,size=32m,mode=1777','--mount','type=bind,source='+str(settings(actor))+',target=/run/secrets,readonly']
        if name:args+=['--name',name,'--detach']
        else:args+=['--rm']
        for key,value in values.items():args+=['--env',key+'='+value]
        return args+[selected]
    def cli(actor,selected,args,tag,timeout=20):
        name=network+'-'+tag
        command(api_args(actor,selected,name)+args);created.append(name)
        outcome=command(['docker','wait',name],timeout=timeout)
        code=int(outcome.stdout.decode().strip())
        logs=command(['docker','logs','--tail','60',name]).stdout
        (work/(tag+'.log')).write_bytes(logs)
        command(['docker','rm','--volumes',name]);created.remove(name)
        return code
    def denied_start(actor,tag):
        assert cli(actor,image,[],tag)!=0,'privileged or leaked runtime unexpectedly started'
        facts.append({'check':tag,'status':'PASS'})
    def serve(selected,tag):
        name=network+'-'+tag;command(api_args('azums_staging_runtime',selected,name));created.append(name)
        inspect=json.loads(command(['docker','inspect',name]).stdout)[0];address=inspect['NetworkSettings']['Networks'][network]['IPAddress'];assert address
        opener=urllib.request.build_opener(urllib.request.ProxyHandler({}));deadline=time.monotonic()+20;ready=False
        while time.monotonic()<deadline:
            try:
                with opener.open('http://'+address+':8080/health/ready',timeout=1) as response:ready=response.status==200
                if ready:break
            except OSError:time.sleep(.2)
        assert ready,'actual candidate ready deadline exceeded'
        facts.append({'check':tag+'_actual_restricted_http_ready','status':'PASS','http_deadline_seconds':1,'startup_deadline_seconds':20})
        command(['docker','stop','--time','10',name]);command(['docker','rm','--volumes',name]);created.remove(name)
    try:
        command(['docker','network','create','--internal','--label',label+'='+ident,network]);network_created=True
        command(['docker','run','--detach','--pull=never','--name',postgres,'--label',label+'='+ident,'--network',network,'--user','999:999','--memory','768m','--memory-swap','768m','--cpus','0.5','--pids-limit','128','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/var/lib/postgresql/data:rw,size=1073741824,uid=999,gid=999,mode=0700','--tmpfs','/var/run/postgresql:rw,size=4m,uid=999,gid=999,mode=0777','--tmpfs','/tmp:rw,size=16m,mode=1777','--env','POSTGRES_USER=fixture_dba','--env','POSTGRES_DB=azums_staging','--env','POSTGRES_PASSWORD_FILE=/run/secrets/password','--mount','type=bind,source='+str(secret)+',target=/run/secrets/password,readonly',PG]);created.append(postgres)
        for _ in range(100):
            try:command(['docker','exec',postgres,'pg_isready','-U','fixture_dba','-d','azums_staging'],timeout=3);break
            except subprocess.CalledProcessError:time.sleep(.2)
        else:raise AssertionError('owned fixture database not ready')
        migrations=sorted((source/'migrations').glob('*.sql'));assert len(migrations)==76
        if actual_staging_copy:
            # Exact known source; read-only dump streamed into the newly owned
            # isolated container. No plaintext archive or live-record write.
            live=json.loads(command(['docker','inspect','azums-staging-postgres-1']).stdout)[0]
            assert live['Config']['Labels']['com.docker.compose.project']=='azums-staging' and live['Config']['Labels']['com.docker.compose.service']=='postgres'
            assert live['Image']=='sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675' and live['State']['Running']
            environment={k:v for k,v in os.environ.items() if k.upper() in {'PATH','HOME','LANG','LC_ALL','TMPDIR'}}
            environment.update(DOCKER_HOST='unix:///var/run/docker.sock',DOCKER_CONFIG=str(candidate.CLIENT_CONFIG))
            with (work/'private-dump.stderr').open('xb') as dump_error,(work/'private-restore.stderr').open('xb') as restore_error:
                dump=subprocess.Popen(['docker','exec','--env','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=120000 -c lock_timeout=5000','azums-staging-postgres-1','pg_dump','-U','azums_staging','-d','azums_staging','--format=custom','--no-owner','--no-acl','--lock-wait-timeout=5s'],env=environment,stdout=subprocess.PIPE,stderr=dump_error)
                restore=subprocess.Popen(['docker','exec','-i',postgres,'pg_restore','-U','fixture_dba','-d','azums_staging','--no-owner','--no-acl','--exit-on-error'],env=environment,stdin=dump.stdout,stdout=subprocess.DEVNULL,stderr=restore_error)
                dump.stdout.close()
                try:
                    assert restore.wait(timeout=180)==0 and dump.wait(timeout=10)==0,'private isolated staging restore failed'
                finally:
                    for process in [restore,dump]:
                        if process.poll() is None:process.kill();process.wait(timeout=10)
            assert sql("SELECT environment FROM azums_environment WHERE singleton;")=='staging'
            assert sql('SELECT count(*)||\'|\'||max(version)||\'|\'||count(*) FILTER(WHERE NOT success) FROM _sqlx_migrations;')=='74|74|0'
            facts.append({'check':'actual_staging_readonly_stream_restore_into_new_isolated_fixture','status':'PASS'})
        else:
            sql('CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY,description text NOT NULL,installed_on timestamptz NOT NULL DEFAULT now(),success boolean NOT NULL,checksum bytea NOT NULL,execution_time bigint NOT NULL);')
            for path in migrations[:74]:
                version=int(path.name[:4]);raw=path.read_bytes();sql('BEGIN;'+raw.decode()+"\nINSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES("+str(version)+",'fixture prefix',true,decode('"+hashlib.sha384(raw).hexdigest()+"','hex'),0);COMMIT;")
            sql("INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');INSERT INTO organizations(id,name) VALUES('"+str(uuid.uuid4())+"','retained synthetic schema74 organization');")
        columns=json.loads(sql("SELECT json_object_agg(table_name,columns) FROM(SELECT table_name,json_agg(column_name ORDER BY ordinal_position) columns FROM information_schema.columns WHERE table_schema='public' GROUP BY table_name)t;"));before=snapshot(columns)
        sql((source/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text())
        for actor in ['azums_staging_runtime','azums_staging_migrator','azums_staging_wallet_operator']:sql("ALTER ROLE "+actor+" PASSWORD '"+password+"';")
        # The same source-bound transaction is used for real rollout. Neither a
        # crash nor a statement error can leave an intermediate schema75 API gap.
        sql(atomic_upgrade(source),'azums_staging_migrator')
        assert sql('SELECT count(*)||\'|\'||max(version)||\'|\'||count(*) FILTER(WHERE NOT success) FROM _sqlx_migrations;')=='76|76|0'
        assert snapshot(columns)==before,'preexisting schema74 column values changed'
        facts.append({'check':'actual_restricted_migrator_74_to76_preserves_old_columns_and_journal_prefix','status':'PASS'})
        assert sql('SELECT current_user||\'|\'||session_user;','azums_staging_runtime')=='azums_staging_runtime|azums_staging_runtime'
        for table in PRIVATE:
            for privilege in ['INSERT','UPDATE','DELETE','TRUNCATE','TRIGGER']:
                assert sql("SELECT has_table_privilege(current_user,'public."+table+"','"+privilege+"');",'azums_staging_runtime')=='f'
            assert sql("SELECT has_any_column_privilege(current_user,'public."+table+"','UPDATE');",'azums_staging_runtime')=='f'
            sql('GRANT INSERT ON public.'+table+' TO azums_staging_runtime;');denied_start('azums_staging_runtime','startup_rejects_'+table+'_insert_leak');sql('REVOKE INSERT ON public.'+table+' FROM azums_staging_runtime;')
        sql('GRANT UPDATE(state) ON public.native_browser_oneoff_scopes TO azums_staging_runtime;')
        denied_start('azums_staging_runtime','startup_rejects_scope_column_update_leak')
        sql('REVOKE UPDATE(state) ON public.native_browser_oneoff_scopes FROM azums_staging_runtime;')
        for actor in ['fixture_dba','azums_staging_migrator','azums_staging_wallet_operator']:denied_start(actor,'normal_api_rejects_'+actor)
        serve(image,'candidate');serve(closed,'closed_recovery')
        assert snapshot(columns)==before and candidate.validate(folder)==accepted
        status='PASS_ACTUAL_SCHEMA76_LINUX_STARTUP_AND_AUTHORITY'
    finally:
        cleanup=[]
        for name in reversed(created):
            try:
                info=json.loads(command(['docker','inspect',name]).stdout)[0];assert info['Config']['Labels'].get(label)==ident
                command(['docker','rm','--force','--volumes',name]);cleanup.append({'name':name,'removed':True})
            except Exception:cleanup.append({'name':name,'removed':False})
        if network_created:
            try:command(['docker','network','rm',network]);cleanup.append({'network':network,'removed':True})
            except Exception:cleanup.append({'network':network,'removed':False})
        result={'status':status,'facts':facts,'cleanup':cleanup,'source_fingerprint':accepted['source_fingerprint'],'api_image':image,'closed_image':closed,'database_scope':'new internal isolated actual-data copy' if actual_staging_copy else 'new internal synthetic fixture only','actual_staging_data_tested':actual_staging_copy,'provider_requests':0,'live_service_changes':0}
        candidate.save(work/'result.json',result);print(json.dumps({'status':status,'result':str(work/'result.json'),'checks':len(facts)}),flush=True)
    assert status.startswith('PASS_') and all(row['removed'] for row in cleanup)

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--execute',action='store_true');parser.add_argument('--folder',type=Path);parser.add_argument('--image');parser.add_argument('--closed');parser.add_argument('--actual-staging-copy',action='store_true');args=parser.parse_args()
    if not args.execute:print(json.dumps({'status':'INERT_ISOLATED_SCHEMA76_RUNTIME','provider_requests':0,'service_changes':0}))
    else:
        assert args.folder and args.image and args.closed;run(args.folder,args.image,args.closed,args.actual_staging_copy)
