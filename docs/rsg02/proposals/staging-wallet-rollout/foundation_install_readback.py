"""One last approved read-only session; exposes only fixed recovery metadata."""
import datetime,hashlib,json,subprocess
import foundation_continue as flow
def main():
    a,r,folder,end,operation=flow.state()
    assert (folder/'install-dispatch.json').is_file()
    flow.prior.controller.save(folder/'final-ssh-session-reserved.json',{'status':'FINAL_READ_ONLY_INSTALL_RECONCILIATION','provider_requests':0})
    source=(flow.HERE/'inspect-staging.py').read_text()
    suffix="""
p=pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')/OPERATION
out['foundation_operation_folder_exists']=p.is_dir()
out['foundation_markers']=[n for n in ['maintenance-start.json','quiesced.json','upload_verified.json','before_role_bootstrap.json','restricted_credentials_created.json','migration_dispatch_once.json','migration_grants_and_original_records_verified.json','api_replacement_dispatch_once.json','completed.json','install-failed.json'] if (p/n).is_file()]
out['foundation_failure']={}
if (p/'install-failed.json').is_file():
 value=json.loads((p/'install-failed.json').read_text())
 out['foundation_failure']={k:value.get(k) for k in ['status','phase','failure_type','provider_requests','automatic_retry']}
out['foundation_maintenance']={}
if (p/'maintenance-start.json').is_file():
 value=json.loads((p/'maintenance-start.json').read_text())
 out['foundation_maintenance']={k:value.get(k) for k in ['started_utc','deadline_utc','provider_requests']}
print(json.dumps(out))
"""
    source='OPERATION='+repr(operation)+'\n'+source.replace('print(json.dumps(out))',suffix)
    result=subprocess.run(flow.prior.controller.ssh_args()+['python3 -'],input=source.encode(),capture_output=True,timeout=min(180,max(1,(end-datetime.datetime.now(datetime.timezone.utc)).total_seconds())))
    report={'status':'PASS_READ_ONLY_RECONCILIATION' if result.returncode==0 else 'TRANSPORT_FAILED_NO_RETRY','ssh_sessions_used':3,'exit_code':result.returncode,'stderr_sha256':hashlib.sha256(result.stderr).hexdigest(),'stdout_sha256':hashlib.sha256(result.stdout).hexdigest(),'provider_requests':0}
    if result.returncode==0:
        value=json.loads(result.stdout);flow.prior.controller.save(folder/'reconciliation-metadata.json',value)
        report.update(migrations=len(value['database_metadata'][0]['migrations']),service_states={v['name'] if 'name' in v else str(i):v['state'] for i,v in enumerate(value['staging_containers'])},markers=value['foundation_markers'],failure=value['foundation_failure'],maintenance=value['foundation_maintenance'])
    flow.prior.controller.save(folder/'reconciliation-result.json',report);print(json.dumps(report),flush=True)
if __name__=='__main__':main()
