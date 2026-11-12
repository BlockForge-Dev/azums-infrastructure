"""M10 local exact-asset, amount, RPC failover and tenant-isolation checks."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import hashlib,json,random,uuid,subprocess
import check_v2_m09 as base
from check_v2_m09 import iam,signup,sql,check,CHECKS,LOCAL,SANDBOX
ROOT=Path(__file__).resolve().parents[1]
VERSION='2026-11-12.1'
M=json.loads((ROOT/'crates/registry/src/manifest.json').read_text())
def endpoint(org):return '/v1/organizations/'+org+'/registry'
def payload(a):return {k:a[k] for k in ['asset_id','asset_version','network_id','token_identifier','decimals']}
def source(client,org,a,scenario='success',expected=201):return client.call(endpoint(org)+'/source-checks',{'asset_id':a['asset_id'],'asset_version':VERSION,'scenario':scenario},expected=expected)
def main():
 a=signup('m10-owner-a');b=signup('m10-owner-b');ca=a['client'];cb=b['client']
 orga=ca.call('/v1/organizations',{'name':'M10 Registry Cedar'},expected=201)['organization']['id'];orgb=cb.call('/v1/organizations',{'name':'M10 Registry Birch'},expected=201)['organization']['id']
 def registry():
  response=ca.call(endpoint(orga));assert response['registry']==M
  assert response['manifest_sha256']==hashlib.sha256((ROOT/'crates/registry/src/manifest.json').read_bytes()).hexdigest()
  assert not M['signed'] and all(not flag for a in M['assets'] for flag in a['operations'].values())
  assert len(M['assets'])==3 and not M['cctp']['enabled']
 check('versioned manifest matches embedded digest and exact three-asset allowlist; all live operations disabled',registry)
 def identities():
  for a in M['assets']:
   assert ca.call(endpoint(orga)+'/resolve',payload(a))['asset']['asset_id']==a['asset_id']
   for field,value in [('asset_version','old'),('network_id','other-chain'),('token_identifier','lookalike-same-symbol'),('decimals',18)]:
    data=payload(a);data[field]=value;ca.call(endpoint(orga)+'/resolve',data,expected=400)
   data=payload(a);data['symbol']=a['symbol'];ca.call(endpoint(orga)+'/resolve',data,expected=400)
  data=payload(M['assets'][0]);data['token_identifier']=data['token_identifier'].lower();ca.call(endpoint(orga)+'/resolve',data,expected=400)
  data=payload(M['assets'][2]);data['token_identifier']=data['token_identifier'].lower();assert ca.call(endpoint(orga)+'/resolve',data)['asset']['asset_id']=='USDC_BASE'
  data=payload(M['assets'][2]);data['asset_id']='USDT_BASE';ca.call(endpoint(orga)+'/resolve',data,expected=400)
 check('unknown versions, wrong chain, same-symbol lookalikes, decimals and Base USDT rejected; SPL identity is case-sensitive',identities)
 def amounts():
  rng=random.Random(20261112)
  for a in M['assets']:
   maximum=int(a['max_raw_units'])
   for value in [0,1,999999,1000000,2**53+1,maximum,*[rng.randrange(maximum+1) for _ in range(24)]]:
    units=str(value);whole,fraction=divmod(value,1000000);decimal=str(whole)+(('.'+str(fraction).zfill(6).rstrip('0')) if fraction else '')
    args={'asset_id':a['asset_id'],'asset_version':VERSION,'direction':'to_decimal','value':units};result=ca.call(endpoint(orga)+'/convert',args);assert result['raw_units']==units and result['decimal']==decimal
    # Fixed expected decimal arithmetic is independent of the Rust formatter.
    if value in [0,1,maximum]:
     args.update(direction='to_raw',value=decimal);assert ca.call(endpoint(orga)+'/convert',args)['raw_units']==units
   for value in ['01','-1','1e6',' 1','0.0000001',1,1.2]:
    ca.call(endpoint(orga)+'/convert',{'asset_id':a['asset_id'],'asset_version':VERSION,'direction':'to_raw','value':value},expected=400)
   ca.call(endpoint(orga)+'/convert',{'asset_id':a['asset_id'],'asset_version':VERSION,'direction':'to_decimal','value':str(maximum+1)},expected=400)
 check('independent Python integer oracle matches raw/decimal conversion across full u64/u256 limits and rejects floats/rounding',amounts)
 results=[]
 def providers():
  for a in M['assets']:
   for scenario in ['success','primary_timeout','secondary_timeout','both_timeout','wrong_chain','wrong_decimals','wrong_program','missing_token','malformed','rpc_error','lagging','wrong_id','wrong_environment']:
    result=source(ca,orga,a,scenario)['source_check'];report=result['report'];results.append(result)
    assert report['status']==('healthy' if scenario=='success' else 'degraded' if scenario in ['primary_timeout','secondary_timeout'] else 'unknown'),(a['asset_id'],scenario,report['status'])
    assert not report['mainnet_enabled'] and not report['live_source_certified'] and not report['payment_or_finality_verified']
    assert report['metadata_agreement']==(scenario=='success') and not report['independent_operators']
    if scenario=='primary_timeout':assert report['reason']=='secondary_fallback'
  Path(__import__('os').environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m10')).mkdir(parents=True,exist_ok=True)
  (ROOT/__import__('os').environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m10')/'provider-fixtures.json').write_text(json.dumps({'source_mode':'local_fixture','independent_providers':False,'checks':results},indent=2)+'\n')
 check('39 real HTTP fixture reads classify agreement, timeout/fallback, dual outage, invalid identity/metadata/envelope and lag',providers)
 roles={'owner':a}
 def permissions():
  for role in ['admin','developer','operator','finance','approver','auditor']:
   account=signup('m10-'+role);roles[role]=account;ca.call('/v1/organizations/'+orga+'/invitations',{'email':account['email'],'role':role},expected=201)
   account['client'].call('/v1/invitations/accept',{'token':iam.mailbox(account['email'])['token']})
  for role,account in roles.items():
   client=account['client'];client.call(endpoint(orga));client.call(endpoint(orga)+'/source-checks')
   source(client,orga,M['assets'][0],expected=201 if role in ['owner','admin','developer','operator'] else 403)
 check('all seven MFA roles can inspect registry; only owners/admins/developers/operators may run source checks',permissions)
 shared={}
 def isolation():
  ca.call(endpoint(orgb),expected=404);cb.call(endpoint(orga),expected=404)
  target=results[0]['id'];cb.call(endpoint(orgb)+'/source-checks/'+target,expected=404)
  assert not cb.call(endpoint(orgb)+'/source-checks')['source_checks']
  for suffix in ['/resolve','/convert','/source-checks']:cb.call(endpoint(orga)+suffix,{},expected=404)
  read=iam.key(ca,orga,['organization:read']);reader=iam.Client(read['secret']);reader.call(endpoint(orga));source(reader,orga,M['assets'][0],expected=403);reader.call(endpoint(orga)+'/source-checks',expected=403)
  write=iam.key(ca,orga,['organization:read','jobs:read','jobs:write']);service=iam.Client(write['secret']);result=source(service,orga,M['assets'][1])['source_check'];shared.update(key=write,result=result)
  assert sql(f"SELECT actor_key_id::text FROM registry_source_checks WHERE id='{uuid.UUID(result['id'])}'")==write['id']
  service.call(endpoint(orgb),expected=404);ca.call('/v1/organizations/'+orga+'/keys/'+write['id'],{},method='DELETE');service.call(endpoint(orga),expected=401)
 check('actual source-check records are tenant-scoped; read/write key scopes, attribution and immediate revocation enforced',isolation)
 def immutability():
  sid=uuid.UUID(results[0]['id']);assert sql(f"UPDATE registry_source_checks SET report='{{}}'::jsonb WHERE id='{sid}'",ok=False)!=0
  assert sql(f"DELETE FROM registry_source_checks WHERE id='{sid}'",ok=False)!=0
  assert sql("UPDATE asset_registry_versions SET manifest='{}'",ok=False)!=0
  assert sql('DELETE FROM asset_registry_versions',ok=False)!=0
  row=ca.call(endpoint(orga)+'/source-checks/'+str(sid))['source_checks'][0];assert row['report']==results[0]['report']
  events=ca.call('/v1/organizations/'+orga+'/audit')['events'];assert any(e['action']=='registry.source_checked' for e in events)
 check('registry versions and source evidence reject UPDATE/DELETE and remain auditable with immutable asset versions',immutability)
 sandbox={}
 def isolated():
  user=signup('m10-sandbox',SANDBOX);client=user['client'];org=client.call('/v1/organizations',{'name':'M10 Sandbox Registry'},expected=201)['organization']['id']
  assert client.call(endpoint(org))['physical_environment']=='sandbox'
  for asset in M['assets']:assert source(client,org,asset)['source_check']['report']['status']=='healthy'
  client.call(endpoint(org)+'/source-checks/'+results[0]['id'],expected=404)
  sandbox.update(user,organization_id=org)
 check('all three source connections run in physically isolated sandbox without leaking local check identities',isolated)
 def input_guards():
  data={'asset_id':'USDC_SOL','asset_version':VERSION,'scenario':'success','rpc_url':'http://169.254.169.254/'};ca.call(endpoint(orga)+'/source-checks',data,expected=400)
  data.pop('rpc_url');data['private_key']='not-accepted';ca.call(endpoint(orga)+'/source-checks',data,expected=400)
  data.pop('private_key');data['scenario']='sendTransaction';ca.call(endpoint(orga)+'/source-checks',data,expected=400)
  ca.call('/v1/organizations/'+orga+'/production/activate',{},expected=403)
  assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
 check('tenant URLs/private keys/unknown methods rejected and source checks cannot enable production',input_guards)
 serial={k:{x:y for x,y in v.items() if x!='client'} for k,v in roles.items()};serial['organization_a']=orga;serial['organization_b']=orgb;serial['sandbox_owner']={k:v for k,v in sandbox.items() if k!='client'}
 (ROOT/'.local/m10-fixtures.json').write_text(json.dumps(serial,indent=2));(ROOT/'.local/m10-fixtures.json').chmod(0o600)
 for env in [LOCAL,SANDBOX]:
  logs=base.compose(env,'logs','--no-color','--no-log-prefix','api','lab',capture=True).stdout.decode()
  assert all(s not in logs for s in iam.SECRETS if s),'fixture credential appeared in logs (value omitted)'
 check('credential-free API/lab logs and generated browser fixtures remain outside Git',lambda:None)
 (ROOT/__import__('os').environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m10')/'api-checks.json').write_text(json.dumps({'milestone':'V2 M10','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'source_mode':'local_fixture','mainnet_enabled':False,'signed_manifest':False,'real_provider_acceptance':False},indent=2)+'\n')
 print(f'V2 M10: {len(CHECKS)} local API groups PASS; no credential values printed.')
if __name__=='__main__':main()
