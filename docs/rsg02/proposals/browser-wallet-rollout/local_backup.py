"""Fresh stream encryption + native isolated restore. No SSH client/provider calls.

Root creates the one pinned transport process and calls capture_process(process,
folder, expected). Only its stdout is treated as pg_custom bytes. A timer bounds
and terminates only that supplied owned transport; no shell/ambient credentials.
"""
from pathlib import Path
import hashlib,json,os,secrets,shutil,socket,subprocess,threading,time,uuid
from common import ROOT,private,save,sha,backup_utilities
from data_snapshot import snapshot

def restored_snapshot(sql,original_columns):
    # Match staging's UTC serialization, independent of the Windows cluster's
    # local timezone. Keep the complete old-column hash comparison unchanged.
    return snapshot(lambda statement:sql("SET TIME ZONE 'UTC';\n"+statement),original_columns)

def native_restore(archive,key,folder,expected,limit_seconds=300):
    assert 0<limit_seconds<=600
    utilities=backup_utilities();pg=Path(shutil.which('postgres') or '').parent
    assert (pg/'initdb.exe').is_file() and (pg/'pg_restore.exe').is_file()
    env={k:v for k,v in os.environ.items() if k.upper() in {'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','PATH','LOCALAPPDATA','APPDATA','USERPROFILE'}}
    env.update(PGCONNECT_TIMEOUT='2',PGCLIENTENCODING='UTF8');deadline=time.monotonic()+limit_seconds
    data=folder/'restore-data';process=None;cleanup=None;log=None
    def run(args,**kw):
        remaining=deadline-time.monotonic();assert remaining>0
        return subprocess.run(args,env=env,capture_output=True,timeout=min(60,remaining),**kw)
    def sql(statement):
        result=run([str(pg/'psql.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','-d','azums_staging','-XqAt','-v','ON_ERROR_STOP=1'],input=statement.encode())
        assert result.returncode==0,'private isolated restore SQL failed'
        return result.stdout.decode().strip()
    try:
        assert run([str(pg/'initdb.exe'),'-D',str(data),'-U','fixture_dba','--auth-host=trust','--auth-local=trust','--no-locale','--encoding=UTF8','--no-instructions']).returncode==0
        with socket.socket() as sock:sock.bind(('127.0.0.1',0));port=sock.getsockname()[1]
        log=(folder/'restore-private.log').open('xb')
        process=subprocess.Popen([str(pg/'postgres.exe'),'-D',str(data),'-h','127.0.0.1','-p',str(port),'-c','max_connections=8','-c','shared_buffers=32MB','-c','work_mem=2MB','-c','max_wal_size=128MB','-c','min_wal_size=32MB'],env=env,stdout=log,stderr=subprocess.STDOUT,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        for _ in range(100):
            assert process.poll() is None
            if run([str(pg/'pg_isready.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','-d','postgres']).returncode==0:break
            time.sleep(.2)
        else:raise AssertionError('owned restore startup deadline')
        assert run([str(pg/'createdb.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','azums_staging']).returncode==0
        # Fully authenticate before launching pg_restore; a corrupt archive must
        # not feed any bytes to the database process.
        with archive.open('rb') as source:utilities.decrypt_pass(source,key)
        with (folder/'restore-private.stderr').open('xb') as errors:
            restore=subprocess.Popen([str(pg/'pg_restore.exe'),'-h','127.0.0.1','-p',str(port),'-U','fixture_dba','-d','azums_staging','--no-owner','--no-acl','--exit-on-error'],env=env,stdin=subprocess.PIPE,stdout=subprocess.DEVNULL,stderr=errors)
            timer=threading.Timer(max(.1,deadline-time.monotonic()),restore.kill);timer.start()
            try:
                with archive.open('rb') as source:restored=utilities.verified_decrypt(source,key,restore.stdin)
                restore.stdin.close();assert restore.wait(timeout=max(.1,deadline-time.monotonic()))==0,'private restore failed'
            finally:
                timer.cancel()
                if restore.poll() is None:restore.kill();restore.wait(timeout=10)
        assert sql("SELECT environment FROM azums_environment WHERE singleton;")=='staging'
        assert sql("SELECT count(*)||'|'||max(version)||'|'||count(*) FILTER(WHERE NOT success) FROM _sqlx_migrations;")=='74|74|0'
        actual=restored_snapshot(sql,expected['columns']);assert actual==expected['snapshot'],'authenticated archive differs from exact quiesced source74 projection'
        return {'status':'PASS_AUTHENTICATED_NATIVE_SCHEMA74_RESTORE','export':restored,'all_source74_row_projections_preserved':True,'journal_and_sequences_preserved':True,'restore_comparison_timezone':'UTC','expected_snapshot_sha256':hashlib.sha256(json.dumps(expected,sort_keys=True,separators=(',',':')).encode()).hexdigest()}
    finally:
        if process is not None and process.poll() is None:
            assert data.resolve().is_relative_to(folder.resolve()) and data.name=='restore-data'
            stopped=subprocess.run([str(pg/'pg_ctl.exe'),'-D',str(data),'stop','-m','fast','-w','-t','15'],env=env,capture_output=True,timeout=20);cleanup=stopped.returncode
            if process.poll() is None:process.terminate()
            process.wait(timeout=10)
        if log:log.close()
        save(folder/'restore-cleanup.json',{'exit_code':cleanup,'data_root':str(data),'only_owned_cluster_targeted':True})
        assert cleanup==0,'owned native restore cleanup failed'

def capture_process(process,folder,expected):
    folder=Path(folder).resolve();assert folder.is_relative_to((ROOT/'.local/rsg02').resolve()) and not folder.exists()
    folder.mkdir();private(folder);assert process.stdout is not None
    utilities=backup_utilities();key=secrets.token_bytes(32)
    vault=folder/'key-vault';vault.mkdir();private(vault);keypath=vault/'archive-key.dpapi';keypath.write_bytes(utilities.dpapi(key,True))
    assert utilities.dpapi(keypath.read_bytes(),False)==key
    archive=folder/'database.pgcustom.azenc';timer=threading.Timer(180,process.kill);timer.start()
    errors=hashlib.sha256()
    def drain():
        if process.stderr is not None:
            for part in iter(lambda:process.stderr.read(65536),b''):errors.update(part)
    thread=threading.Thread(target=drain,daemon=True);thread.start()
    status='FAIL_ENCRYPTED_SOURCE74_BACKUP';result=None
    try:
        with archive.open('xb') as sink:export=utilities.encrypt(process.stdout,sink,key,limit=256*2**20);sink.flush();os.fsync(sink.fileno())
        assert process.wait(timeout=5)==0,'export failed or uncertain; never automatically retry'
        thread.join(timeout=5);assert not thread.is_alive()
        assert export['plaintext_bytes']>5
        with archive.open('rb') as source:assert utilities.decrypt_pass(source,key)==export
        result=native_restore(archive,key,folder,expected)
        assert result['export']==export
        status='PASS_SOURCE74_ENCRYPTED_BACKUP_AND_NATIVE_RESTORE'
        receipt={**result,'status':status,'encrypted_archive_sha256':sha(archive),'encrypted_archive_bytes':archive.stat().st_size,'key_protection':'Windows DPAPI CurrentUser','transport_stderr_sha256':errors.hexdigest(),'provider_requests':0}
        save(folder/'backup-receipt.json',receipt);return receipt
    finally:
        timer.cancel()
        if process.poll() is None:process.kill();process.wait(timeout=10)
        record={'status':status,'encrypted_archive_sha256':sha(archive) if archive.exists() else None,'result':result,'provider_requests':0}
        save(folder/'result.json',record)

if __name__=='__main__':print(json.dumps({'status':'INERT_IMPORT_ONLY_ROOT_TRANSPORT_ADAPTER','provider_requests':0,'vps_sessions':0}))
