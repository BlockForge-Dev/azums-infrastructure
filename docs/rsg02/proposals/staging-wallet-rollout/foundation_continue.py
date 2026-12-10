"""A separately approved continuation; never reuses an old session allowance."""
import argparse,datetime,hashlib,json,pathlib,re,secrets,sys,time,uuid
import foundation_execute as prior
import encrypted_transport as transport
ROOT=prior.ROOT;BASE=prior.BASE;HERE=prior.HERE
AUTH=ROOT/'docs/rsg02/foundation-continuation-authorization.json'
REQUEST=ROOT/'docs/rsg02/STAGING-FOUNDATION-CONTINUATION-APPROVAL.md'
INPUTS=ROOT/'docs/rsg02/foundation-continuation-inputs.json'
POINTER=BASE/'foundation-continuation-current.json'
def verify():
    assert AUTH.is_file(),'A new exact continuation approval is required; prior allowance is exhausted'
    a=json.loads(AUTH.read_text());assert a['status']=='APPROVED_EXACT_FOUNDATION_CONTINUATION_ONLY'
    assert a['request_sha256']==prior.sha(REQUEST)
    assert a['inputs_manifest_sha256']==prior.sha(INPUTS)
    assert a['inputs_manifest_sha256'] in REQUEST.read_text()
    assert a['approval_reference'] and a['source_sha256']==prior.adapter.SOURCE
    assert prior.fingerprint(prior.sources())==prior.adapter.SOURCE
    inputs=json.loads(INPUTS.read_text())
    assert all(prior.sha(ROOT/n)==h for n,h in inputs['controls'].items())
    assert prior.sha(prior.adapter.PACKET/'index.json')==inputs['foundation_packet_index_sha256']
    assert all(prior.sha(prior.adapter.PACKET/n)==h for n,h in json.loads((prior.adapter.PACKET/'index.json').read_text()).items())
    old=json.loads((BASE/'foundation-current-execution.json').read_text())
    reconciliation=json.loads((ROOT/old['folder']/'reconciliation-result.json').read_text())
    assert reconciliation['live_state']=='UNCHANGED_SCHEMA_45_ALL_SERVICES_RUNNING'
    assert reconciliation['operation_folder_exists'] is False and reconciliation['ssh_sessions_used']==3
    return a
def state():
    a=verify();r=json.loads(POINTER.read_text());folder=ROOT/r['folder']
    assert folder.parent==BASE and r['authorization_sha256']==prior.sha(AUTH)
    end=datetime.datetime.fromisoformat(r['deadline_utc']);assert datetime.datetime.now(datetime.timezone.utc)<end
    return a,r,folder,end,r['operation']
def start():
    a=verify();assert not POINTER.exists(),'Continuation already reserved; reconcile it, never retry'
    # All local tests and crypto checks precede the external-action clock.
    crypto=prior.backup.crypto_checks()
    archive=BASE/'wallet-linux-3658a04bb63d/backend-verified-oci.tar'
    assert prior.sha(archive)=='3ae706df040e60ef3b2c152f0833241df9d8ef7cd9163d7a10cf01117d7a9c02'
    folder=BASE/('foundation-continuation-'+uuid.uuid4().hex[:12]);folder.mkdir();prior.backup.protect_private(folder)
    local=BASE/('staging-backup-'+uuid.uuid4().hex[:10]);local.mkdir();prior.backup.protect_private(local)
    vault=BASE/'backup-key-vault';vault.mkdir(exist_ok=True);prior.backup.protect_private(vault)
    key=secrets.token_bytes(32);keyfile=vault/(local.name+'.dpapi')
    with keyfile.open('xb') as sink:sink.write(prior.backup.dpapi(key,True))
    assert prior.backup.dpapi(keyfile.read_bytes(),False)==key
    now=datetime.datetime.now(datetime.timezone.utc);end=now+datetime.timedelta(seconds=2700)
    operation='foundation_'+folder.name.removeprefix('foundation-').replace('-','_')
    r={'operation':operation,'authorization_sha256':prior.sha(AUTH),'approval_reference':a['approval_reference'],'folder':folder.relative_to(ROOT).as_posix(),'backup_folder':local.relative_to(ROOT).as_posix(),'started_utc':now.isoformat(),'deadline_utc':end.isoformat(),'maximum_pinned_ssh_sessions':3,'maximum_maintenance_seconds':1800,'provider_requests':0}
    prior.controller.save(POINTER,r);prior.controller.save(folder/'backup-dispatch.json',r)
    remote='OPERATION='+repr(operation)+'\nOPERATION_DEADLINE='+repr(end.isoformat())+'\n'+(HERE/'remote_quiesce.py').read_text()+'\n'+prior.adapter.remote()
    compile(remote,'approved_quiescence_and_reviewed_backup_adapter','exec')
    encrypted=local/'database.pgcustom.azenc';result={'status':'FAIL_OR_UNCERTAIN_NO_AUTOMATIC_RETRY','provider_requests':0,'source_sha256':prior.adapter.SOURCE,'crypto_checks':crypto,'approval_reference':a['approval_reference']}
    try:
        exported=transport.export(prior.controller.ssh_args()+['python3 -'],remote.encode(),encrypted,key)
        result['transport']=exported
        with encrypted.open('rb') as stream:assert prior.backup.decrypt_pass(stream,key)=={n:exported['export'][n] for n in ['plaintext_bytes','plaintext_sha256']}
        deadline=min(time.monotonic()+900,time.monotonic()+(end-datetime.datetime.now(datetime.timezone.utc)).total_seconds()-240)
        callback=prior.clone.make_probe(local,deadline)
        print(json.dumps({'stage':'isolated_local_restore_and_schema_68_clone_acceptance','provider_requests':0}),flush=True)
        restored=prior.backup.restore(encrypted,key,local,deadline,post_restore=callback)
        facts=restored['post_restore_probe'];assert facts['migrations_after']==68 and facts['actual_readiness_http_status']==200 and facts['original_column_values_unchanged']
        assert prior.fingerprint(prior.sources())==prior.adapter.SOURCE
        result.update(status='PASS_EXECUTED_FRESH_STAGING_BACKUP_RESTORE_AND_CLONE_ACCEPTANCE',image_manifest=prior.clone.IMAGE,encrypted_archive_sha256=prior.sha(encrypted),tables=restored['tables'],sequences_sha256=restored['sequences_sha256'],facts=facts,backup_folder=local.relative_to(ROOT).as_posix(),deadline_utc=end.isoformat(),ssh_sessions_used=1)
        prior.controller.save(folder/'fresh-backup-acceptance.json',result)
    except transport.ExportFailure as failure:
        result['transport']=failure.facts;raise
    finally:
        result['encrypted_archive_sha256']=prior.sha(encrypted) if encrypted.exists() else None
        prior.controller.save(local/'foundation-validation.json',result)
        prior.controller.save(folder/'backup-result.json',result)
        print(json.dumps({'status':result['status'],'result':(folder/'backup-result.json').relative_to(ROOT).as_posix(),'provider_requests':0}),flush=True)
def install():
    context=state();folder=context[2]
    assert not (folder/'final-ssh-session-reserved.json').exists()
    assert (folder/'fresh-backup-acceptance.json').is_file()
    prior.install_phase(context)
def reconcile():
    a,r,folder,end,operation=state()
    assert (folder/'backup-result.json').is_file()
    assert not (folder/'install-result.json').is_file() or json.loads((folder/'install-result.json').read_text())['status']!='PASS_APPROVED_STAGING_FOUNDATION'
    prior.controller.save(folder/'final-ssh-session-reserved.json',{'status':'ONE_FINAL_READ_ONLY_RECONCILIATION','provider_requests':0})
    source=(HERE/'inspect-staging.py').read_text()
    source=source.replace('print(json.dumps(out))',"p=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')/"+repr(operation)+"\nout['foundation_operation_folder_exists']=p.exists()\nout['foundation_markers']=[n for n in ['maintenance-start.json','quiesced.json','before_role_bootstrap.json','completed.json','install-failed.json'] if (p/n).is_file()]\nprint(json.dumps(out))")
    import subprocess
    p=subprocess.run(prior.controller.ssh_args()+['python3 -'],input=source.encode(),capture_output=True,timeout=min(180,max(1,(end-datetime.datetime.now(datetime.timezone.utc)).total_seconds())))
    result={'status':'READ_ONLY_RECONCILIATION' if p.returncode==0 else 'TRANSPORT_FAILED_NO_RETRY','exit_code':p.returncode,'stderr_sha256':hashlib.sha256(p.stderr).hexdigest(),'classification':'SUCCESS' if p.returncode==0 else transport.classify(p.stderr),'provider_requests':0,'ssh_sessions_used':2+int((folder/'install-dispatch.json').exists())}
    if p.returncode==0:prior.controller.save(folder/'reconciliation-metadata.json',json.loads(p.stdout))
    prior.controller.save(folder/'reconciliation-result.json',result);print(json.dumps(result),flush=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('phase',choices=['scope','start','install','reconcile'],default='scope',nargs='?');args=p.parse_args()
    if args.phase=='scope':print(json.dumps({'status':'SEPARATE_APPROVAL_REQUIRED','request':str(REQUEST),'provider_requests':0,'ssh_sessions':0}))
    else:{'start':start,'install':install,'reconcile':reconcile}[args.phase]()
