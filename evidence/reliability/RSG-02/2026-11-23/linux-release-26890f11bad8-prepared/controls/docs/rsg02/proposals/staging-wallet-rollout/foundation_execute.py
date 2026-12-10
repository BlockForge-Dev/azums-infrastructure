"""Execute only the approved, journalled foundation's remaining two SSH sessions."""
import argparse,base64,datetime,hashlib,importlib.util,json,pathlib,shlex,subprocess,sys,time
HERE=pathlib.Path(__file__).resolve().parent
ROOT=HERE.parents[3]
sys.path.insert(0,str(HERE));sys.path.insert(0,str(ROOT/'tools'))
import foundation_run as controller
import backup_adapter as adapter
import clone_acceptance as clone
import rsg02_encrypted_backup as backup
from rsg01_baseline import sources
from rsg02_release import fingerprint,sha
BASE=adapter.BASE
def state():
    approval=json.loads((ROOT/'docs/rsg02/foundation-rollout-authorization.json').read_text())
    assert approval['status']=='APPROVED_EXACT_FOUNDATION_ROLLOUT_ONLY'
    assert sha(ROOT/approval['request'])==approval['request_sha256']==controller.REQUEST
    assert fingerprint(sources())==adapter.SOURCE
    receipt=json.loads((BASE/'foundation-current-execution.json').read_text())
    folder=ROOT/receipt['folder'];assert folder.parent==BASE
    end=datetime.datetime.fromisoformat(receipt['deadline_utc'])
    assert datetime.datetime.now(datetime.timezone.utc)<end
    assert (folder/'preflight-result.json').is_file()
    operation='foundation_'+folder.name.removeprefix('foundation-execution-').replace('-','_')
    return approval,receipt,folder,end,operation
def backup_phase():
    approval,receipt,folder,end,operation=state()
    assert (end-datetime.datetime.now(datetime.timezone.utc)).total_seconds()>900,'Insufficient approved time before quiescence'
    prefix=(HERE/'remote_quiesce.py').read_text()
    original_remote=adapter.remote()
    # Preserve the reviewed adapter and every pre-export refusal. The staging
    # controller only precedes it with the explicitly approved quiescence.
    script='OPERATION='+repr(operation)+'\nOPERATION_DEADLINE='+repr(end.isoformat())+'\n'+prefix+'\n'+original_remote
    compile(script,'approved_quiesce_and_adapter','exec')
    controller.save(folder/'backup-dispatch.json',{'state':'SECOND_SSH_RESERVED_ONCE','approval_reference':approval['approval_reference'],'remote_sha256':hashlib.sha256(script.encode()).hexdigest(),'quiesce_source_sha256':sha(HERE/'remote_quiesce.py'),'adapter_source_sha256':sha(HERE/'backup_adapter.py'),'provider_requests':0})
    prior={p.name for p in BASE.glob('staging-backup-*')}
    original_restore=backup.restore
    def checked_restore(archive,key,local,deadline,post_restore=None):
        assert post_restore is None
        limit=min(deadline,time.monotonic()+(end-datetime.datetime.now(datetime.timezone.utc)).total_seconds()-240)
        callback=clone.make_probe(local,limit)
        return original_restore(archive,key,local,limit,post_restore=callback)
    adapter.remote=lambda:script
    backup.restore=checked_restore
    sys.argv=['backup_adapter.py','--execute','--approval-reference',approval['approval_reference'],'--packet-index-sha256',sha(adapter.PACKET/'index.json')]
    adapter.main()
    created=[p for p in BASE.glob('staging-backup-*') if p.name not in prior];assert len(created)==1
    local=created[0];value=json.loads((local/'validation.json').read_text())
    assert value['status']=='PASS_EXECUTED_STAGING_DATABASE_EXPORT_AND_LOCAL_RESTORE_ONLY'
    facts=value['restore']['post_restore_probe']
    assert facts['migrations_after']==68 and facts['actual_readiness_http_status']==200 and facts['original_column_values_unchanged']
    result={'status':'PASS_EXECUTED_FRESH_STAGING_BACKUP_RESTORE_AND_CLONE_ACCEPTANCE','source_sha256':adapter.SOURCE,'image_manifest':clone.IMAGE,'backup_folder':local.relative_to(ROOT).as_posix(),'encrypted_archive_sha256':value['encrypted_archive_sha256'],'tables':value['restore']['tables'],'sequences_sha256':value['restore']['sequences_sha256'],'facts':facts,'ssh_sessions_used':2,'provider_requests':0,'live_mutations':'Only approved staging quiescence; schema remains 45','deadline_utc':end.isoformat()}
    controller.save(folder/'fresh-backup-acceptance.json',result)
    print(json.dumps({'status':result['status'],'ssh_sessions_used':2,'provider_requests':0}),flush=True)
def install_phase(context=None):
    approval,receipt,folder,end,operation=context or state()
    assert not (folder/'final-ssh-session-reserved.json').exists(),'SSH approval budget consumed; no install or retry'
    assert (end-datetime.datetime.now(datetime.timezone.utc)).total_seconds()>240
    accepted=json.loads((folder/'fresh-backup-acceptance.json').read_text())
    assert accepted['status']=='PASS_EXECUTED_FRESH_STAGING_BACKUP_RESTORE_AND_CLONE_ACCEPTANCE'
    assert sha(ROOT/accepted['backup_folder']/'database.pgcustom.azenc')==accepted['encrypted_archive_sha256']
    image=BASE/'wallet-linux-3658a04bb63d/backend-verified-oci.tar'
    assert sha(image)=='3ae706df040e60ef3b2c152f0833241df9d8ef7cd9163d7a10cf01117d7a9c02' and image.stat().st_size==40828928
    controls={'bootstrap.sql':ROOT/'infra/rsg02/staging-database-roles.bootstrap.sql','grants.sql':ROOT/'infra/rsg02/staging-database-roles.grants.sql','runtime-tables.sql':ROOT/'infra/rsg02/staging-runtime-tables.sql','service_spec.py':HERE/'service_spec.py'}
    header={'operation':operation,'deadline_utc':end.isoformat(),'source_sha256':adapter.SOURCE,'archive_sha256':sha(image),'archive_bytes':image.stat().st_size,'clone_acceptance':accepted,'controls':{k:base64.b64encode(v.read_bytes()).decode() for k,v in controls.items()}}
    remote=(HERE/'remote_install.py').read_bytes();compile(remote,'reviewed_remote_install','exec')
    controller.save(folder/'install-dispatch.json',{'state':'THIRD_AND_FINAL_SSH_RESERVED_ONCE','approval_reference':approval['approval_reference'],'remote_sha256':hashlib.sha256(remote).hexdigest(),'image_archive_sha256':sha(image),'provider_requests':0})
    encoded=base64.b64encode(remote).decode()
    code='import base64;exec(compile(base64.b64decode('+repr(encoded)+'),"approved_foundation_install","exec"))'
    process=subprocess.Popen(controller.ssh_args()+['python3 -c '+shlex.quote(code)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    import threading
    output=[];errors=[]
    def drain(stream,parts):
        for part in iter(lambda:stream.read(65536),b''):parts.append(part)
    threads=[threading.Thread(target=drain,args=(process.stdout,output),daemon=True),threading.Thread(target=drain,args=(process.stderr,errors),daemon=True)]
    for t in threads:t.start()
    timer=threading.Timer(max(1,(end-datetime.datetime.now(datetime.timezone.utc)).total_seconds()),process.kill);timer.start()
    try:
        process.stdin.write((json.dumps(header)+'\n').encode())
        with image.open('rb') as source:
            for part in iter(lambda:source.read(65536),b''):process.stdin.write(part)
        process.stdin.close();process.wait(timeout=max(1,(end-datetime.datetime.now(datetime.timezone.utc)).total_seconds()))
        for t in threads:t.join(timeout=5)
        raw=b''.join(output);err=b''.join(errors)
        controller.save(folder/'install-transport.json',{'exit_code':process.returncode,'stdout_sha256':hashlib.sha256(raw).hexdigest(),'stderr_sha256':hashlib.sha256(err).hexdigest(),'provider_requests':0})
        assert len(raw)<100000
        value=json.loads(raw);controller.save(folder/'install-result.json',value)
        print(json.dumps(value),flush=True)
        assert process.returncode==0 and value['status']=='PASS_APPROVED_STAGING_FOUNDATION','No automatic retry; inspect bounded failure result'
    finally:
        timer.cancel()
        if process.poll() is None:process.kill();process.wait()
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('phase',choices=['backup','install']);a=p.parse_args()
    (backup_phase if a.phase=='backup' else install_phase)()
