"""Exercise actual Rust startup/migrator in isolated local PostgreSQL only."""
import argparse,hashlib,json,os,re,secrets,socket,subprocess,time,uuid
from pathlib import Path
from urllib.request import urlopen
from rsg01_baseline import protect_private
from rsg02_release import ROOT,sha,write
from rsg02_encrypted_backup import PG

def main(base):
    base=base.resolve();assert base.is_relative_to(ROOT/'.local/rsg02')
    folder=base/('database-authority-'+uuid.uuid4().hex[:10]);folder.mkdir();protect_private(folder)
    binary=ROOT/'target/debug/azums-api.exe';assert binary.is_file()
    name='azums-database-authority-'+uuid.uuid4().hex[:10];admin='azums_dba_local';database='azums_staging'
    deadline=time.monotonic()+900;started=time.monotonic();created=False;child=None;facts=[];status='FAIL'
    def command(args,check=True,**kwargs):
        p=subprocess.run(args,capture_output=True,timeout=min(kwargs.pop('timeout',60),max(1,deadline-time.monotonic())),**kwargs)
        if check and p.returncode:
            (folder/'failure.stderr').write_bytes(p.stderr);(folder/'failure.stdout').write_bytes(p.stdout)
            raise RuntimeError('isolated database-authority check failed; private details retained')
        return p
    def sql(text,principal=admin,check=True):
        return command(['docker','exec','-i',name,'psql','-XqAt','-v','ON_ERROR_STOP=1','-v','VERBOSITY=sqlstate','-U',principal,'-d',database],input=text.encode(),check=check)
    def fact(label):facts.append({'check':label,'status':'PASS'})
    def digest():return sql("SELECT encode(sha256(convert_to((SELECT jsonb_agg(to_jsonb(o) ORDER BY id)::text FROM organizations o),'UTF8')),'hex');").stdout.strip()
    password=secrets.token_hex(32);(folder/'admin-password').write_text(password)
    with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
    with socket.socket() as s:s.bind(('127.0.0.1',0));api_port=s.getsockname()[1]
    allowed={'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','PATH','LOCALAPPDATA','APPDATA','USERPROFILE'}
    env={k:v for k,v in os.environ.items() if k.upper() in allowed}
    env.update(AZUMS_ENV='staging',AZUMS_BROWSER_ORIGIN='https://staging.getazums.com',AZUMS_HOSTED_ORIGIN='https://staging.getazums.com',AZUMS_TRUSTED_PROXY_IP='172.29.45.10',AZUMS_MAIL_DELIVERY='smtp',AZUMS_MAIL_RECIPIENTS='qa@example.test',AZUMS_API_BIND='127.0.0.1:'+str(api_port))
    for key,value in [('AZUMS_IDENTITY_KEY',secrets.token_hex(32)),('AZUMS_SANDBOX_TOKEN',secrets.token_hex(32))]:
        path=folder/(key.lower()+'.secret');path.write_text(value);env[key+'_FILE']=str(path)
    credentials={}
    def environment(principal):
        e=env.copy();e['AZUMS_DATABASE_URL_FILE']=str(credentials[principal]);return e
    def cli(label,principal,args=(),success=True):
        p=command([str(binary),*args],check=False,env=environment(principal),timeout=20)
        (folder/(label+'.stdout')).write_bytes(p.stdout);(folder/(label+'.stderr')).write_bytes(p.stderr)
        assert (p.returncode==0)==success,'unexpected CLI outcome: '+label
        fact(label);return p
    try:
        command(['docker','run','--pull=never','-d','--name',name,'--label','azums.test=database-authority','--memory','1g','--cpus','1','--pids-limit','128','-p',f'127.0.0.1:{port}:5432','-e','POSTGRES_USER='+admin,'-e','POSTGRES_DB='+database,'-e','POSTGRES_PASSWORD_FILE=/run/secrets/admin-password','--mount',f'type=bind,source={folder/"admin-password"},target=/run/secrets/admin-password,readonly',PG]);created=True
        for _ in range(100):
            p=command(['docker','exec',name,'sh','-c','test "$(cat /proc/1/comm)" = postgres && pg_isready -U "$POSTGRES_USER" -d "$POSTGRES_DB"'],check=False,timeout=10)
            if p.returncode==0:break
            time.sleep(.3)
        else:raise RuntimeError('isolated PostgreSQL startup failed')
        migrations=sorted((ROOT/'migrations').glob('*.sql'));assert len(migrations)==75
        journal="CREATE TABLE public._sqlx_migrations(version bigint PRIMARY KEY,description text NOT NULL,installed_on timestamptz NOT NULL DEFAULT now(),success boolean NOT NULL,checksum bytea NOT NULL,execution_time bigint NOT NULL);"
        sql(journal)
        for version,path in enumerate(migrations[:45],1):
            sql('BEGIN;\n'+path.read_text()+f"\nINSERT INTO public._sqlx_migrations(version,description,success,checksum,execution_time) VALUES({version},'isolated source',true,decode('{hashlib.sha384(path.read_bytes()).hexdigest()}','hex'),0);\nCOMMIT;")
        sql("INSERT INTO public.azums_environment(singleton,environment) VALUES(true,'staging'); INSERT INTO organizations(id,name) VALUES('00000000-0000-0000-0000-000000009901','Isolated retained organization');")
        before=digest();sql((ROOT/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text());fact('bootstrap_preserves_staging_schema45_record')
        for role in [admin,'azums_staging_runtime','azums_staging_migrator','azums_staging_wallet_operator']:
            secret=password if role==admin else secrets.token_hex(32)
            if role!=admin:sql(f"ALTER ROLE {role} PASSWORD '{secret}';")
            path=folder/(role+'.url');path.write_text(f'postgres://{role}:{secret}@127.0.0.1:{port}/{database}');credentials[role]=path
        cli('ordinary_startup_does_not_migrate_schema45','azums_staging_runtime',success=False)
        assert sql('SELECT count(*) FROM public._sqlx_migrations;').stdout.strip()==b'45'
        cli('runtime_cannot_be_migrator','azums_staging_runtime',('database-migrate',),False)
        cli('explicit_restricted_migrator_45_to_68','azums_staging_migrator',('database-migrate',))
        assert sql('SELECT count(*) FROM public._sqlx_migrations WHERE success;').stdout.strip()==b'75' and digest()==before
        sql((ROOT/'infra/rsg02/staging-database-roles.grants.sql').read_text()+(ROOT/'infra/rsg02/staging-runtime-tables.sql').read_text()+'\nCOMMIT;')
        for role in [admin,'azums_staging_migrator','azums_staging_wallet_operator']:
            cli('ordinary_server_rejects_'+role,role,success=False)
        cli('runtime_cannot_use_wallet_operator_command','azums_staging_runtime',('provider-oneoff','status','f1577464-b68b-43c1-abc2-da162d1b7f17'),False)
        cli('ordinary_runtime_runs_timeout_watchdog_without_operator_credential','azums_staging_runtime',('provider-oneoff','watchdog'))
        cli('operator_credential_cannot_enter_ordinary_timeout_worker','azums_staging_wallet_operator',('provider-oneoff','watchdog'),False)
        sql('UPDATE public.turnkey_oneoff_creations SET provider_activity=provider_activity,provider_child=provider_child,result_sha256=result_sha256 WHERE false;','azums_staging_wallet_operator')
        fact('operator_has_only_required_resolution_column_permissions')
        for table in ['native_wallet_enrollments','native_wallet_accounts','native_transfers','iam_users','iam_memberships']:
            assert sql(f"SELECT has_table_privilege(current_user,'public.{table}','INSERT') OR has_table_privilege(current_user,'public.{table}','UPDATE') OR has_table_privilege(current_user,'public.{table}','DELETE');",'azums_staging_wallet_operator').stdout.strip()==b'f'
        fact('operator_cannot_change_customer_enrollment_accounts_transfers_or_identity')
        sql("INSERT INTO iam_users(id,email,display_name,password_hash) VALUES('00000000-0000-0000-0000-000000009902','authority-owner@example.test','Local fixture','unusable-test-hash'); INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,state,closed_at) VALUES('00000000-0000-0000-0000-000000009904','00000000-0000-0000-0000-000000009901','00000000-0000-0000-0000-000000009902','00000000-0000-0000-0000-000000009903','ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','ISOLATED authority status fixture','{}',repeat('0',64),'[]',repeat('0',64),clock_timestamp()-interval '20 minutes',clock_timestamp()-interval '10 minutes','expired',clock_timestamp());")
        cli('separate_operator_can_read_closed_status_without_provider_calls','azums_staging_wallet_operator',('provider-oneoff','status','00000000-0000-0000-0000-000000009904'))
        # Same journal mutation is sampled before/after each denied startup.
        for label,mutate,restore in [
            ('dirty_journal',"UPDATE public._sqlx_migrations SET success=false WHERE version=75;","UPDATE public._sqlx_migrations SET success=true WHERE version=75;"),
            ('changed_checksum',"UPDATE public._sqlx_migrations SET checksum=decode(repeat('00',48),'hex') WHERE version=75;",f"UPDATE public._sqlx_migrations SET checksum=decode('{hashlib.sha384(migrations[-1].read_bytes()).hexdigest()}','hex') WHERE version=75;"),
            ('future_revision',"INSERT INTO public._sqlx_migrations(version,description,success,checksum,execution_time) VALUES(999,'isolated future',true,decode(repeat('00',48),'hex'),0);","DELETE FROM public._sqlx_migrations WHERE version=999;"),
        ]:
            sql(mutate);snapshot=sql("SELECT encode(sha256(convert_to(jsonb_agg(to_jsonb(m) ORDER BY version)::text,'UTF8')),'hex') FROM public._sqlx_migrations m;").stdout
            cli('startup_rejects_'+label,'azums_staging_runtime',success=False)
            assert snapshot==sql("SELECT encode(sha256(convert_to(jsonb_agg(to_jsonb(m) ORDER BY version)::text,'UTF8')),'hex') FROM public._sqlx_migrations m;").stdout
            sql(restore)
        sql('GRANT INSERT ON public.turnkey_continuation_approvals TO azums_staging_runtime;')
        cli('startup_rejects_operator_write_leak','azums_staging_runtime',success=False)
        sql('REVOKE INSERT ON public.turnkey_continuation_approvals FROM azums_staging_runtime;')
        # Verify the ordinary executable actually serves using this principal.
        log=(folder/'normal-api.log').open('wb')
        try:
            child=subprocess.Popen([str(binary)],env=environment('azums_staging_runtime'),stdout=log,stderr=log)
            until=min(deadline,time.monotonic()+20)
            while time.monotonic()<until:
                if child.poll() is not None:raise RuntimeError('restricted API exited; inspect private log')
                try:
                    with urlopen(f'http://127.0.0.1:{api_port}/health/ready',timeout=1) as response:
                        if response.status==200:break
                except OSError:time.sleep(.2)
            else:raise RuntimeError('restricted API health deadline exceeded')
            count=int(sql("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND usename='azums_staging_runtime';").stdout)
            assert count>=1;fact('actual_api_starts_and_serves_with_separate_runtime_identity')
        finally:
            if child and child.poll() is None:child.terminate();child.wait(timeout=10)
            log.close();child=None
        assert digest()==before;fact('startup_and_failures_preserve_original_record')
        roles=sql("SELECT count(*) FROM pg_roles WHERE rolname IN ('azums_staging_runtime','azums_staging_wallet_operator') AND NOT(rolsuper OR rolcreatedb OR rolcreaterole OR rolreplication OR rolbypassrls OR rolinherit);").stdout.strip();assert roles==b'2'
        fact('runtime_operator_have_no_superuser_or_inherited_authority');status='PASS_LOCAL_DATABASE_AUTHORITY_AND_ACTUAL_STARTUP'
    finally:
        if child and child.poll() is None:child.terminate();child.wait(timeout=10)
        if created:
            assert command(['docker','inspect','--format','{{index .Config.Labels "azums.test"}}',name]).stdout.strip()==b'database-authority'
            command(['docker','stop','--time','5',name]);command(['docker','rm','-v',name])
        write(folder/'validation.json',{'status':status,'facts':facts,'binary_sha256':sha(binary),'tool_sha256':sha(Path(__file__)),'elapsed_seconds':round(time.monotonic()-started,3),'provider_requests':0,'vps_used':False,'wallets_created':0,'live_databases_changed':False,'scope':'isolated synthetic PostgreSQL and loopback API only'})
        print(json.dumps({'status':status,'result':str((folder/'validation.json').relative_to(ROOT))}),flush=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('base',type=Path);main(p.parse_args().base)
