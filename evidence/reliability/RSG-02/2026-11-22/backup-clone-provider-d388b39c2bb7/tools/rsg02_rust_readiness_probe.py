"""Prepared single run of the deployed Rust read-only integration diagnostics."""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import subprocess
import uuid

from rsg02_release import ROOT

REMOTE=r'''
import json,subprocess
out={'operation':'RSG02-DEPLOYED-RUST-CONNECTIVITY-ONCE','financial_operations':0,'host_changes':False,'retries':0}
try:
 c=json.loads(subprocess.check_output(['docker','inspect','azums-staging-api-1'],timeout=12))[0]
 assert c['State']['Running']
 assert c['Image']=='sha256:fa9eb5c5cd0fa624b0f33b645fc8318337e0b81f92151fa3d558fdebaa962e8b'
 assert c['Config'].get('Labels',{}).get('com.docker.compose.project')=='azums-staging'
 out['deployed_image_id']=c['Image']
 env=dict(v.split('=',1) for v in c['Config'].get('Env',[]) if '=' in v)
 assert env.get('AZUMS_ENV')=='staging'
 setting=env.get('AZUMS_PAYSTACK_TEST_SETTINGS_FILE');mount=next(m for m in c['Mounts'] if m['Destination']==setting and m['Type']=='bind' and not m['RW'])
 with open(mount['Source'],'rb') as file:raw=file.read(8193)
 assert len(raw)<=8192
 private=json.loads(raw);assert private.get('mode')=='test' and private.get('secret_key','').startswith('sk_test_')
 p=subprocess.run(['docker','exec','azums-staging-api-1','azums-api','integration-status'],capture_output=True,timeout=30)
 assert p.returncode==0 and len(p.stdout)<=262144
 documents=[]
 for line in p.stdout.decode().splitlines():
  try:documents.append(json.loads(line))
  except ValueError:pass
 diagnostics=next(v for v in documents if isinstance(v,dict) and isinstance(v.get('providers'),list))
 out['providers']=[{k:v[k] for k in ('id','configured','mode','connection','checked_at_epoch','networks','production_approved') if k in v} for v in diagnostics['providers']]
 out['status']='RUST_DIAGNOSTICS_EXECUTED_READ_RESULTS'
except Exception as error:out['status']='FAILED_NO_RETRY';out['failure_type']=type(error).__name__
out['secrets_emitted']=False
print(json.dumps(out))
'''


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base',type=Path)
    parser.add_argument('--execute',action='store_true')
    parser.add_argument('--approval-reference')
    args=parser.parse_args()
    scope={'operation':'one pinned SSH session; one deployed Rust integration-status process','provider_query_budget':{'alchemy_rpc_identity_requests_max':2,'alchemy_public_compute_units_max':10,'turnkey_whoami_and_configs_queries_max':2,'paystack_test_plan_get_max':1,'anchain_queries':0},'total_provider_queries_max':5,'cash_ceiling_usd':'0.01','no_wallet_creation_or_signing':True,'host_changes':False,'remote_sha256':hashlib.sha256(REMOTE.encode()).hexdigest(),'approval_required':True,'source_limit':'Executed deployed image is distinct from the newer local candidate; no claim of candidate financial acceptance.'}
    if not args.execute:print(json.dumps(scope,indent=2));return
    assert args.approval_reference
    base=args.base.resolve();assert base.is_relative_to(ROOT/'.local/rsg02')
    state=json.loads((ROOT/'.local/launch/ssh-state.json').read_text());prior=json.loads((base/'host-inventory.json').read_text())
    assert state['host']==prior['scope']['destination'] and state['user']==prior['scope']['account']
    path=base/('rust-readiness-'+uuid.uuid4().hex[:10]+'.json')
    with path.open('x') as out:json.dump({'status':'DISPATCHING_ONCE','scope':scope,'approval_reference':args.approval_reference},out)
    client=Path(os.environ['SYSTEMROOT'])/'System32/OpenSSH/ssh.exe'
    command=[str(client),'-F','NUL','-T','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes','-o','UserKnownHostsFile='+str(ROOT/'.local/deploy-keys/known_hosts'),'-o','GlobalKnownHostsFile=NUL','-o','UpdateHostKeys=no','-o','IdentitiesOnly=yes','-o','IdentityAgent=none','-o','ForwardAgent=no','-o','ClearAllForwardings=yes','-o','ConnectionAttempts=1','-o','ConnectTimeout=12','-i',state['private_key'],state['user']+'@'+state['host'],'python3 -']
    p=subprocess.run(command,input=REMOTE.encode(),capture_output=True,timeout=60)
    assert p.returncode==0 and len(p.stdout)<=65536,'Readiness SSH failed/uncertain; do not retry'
    evidence=json.loads(p.stdout);evidence.update(scope=scope,approval_reference=args.approval_reference,observed_utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),operator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),financial_acceptance=False,provider_account_usage_independently_metered=False)
    path.write_text(json.dumps(evidence,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({'status':evidence['status'],'result':str(path.relative_to(ROOT)),'host_changes':False}))


if __name__=='__main__':main()
