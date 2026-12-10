"""Execute atomic rollout/rollback SQL in a disposable native PostgreSQL17."""
from pathlib import Path
import hashlib,json,os,secrets,shutil,socket,subprocess,time,uuid
from common import ROOT,private,save
from migration_sql import atomic_upgrade

def main():
    folder=ROOT/'.local/rsg02'/('browser-rollout-atomic-sql-'+uuid.uuid4().hex[:10]);folder.mkdir();private(folder)
    pg=Path(shutil.which('postgres') or '').parent;assert (pg/'initdb.exe').is_file()
    env={k:v for k,v in os.environ.items() if k.upper() in {'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','PATH','LOCALAPPDATA','APPDATA','USERPROFILE'}};env.update(PGCONNECT_TIMEOUT='2',PGCLIENTENCODING='UTF8')
    data=folder/'data';facts=[];process=None;log=None;cleanup=None;status='FAIL_ATOMIC_SCHEMA76_SQL'
    def run(command,**kwargs):return subprocess.run(command,env=env,capture_output=True,timeout=kwargs.pop('timeout',90),**kwargs)
    def sql(text,actor='fixture_dba',success=True):
        result=run([str(pg/'psql.exe'),'-h','127.0.0.1','-p',str(port),'-U',actor,'-d','azums_staging','-XqAt','-v','ON_ERROR_STOP=1'],input=text.encode())
        if success and result.returncode:(folder/('failure-'+uuid.uuid4().hex[:6]+'.stderr')).write_bytes(result.stderr);raise AssertionError('isolated SQL fixture failed; private diagnostics retained')
        if not success:assert result.returncode!=0,'rejection case unexpectedly passed'
        return result.stdout.decode().strip()
    def fact(name):facts.append({'check':name,'status':'PASS'})
    def snapshot():
        return sql("SELECT json_build_object('org',(SELECT json_agg(to_jsonb(x) ORDER BY id) FROM organizations x),'legacy',(SELECT json_agg(to_jsonb(x)-ARRAY['authorization_method','browser_public_key','browser_provisioning_method'] ORDER BY id) FROM native_wallet_enrollments x),'prefix',(SELECT json_agg(to_jsonb(x) ORDER BY version) FROM _sqlx_migrations x WHERE version<=74),'sequences',(SELECT json_agg(to_jsonb(x) ORDER BY sequencename) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public')x));")
    try:
        initial=run([str(pg/'initdb.exe'),'-D',str(data),'-U','fixture_dba','--auth-host=trust','--auth-local=trust','--no-locale','--encoding=UTF8','--no-instructions']);assert initial.returncode==0
        with socket.socket() as value:value.bind(('127.0.0.1',0));port=value.getsockname()[1]
        log=(folder/'postgres.log').open('wb');process=subprocess.Popen([str(pg/'postgres.exe'),'-D',str(data),'-h','127.0.0.1','-p',str(port),'-c','max_connections=8','-c','shared_buffers=16MB','-c','work_mem=1MB','-c','max_wal_size=64MB','-c','min_wal_size=32MB'],env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        for _ in range(100):
            assert process.poll() is None
            if run([str(pg/'pg_isready.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','-d','postgres']).returncode==0:break
            time.sleep(.2)
        else:raise AssertionError('owned native fixture startup deadline')
        assert run([str(pg/'createdb.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','azums_staging']).returncode==0
        sql('CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY,description text NOT NULL,installed_on timestamptz NOT NULL DEFAULT now(),success boolean NOT NULL,checksum bytea NOT NULL,execution_time bigint NOT NULL);')
        migrations=sorted((ROOT/'migrations').glob('*.sql'));assert len(migrations)==76
        for version,path in enumerate(migrations[:74],1):sql('BEGIN;'+path.read_text(encoding='utf-8')+"\nINSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES("+str(version)+",'retained fixture prefix',true,decode('"+hashlib.sha384(path.read_bytes()).hexdigest()+"','hex'),0);COMMIT;")
        org,user,legacy=[str(uuid.uuid4()) for _ in range(3)]
        sql("INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');INSERT INTO organizations(id,name) VALUES('"+org+"','retained synthetic record');INSERT INTO iam_users(id,email,display_name,password_hash) VALUES('"+user+"','fixture@example.invalid','Synthetic owner','unusable-password');INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state) VALUES('"+legacy+"','"+org+"','"+user+"','staging','retained_legacy','"+'1'*64+"','"+'2'*64+"','"+'3'*64+"','https://staging.getazums.com','awaiting_credential');")
        sql((ROOT/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text(encoding='utf-8'));before=snapshot();statement=atomic_upgrade(ROOT)
        sql(statement,'azums_staging_runtime',False);assert snapshot()==before;fact('ordinary_runtime_cannot_execute_atomic_migration')
        checksum=hashlib.sha384(migrations[73].read_bytes()).hexdigest();sql("UPDATE _sqlx_migrations SET checksum=decode(repeat('00',48),'hex') WHERE version=74;")
        sql(statement,'azums_staging_migrator',False);assert sql('SELECT max(version) FROM _sqlx_migrations;')=='74';fact('changed_source_journal_checksum_blocks_before_any_ddl')
        sql("UPDATE _sqlx_migrations SET checksum=decode('"+checksum+"','hex') WHERE version=74;");assert snapshot()==before
        sql(statement.replace('\nCOMMIT;','\nSELECT 1/0;\nCOMMIT;'),'azums_staging_migrator',False)
        assert sql('SELECT count(*)||\'|\'||max(version) FROM _sqlx_migrations;')=='74|74'
        assert sql("SELECT to_regclass('public.native_browser_wallet_registrations') IS NULL AND to_regclass('public.native_browser_oneoff_scopes') IS NULL;")=='t';assert snapshot()==before
        fact('failure_after_both_migrations_and_grants_rolls_back_to_exact74_without75_gap')
        sql(statement,'azums_staging_migrator');assert sql('SELECT count(*)||\'|\'||max(version) FROM _sqlx_migrations WHERE success;')=='76|76';assert snapshot()==before
        fact('successful_atomic74_to76_preserves_old_row_projections_prefix_and_sequences')
        assert sql('SELECT min(execution_time)>=0 FROM _sqlx_migrations WHERE version IN(75,76);')=='t';fact('new_sqlx_journal_uses_measured_nonnegative_elapsed_nanoseconds')
        for table in ['native_browser_oneoff_scopes','native_browser_oneoff_replies','native_browser_oneoff_resolutions']:
            assert sql("SELECT has_table_privilege(current_user,'public."+table+"','SELECT') AND NOT(has_table_privilege(current_user,'public."+table+"','INSERT') OR has_any_column_privilege(current_user,'public."+table+"','UPDATE') OR has_table_privilege(current_user,'public."+table+"','DELETE'));",'azums_staging_runtime')=='t'
        fact('atomic_grants_leave_all_new_browser_oneoff_tables_select_only_to_runtime')
        sql(statement,'azums_staging_migrator',False);assert sql('SELECT count(*) FROM _sqlx_migrations;')=='76' and snapshot()==before;fact('committed_migration_replay_rejected_without_overwrite')
        status='PASS_EXECUTED_ATOMIC_SCHEMA76_SQL'
    finally:
        if process is not None and process.poll() is None:
            assert data.resolve().is_relative_to(folder.resolve());cleanup=run([str(pg/'pg_ctl.exe'),'-D',str(data),'stop','-m','fast','-w','-t','15'],timeout=20).returncode
            if process.poll() is None:process.terminate()
            process.wait(timeout=10)
        if log:log.close()
        record={'status':status,'facts':facts,'cleanup_exit_code':cleanup,'provider_requests':0,'vps_sessions':0,'actual_staging_data_used':False,'sql_sha256':hashlib.sha256(atomic_upgrade(ROOT).encode()).hexdigest()};save(folder/'result.json',record);print(json.dumps({'status':status,'checks':len(facts),'folder':str(folder)}))
    assert status.startswith('PASS_') and cleanup==0
if __name__=='__main__':main()
