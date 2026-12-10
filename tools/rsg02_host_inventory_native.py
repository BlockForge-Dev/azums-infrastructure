"""Execute the reviewed read-only inventory with the existing native SSH client."""
from pathlib import Path
import argparse,datetime,hashlib,json,os,subprocess
from rsg02_host_inventory import ROOT,REMOTE

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--execute',action='store_true');p.add_argument('--approval-reference');p.add_argument('--output',type=Path)
    a=p.parse_args()
    reviewed=json.loads((ROOT/'docs/rsg02/release-manifest.json').read_text())
    source=ROOT/'tools/rsg02_host_inventory.py'
    assert hashlib.sha256(source.read_bytes()).hexdigest()==reviewed['reviewed_handoff_checkpoint']['files_sha256']['tools/rsg02_host_inventory.py']
    state=json.loads((ROOT/'.local/launch/ssh-state.json').read_text())
    scope={'operation':'same reviewed REMOTE inventory; native SSH transport only','destination':state['host'],'account':state['user'],'remote_script_sha256':hashlib.sha256(REMOTE.encode()).hexdigest(),'provider_requests':0,'remote_mutations':False,'expected_incremental_cost':'0 beyond prepaid VPS','approval_required':True}
    if not a.execute:print(json.dumps(scope,indent=2));return
    assert a.approval_reference and a.output
    output=a.output.resolve();assert output.is_relative_to(ROOT/'.local/rsg02') and not output.exists()
    client=Path(os.environ['SYSTEMROOT'])/'System32/OpenSSH/ssh.exe';assert client.is_file()
    args=[str(client),'-F','NUL','-T','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes','-o','UserKnownHostsFile='+str(ROOT/'.local/deploy-keys/known_hosts'),'-o','GlobalKnownHostsFile=NUL','-o','UpdateHostKeys=no','-o','IdentitiesOnly=yes','-o','IdentityAgent=none','-o','ForwardAgent=no','-o','ClearAllForwardings=yes','-o','ConnectionAttempts=1','-o','ConnectTimeout=12','-o','ServerAliveInterval=15','-o','ServerAliveCountMax=2','-i',state['private_key'],state['user']+'@'+state['host'],'python3 -']
    start=datetime.datetime.now(datetime.timezone.utc)
    try:
        result=subprocess.run(args,input=REMOTE.encode(),capture_output=True,timeout=180)
    except subprocess.TimeoutExpired:
        failure={**scope,'status':'READ_ONLY_SSH_TIMEOUT','approval_reference':a.approval_reference,'started_utc':start.isoformat(),'remote_changes_attempted':False}
        output.with_suffix('.failure.json').write_text(json.dumps(failure,indent=2)+'\n')
        print(json.dumps(failure));raise SystemExit(1)
    assert len(result.stdout)<=500000,'inventory exceeded reviewed output bound'
    if result.returncode:
        output.with_suffix('.stderr.log').write_bytes(result.stderr[:12000])
        failure={**scope,'status':'READ_ONLY_SSH_FAILED','exit_code':result.returncode,'approval_reference':a.approval_reference,'started_utc':start.isoformat(),'remote_changes_attempted':False}
        output.with_suffix('.failure.json').write_text(json.dumps(failure,indent=2)+'\n')
        print(json.dumps(failure));raise SystemExit(1)
    data=json.loads(result.stdout)
    data.update(approval_reference=a.approval_reference,scope=scope,started_utc=start.isoformat(),completed_utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),transport='OpenSSH_for_Windows; no forwarding, agent, password prompt or host-key auto-accept',operator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
    output.write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({'status':'PASS_READ_ONLY_INVENTORY','output':str(output.relative_to(ROOT)),'provider_requests':0,'deployed':False}))
if __name__=='__main__':main()
