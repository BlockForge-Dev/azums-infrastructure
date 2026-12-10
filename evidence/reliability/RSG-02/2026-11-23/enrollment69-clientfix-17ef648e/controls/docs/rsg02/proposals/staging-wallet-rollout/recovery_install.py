"""Explicitly approved one-session forward recovery; no network by default."""
import argparse,base64,datetime,hashlib,json,pathlib,shlex,subprocess,sys,threading,time
import foundation_execute as f
import encrypted_transport as transport
ROOT=f.ROOT;BASE=f.BASE;HERE=f.HERE
AUTH=ROOT/'docs/rsg02/foundation-recovery-authorization.json'
REQUEST=ROOT/'docs/rsg02/STAGING-FOUNDATION-RECOVERY-APPROVAL.md'
LOADER='import sys;exec(bytes.fromhex(sys.stdin.buffer.readline().decode()))'
def main(execute=False):
    if not execute:
        print(json.dumps({'status':'SEPARATE_RECOVERY_APPROVAL_REQUIRED','provider_requests':0,'ssh_sessions':0}));return
    assert AUTH.is_file(),'Separate exact recovery approval required'
    approval=json.loads(AUTH.read_text());assert approval['status']=='APPROVED_EXACT_ONE_SESSION_FOUNDATION_RECOVERY'
    assert f.sha(REQUEST)==approval['request_sha256']
    assert f.sha(pathlib.Path(__file__))==approval['recovery_operator_sha256']
    assert f.fingerprint(f.sources())==f.adapter.SOURCE
    binding=json.loads((ROOT/'docs/rsg02/foundation-continuation-inputs.json').read_text())
    assert all(f.sha(ROOT/n)==h for n,h in binding['controls'].items()),'Frozen approved controls changed'
    receipt=json.loads((BASE/'foundation-continuation-current.json').read_text());folder=ROOT/receipt['folder']
    latest=json.loads((folder/'reconciliation-result.json').read_text())
    assert latest['migrations']==45 and latest['markers']==['maintenance-start.json','quiesced.json']
    deadline=min(datetime.datetime.fromisoformat(latest['maintenance']['deadline_utc']),datetime.datetime.now(datetime.timezone.utc)+datetime.timedelta(seconds=900))
    assert (deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()>240,'Insufficient existing maintenance allowance; stop'
    accepted=json.loads((folder/'fresh-backup-acceptance.json').read_text());assert accepted['status']=='PASS_EXECUTED_FRESH_STAGING_BACKUP_RESTORE_AND_CLONE_ACCEPTANCE'
    archive=BASE/'wallet-linux-3658a04bb63d/backend-verified-oci.tar'
    assert f.sha(archive)=='3ae706df040e60ef3b2c152f0833241df9d8ef7cd9163d7a10cf01117d7a9c02'
    controls={'bootstrap.sql':ROOT/'infra/rsg02/staging-database-roles.bootstrap.sql','grants.sql':ROOT/'infra/rsg02/staging-database-roles.grants.sql','runtime-tables.sql':ROOT/'infra/rsg02/staging-runtime-tables.sql','service_spec.py':HERE/'service_spec.py'}
    header={'operation':receipt['operation'],'deadline_utc':deadline.isoformat(),'source_sha256':f.adapter.SOURCE,'archive_sha256':f.sha(archive),'archive_bytes':archive.stat().st_size,'clone_acceptance':accepted,'controls':{k:base64.b64encode(v.read_bytes()).decode() for k,v in controls.items()}}
    remote=(HERE/'remote_install.py').read_bytes();compile(remote,'approved_remote_install','exec')
    f.controller.save(folder/'recovery-session-reserved.json',{'state':'ONE_NEW_EXPLICITLY_APPROVED_RECOVERY_SSH','approval_reference':approval['approval_reference'],'remote_sha256':hashlib.sha256(remote).hexdigest(),'deadline_utc':deadline.isoformat(),'provider_requests':0})
    # Short, quote-free Python source inside POSIX quoting. The frozen installer
    # travels as hex on a single input line; it and the payload share one binary
    # buffer. There is no 19 KB program inside SSH's remote command argument.
    process=subprocess.Popen(f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    outputs=[];errors=[];caught=None
    def drain(stream,parts):
        for part in iter(lambda:stream.read(65536),b''):parts.append(part)
    threads=[threading.Thread(target=drain,args=(process.stdout,outputs),daemon=True),threading.Thread(target=drain,args=(process.stderr,errors),daemon=True)]
    for thread in threads:thread.start()
    timer=threading.Timer(max(1,(deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()),process.kill);timer.start()
    try:
        process.stdin.write(remote.hex().encode()+b'\n'+json.dumps(header).encode()+b'\n')
        with archive.open('rb') as source:
            for part in iter(lambda:source.read(65536),b''):process.stdin.write(part)
        process.stdin.close();process.wait(timeout=max(1,(deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()))
    except BaseException as error:caught=type(error).__name__
    finally:
        if process.poll() is None:process.kill();process.wait(timeout=5)
        timer.cancel()
        for thread in threads:thread.join(timeout=5)
        for stream in [process.stdin,process.stdout,process.stderr]:
            try:stream.close()
            except (BrokenPipeError,OSError):pass
        raw=b''.join(outputs);err=b''.join(errors)
        result={'status':'FAIL_OR_UNCERTAIN_NO_AUTOMATIC_RETRY','failure_type':caught,'exit_code':process.returncode,'transport_classification':transport.classify(err),'stdout_sha256':hashlib.sha256(raw).hexdigest(),'stderr_sha256':hashlib.sha256(err).hexdigest(),'provider_requests':0}
        if len(raw)<100000:
            try:
                value=json.loads(raw)
                if value.get('status') in ['PASS_APPROVED_STAGING_FOUNDATION','FAIL_OR_UNCERTAIN_KEEP_FINANCIAL_WORK_CLOSED']:result['remote']=value
                if process.returncode==0 and value.get('status')=='PASS_APPROVED_STAGING_FOUNDATION':result['status']='PASS_APPROVED_ONE_SESSION_FOUNDATION_RECOVERY';result['transport_classification']='SUCCESS'
            except (ValueError,TypeError):pass
        f.controller.save(folder/'recovery-result.json',result);print(json.dumps(result),flush=True)
    assert result['status']=='PASS_APPROVED_ONE_SESSION_FOUNDATION_RECOVERY','No retry; retain maintenance/financial hold and exact evidence'
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--execute',action='store_true');main(p.parse_args().execute)
