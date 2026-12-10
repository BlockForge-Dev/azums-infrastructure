"""Executed synthetic pg_custom -> AES-GCM/DPAPI -> native restore proof."""
from pathlib import Path
import hashlib,json,os,shutil,socket,subprocess,time,uuid
from common import ROOT,private,save,backup_utilities
from data_snapshot import columns,snapshot
from local_backup import capture_process

def main():
    folder=ROOT/'.local/rsg02'/('browser-rollout-backup-proof-'+uuid.uuid4().hex[:10]);folder.mkdir();private(folder)
    pg=Path(shutil.which('postgres') or '').parent;assert (pg/'initdb.exe').is_file()
    env={k:v for k,v in os.environ.items() if k.upper() in {'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','PATH','LOCALAPPDATA','APPDATA','USERPROFILE'}};env.update(PGCONNECT_TIMEOUT='2',PGCLIENTENCODING='UTF8')
    data=folder/'source-data';process=None;log=None;cleanup=None;receipt=None;status='FAIL_SYNTHETIC_BACKUP_RESTORE'
    def run(args,**kw):return subprocess.run(args,env=env,capture_output=True,timeout=90,**kw)
    def sql(text):
        result=run([str(pg/'psql.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','-d','azums_staging','-XqAt','-v','ON_ERROR_STOP=1'],input=("SET TIME ZONE 'UTC';\n"+text).encode())
        assert result.returncode==0,'synthetic source query failed'
        return result.stdout.decode().strip()
    try:
        assert run([str(pg/'initdb.exe'),'-D',str(data),'-U','fixture_dba','--auth-host=trust','--auth-local=trust','--no-locale','--encoding=UTF8','--no-instructions']).returncode==0
        with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
        log=(folder/'source-private.log').open('xb');process=subprocess.Popen([str(pg/'postgres.exe'),'-D',str(data),'-h','127.0.0.1','-p',str(port),'-c','max_connections=8','-c','shared_buffers=16MB','-c','max_wal_size=64MB','-c','min_wal_size=32MB'],env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        for _ in range(100):
            assert process.poll() is None
            if run([str(pg/'pg_isready.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','-d','postgres']).returncode==0:break
            time.sleep(.2)
        else:raise AssertionError('source fixture startup deadline')
        assert run([str(pg/'createdb.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','azums_staging']).returncode==0
        sql('CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY,description text NOT NULL,installed_on timestamptz NOT NULL DEFAULT now(),success boolean NOT NULL,checksum bytea NOT NULL,execution_time bigint NOT NULL);')
        for version,path in enumerate(sorted((ROOT/'migrations').glob('*.sql'))[:74],1):
            sql('BEGIN;'+path.read_text(encoding='utf-8')+"\nINSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES("+str(version)+",'synthetic prefix',true,decode('"+hashlib.sha384(path.read_bytes()).hexdigest()+"','hex'),0);COMMIT;")
        sql("INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');INSERT INTO organizations(id,name) VALUES('"+str(uuid.uuid4())+"','private synthetic backup fixture');")
        retained=columns(sql);expected={'columns':retained,'snapshot':snapshot(sql,retained)}
        crypto=backup_utilities().crypto_checks()
        dump=subprocess.Popen([str(pg/'pg_dump.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','-d','azums_staging','--format=custom','--no-owner','--no-acl'],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        receipt=capture_process(dump,folder/'encrypted-roundtrip',expected)
        assert receipt['status']=='PASS_SOURCE74_ENCRYPTED_BACKUP_AND_NATIVE_RESTORE' and snapshot(sql,retained)==expected['snapshot']
        assert receipt['restore_comparison_timezone']=='UTC'
        assert all(value is True or isinstance(value,int) and value>0 for value in crypto.values())
        status='PASS_EXECUTED_NATIVE_ENCRYPTED_SOURCE74_BACKUP_AND_RESTORE'
    finally:
        if process is not None and process.poll() is None:
            assert data.resolve().is_relative_to(folder.resolve());cleanup=run([str(pg/'pg_ctl.exe'),'-D',str(data),'stop','-m','fast','-w','-t','15']).returncode
            if process.poll() is None:process.terminate()
            process.wait(timeout=10)
        if log:log.close()
        save(folder/'result.json',{'status':status,'receipt':receipt,'source_cleanup_exit_code':cleanup,'provider_requests':0,'vps_sessions':0,'actual_staging_data_used':False})
        print(json.dumps({'status':status,'folder':str(folder),'cleanup':cleanup}))
    assert status.startswith('PASS_') and cleanup==0

if __name__=='__main__':main()
