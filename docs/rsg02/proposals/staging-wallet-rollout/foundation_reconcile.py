"""Final approved session: read-only reconciliation after failed backup transport."""
import datetime,hashlib,json,subprocess
import foundation_execute as f
def main():
    approval,receipt,folder,end,operation=f.state()
    assert (folder/'backup-dispatch.json').exists()
    assert not (folder/'fresh-backup-acceptance.json').exists()
    assert not (folder/'install-dispatch.json').exists()
    marker=folder/'final-ssh-session-reserved.json'
    f.controller.save(marker,{'state':'THIRD_FINAL_SSH_READ_ONLY_RECONCILIATION','operation':operation,'approval_reference':approval['approval_reference'],'provider_requests':0})
    source=(f.HERE/'inspect-staging.py').read_text()
    source=source.replace('print(json.dumps(out))',"p=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')/"+repr(operation)+"\nout['foundation_operation_folder_exists']=p.exists()\nout['foundation_markers']=[n for n in ['maintenance-start.json','quiesced.json','upload_verified.json','before_role_bootstrap.json','completed.json','install-failed.json'] if (p/n).is_file()]\nprint(json.dumps(out))")
    compile(source,'readonly_foundation_reconciliation','exec')
    p=subprocess.run(f.controller.ssh_args()+['python3 -'],input=source.encode(),capture_output=True,timeout=min(180,max(1,(end-datetime.datetime.now(datetime.timezone.utc)).total_seconds())))
    raw=p.stderr.decode(errors='replace').lower()
    classification=next((v for s,v in [('connection timed out','CONNECT_TIMEOUT'),('connection refused','CONNECT_REFUSED'),('permission denied','SSH_AUTH_REJECTED'),('host key verification failed','HOST_KEY_REJECTED'),('no route to host','NO_ROUTE')] if s in raw),'UNCLASSIFIED_TRANSPORT_FAILURE')
    result={'status':'TRANSPORT_FAILED_NO_AUTOMATIC_RETRY','ssh_sessions_used':3,'exit_code':p.returncode,'stderr_sha256':hashlib.sha256(p.stderr).hexdigest(),'stdout_sha256':hashlib.sha256(p.stdout).hexdigest(),'transport_classification':classification,'provider_requests':0,'live_state':'UNVERIFIED_AFTER_FAILED_CONNECTION'}
    if p.returncode==0:
        value=json.loads(p.stdout);assert value['mutations'] is False
        f.controller.save(folder/'reconciliation-metadata.json',value)
        migrations=value['database_metadata'][0]['migrations']
        unchanged=not value['foundation_operation_folder_exists'] and len(migrations)==45 and all(v['state']=='running' for v in value['staging_containers'])
        result.update(status='PASS_READ_ONLY_RECONCILIATION' if unchanged else 'RECONCILIATION_REQUIRES_REVIEW',live_state='UNCHANGED_SCHEMA_45_ALL_SERVICES_RUNNING' if unchanged else 'INSPECT_RETAINED_METADATA',operation_folder_exists=value['foundation_operation_folder_exists'],transport_classification='SUCCESS')
    f.controller.save(folder/'reconciliation-result.json',result)
    print(json.dumps(result),flush=True)
if __name__=='__main__':main()
