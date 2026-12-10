"""Prepared two-request Alchemy identity probe. Execution needs explicit provider budget approval."""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import subprocess
import uuid

from rsg02_release import ROOT

REMOTE = r'''
import http.client,ssl,subprocess,json,re,time
out={'operation':'RSG02-ALCHEMY-TWO-IDENTITIES','requests_attempted':0,'max_requests':2,'max_compute_units_public_schedule':10,'mainnet_requests':0,'signing_or_broadcast':False,'host_changes':False,'checks':[]}
try:
 c=json.loads(subprocess.check_output(['docker','inspect','azums-staging-api-1'],timeout=12))[0]
 assert c['Config'].get('Labels',{}).get('com.docker.compose.project')=='azums-staging'
 env=dict(v.split('=',1) for v in c['Config'].get('Env',[]) if '=' in v)
 assert env.get('AZUMS_ENV')=='staging'
 target=env.get('AZUMS_ALCHEMY_SETTINGS_FILE')
 m=next(m for m in c['Mounts'] if m['Destination']==target and m['Type']=='bind' and not m['RW'])
 with open(m['Source'],'rb') as source:raw=source.read(8193)
 assert len(raw)<=8192
 config=json.loads(raw);key=config['api_key']
 assert config['application']=='Azums Staging' and sorted(config['networks'])==['base_sepolia','solana_devnet']
 assert isinstance(key,str) and re.fullmatch(r'[A-Za-z0-9_-]{20,128}',key)
 for network,host,method,expected,cu in [('solana_devnet','solana-devnet.g.alchemy.com','getGenesisHash','EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG',10),('base_sepolia','base-sepolia.g.alchemy.com','eth_chainId','0x14a34',0)]:
  connection=http.client.HTTPSConnection(host,timeout=10,context=ssl.create_default_context());start=time.monotonic()
  try:
   out['requests_attempted']+=1
   connection.request('POST','/v2/'+key,body=json.dumps({'jsonrpc':'2.0','id':1,'method':method,'params':[]}),headers={'content-type':'application/json','user-agent':'Azums-RSG02-bounded-identity/1'})
   response=connection.getresponse();body=response.read(65537)
   assert response.status==200 and len(body)<=65536
   value=json.loads(body);assert value.get('id')==1 and value.get('jsonrpc')=='2.0' and 'error' not in value
   assert value.get('result')==expected
   out['checks'].append({'network':network,'method':method,'status':'PASS','verified_identity':expected,'response_bytes':len(body),'elapsed_seconds':round(time.monotonic()-start,3),'public_schedule_compute_units':cu})
  finally:connection.close()
 out['status']='PASS_TWO_NETWORK_IDENTITIES_ONLY'
except Exception as error:
 out['status']='FAILED_NO_RETRY';out['failure_type']=type(error).__name__
out['secrets_emitted']=False;out['retries']=0
print(json.dumps(out))
'''


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base',type=Path)
    parser.add_argument('--execute',action='store_true')
    parser.add_argument('--approval-reference')
    args=parser.parse_args()
    scope={'operation':'one pinned SSH session, at most two Alchemy testnet JSON-RPC identity calls','remote_sha256':hashlib.sha256(REMOTE.encode()).hexdigest(),'requests_max':2,'public_schedule_compute_units_max':10,'proposed_cash_ceiling_usd':'0.01','expected_public_payg_cost_usd':'0.00000525','purchases_topups_or_plan_changes':False,'subscriptions':False,'signing_or_wallet_creation':False,'production_or_mainnet':False,'approval_status':'REQUIRED_BEFORE_EXECUTION','limitation':'Public schedule estimate is not a verified account balance, private tariff or invoice.'}
    if not args.execute:
        print(json.dumps(scope,indent=2));return
    assert args.approval_reference,'Explicit two-request/10-CU provider budget approval required'
    base=args.base.resolve();assert base.is_relative_to(ROOT/'.local/rsg02')
    state=json.loads((ROOT/'.local/launch/ssh-state.json').read_text())
    prior=json.loads((base/'host-inventory.json').read_text())
    assert state['host']==prior['scope']['destination'] and state['user']==prior['scope']['account']
    record=base/('alchemy-identity-'+uuid.uuid4().hex[:10]+'.json')
    with record.open('x',encoding='utf-8') as sink:json.dump({'status':'DISPATCHING_ONCE','scope':scope,'approval_reference':args.approval_reference},sink)
    client=Path(os.environ['SYSTEMROOT'])/'System32/OpenSSH/ssh.exe'
    command=[str(client),'-F','NUL','-T','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes','-o','UserKnownHostsFile='+str(ROOT/'.local/deploy-keys/known_hosts'),'-o','GlobalKnownHostsFile=NUL','-o','UpdateHostKeys=no','-o','IdentitiesOnly=yes','-o','IdentityAgent=none','-o','ForwardAgent=no','-o','ClearAllForwardings=yes','-o','ConnectionAttempts=1','-o','ConnectTimeout=12','-i',state['private_key'],state['user']+'@'+state['host'],'python3 -']
    result=subprocess.run(command,input=REMOTE.encode(),capture_output=True,timeout=60)
    assert result.returncode==0 and len(result.stdout)<=32768,'SSH failed/uncertain; no automatic retry'
    evidence=json.loads(result.stdout)
    assert evidence['requests_attempted']<=2
    evidence.update(scope=scope,approval_reference=args.approval_reference,observed_utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),operator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),rust_adapter_exercised=False,functional_financial_acceptance=False)
    record.write_text(json.dumps(evidence,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({'status':evidence['status'],'result':str(record.relative_to(ROOT)),'requests_attempted':evidence['requests_attempted']}))


if __name__=='__main__':main()
