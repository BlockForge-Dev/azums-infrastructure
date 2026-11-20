"""M11 adapter/key-boundary checks in development. Not real custody certification."""
from pathlib import Path
from datetime import datetime,timezone
from concurrent.futures import ThreadPoolExecutor
import copy,json,os,subprocess,time,urllib.request,urllib.error,uuid
import check_v2_m09 as base
from check_v2_m09 import iam,signup,sql,LOCAL,SANDBOX
from signer_customer_fixture import init,complete,customer_directory

ROOT=Path(__file__).resolve().parents[1];CHECKS=[];TRANSCRIPTS=[]
def check(name,work):work();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)
def endpoint(org):return '/v1/organizations/'+org+'/signers'
def provider(env,path,body=None,expected=200,token=None):
    if token is None:token=(ROOT/env['AZUMS_SECRET_DIRECTORY']/'signer_transport_token').read_text().strip()
    req=urllib.request.Request('http://127.0.0.1:'+env['AZUMS_SIGNER_PORT']+path,data=None if body is None else json.dumps(body).encode(),headers={'Content-Type':'application/json','Authorization':'Bearer '+token})
    opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:response=opener.open(req,timeout=8)
    except urllib.error.HTTPError as error:response=error
    with response:status=response.status;value=json.load(response)
    assert status==expected,f'fixture signer HTTP {status}, expected {expected} (body omitted)'
    return value
def independent(receipt,env=LOCAL):
    public=(ROOT/env['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text().strip()
    result=subprocess.run(['node','tools/verify_signer_fixture.cjs'],cwd=ROOT,input=json.dumps({'receipt':receipt,'provider_public_key':public}).encode(),capture_output=True)
    assert result.returncode==0,'independent Node/OpenSSL verifier failed (public payload omitted)'
def connect(client,org,key,profile='fixture_strict',network='solana-mainnet'):
    return client.call(endpoint(org)+'/bindings',{'profile':profile,'network_id':network,'wallet_reference':'fixture_wallet_alice','customer_public_key':key},expected=201)
def accept(client,org,receipt,expected=200):return client.call(endpoint(org)+'/operations/'+receipt['proof']['approval']['operation_id'],receipt,expected=expected)
def request(client,org,binding,asset='USDT_SOL',ttl=300,expected=201):return client.call(endpoint(org)+'/bindings/'+binding+'/requests',{'asset_id':asset,'asset_version':'2026-11-12.1','recipient':'fixture_wallet_bob','amount_raw':'1000000','ttl_seconds':ttl},expected=expected)
def main():
    base.wait_ready(LOCAL);base.wait_ready(SANDBOX)
    a=signup('m11-owner-a');b=signup('m11-owner-b');ca=a['client'];cb=b['client']
    orga=ca.call('/v1/organizations',{'name':'M11 Cedar Control'},expected=201)['organization']['id'];orgb=cb.call('/v1/organizations',{'name':'M11 Birch Control'},expected=201)['organization']['id']
    customer='m11-'+uuid.uuid4().hex[:12];pub=init(LOCAL,customer)['public_key'];shared={}
    def boundary():
        assert ca.call('/v1/system')['milestone'] in ['V2 M11','V2 M12','V2 M13','V2 M14','V2 M15','V2 M16','V2 M17','V2 M18','V2 M19','V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30']
        for container in [LOCAL['AZUMS_PROJECT_NAME']+'-api-1',LOCAL['AZUMS_PROJECT_NAME']+'-worker-1',LOCAL['AZUMS_PROJECT_NAME']+'-lab-1',SANDBOX['AZUMS_PROJECT_NAME']+'-api-1']:
            info=json.loads(subprocess.run(['docker','inspect',container],capture_output=True,check=True).stdout)[0]
            assert all('private.pk8' not in m['Source'] and 'signer_fixture_state' not in m.get('Name','') for m in info['Mounts'])
        info=json.loads(subprocess.run(['docker','inspect',LOCAL['AZUMS_PROJECT_NAME']+'-signer-fixture-1'],capture_output=True,check=True).stdout)[0]
        assert any('provider_private.pk8' in m['Source'] for m in info['Mounts'])
        assert all('customer_private' not in m['Source'] and m['Destination']!='/run/secrets/database_url' for m in info['Mounts'])
        assert (ROOT/LOCAL['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text()!=(ROOT/SANDBOX['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text()
        operator=(ROOT/LOCAL['AZUMS_SECRET_DIRECTORY']/'sandbox_token').read_text().strip();provider(LOCAL,'/v1/capabilities/fixture_strict',expected=401,token=operator)
    check('API/worker/lab lack provider and customer protocol private keys; separate signer has no DB credentials; environment keys differ',boundary)
    def capabilities():
        catalog=ca.call(endpoint(orga)+'/catalog');assert len(catalog['profiles'])==2 and not catalog['key_control_certified'] and not catalog['production_signing']
        for p in catalog['profiles']:assert all(p['capabilities'][k] is False for k in ['live_signing','policy_enforced','automated_sweep','key_control_certified'])
        bad={'profile':'arbitrary-real-provider','network_id':'solana-mainnet','wallet_reference':'fixture_wallet_alice','customer_public_key':pub};ca.call(endpoint(orga)+'/bindings',bad,expected=400)
        bad['profile']='fixture_strict';bad['private_key']='not-accepted';ca.call(endpoint(orga)+'/bindings',bad,expected=400)
    check('signed capability negotiation exposes fixture/observe-only modes without policy, sweep, custody or live claims',capabilities)
    def ownership():
        connected=connect(ca,orga,pub);approval=connected['approval'];shared['binding']=connected['binding_id']
        forged={'approval':approval,'customer_signature':'00'*64};provider(LOCAL,'/v1/execute',forged,expected=403)
        receipt=complete(LOCAL,customer,approval);independent(receipt);assert receipt['outcome']=='connected_fixture';accept(ca,orga,receipt);assert accept(ca,orga,receipt)['replayed'];TRANSCRIPTS.append(receipt)
        assert ca.call(endpoint(orga)+'/bindings/'+shared['binding'])['bindings'][0]['status']=='connected'
    check('connection requires possession of a separate customer protocol key; both signatures independently verified; receipt replay is idempotent',ownership)
    def tampering():
        pending=request(ca,orga,shared['binding']);original=pending['approval'];proof=complete(LOCAL,customer,original,offline=True)
        changes=[('environment','sandbox'),('organization_id',str(uuid.uuid4())),('binding_id',str(uuid.uuid4())),('profile','fixture_observe_only'),('network_id','base-mainnet'),('expires_at',original['expires_at']-1),('wallet_reference','fixture_wallet_other'),('operation_id',str(uuid.uuid4())),('nonce','cd'*32)]
        for field,value in changes:
            changed=copy.deepcopy(proof);changed['approval'][field]=value;provider(LOCAL,'/v1/execute',changed,expected=403)
        for field,value in [('asset_id','USDC_SOL'),('asset_version','old'),('token_identifier','spoof'),('recipient','fixture_wallet_eve'),('amount_raw','2000000'),('policy_reference','fixture_policy_other')]:
            changed=copy.deepcopy(proof);changed['approval']['intent'][field]=value;provider(LOCAL,'/v1/execute',changed,expected=403)
        receipt=provider(LOCAL,'/v1/execute',proof);independent(receipt);accept(ca,orga,receipt);TRANSCRIPTS.append(receipt);shared['signed']=receipt
        altered=copy.deepcopy(receipt);altered['provider_signature']='00'*64;accept(ca,orga,altered,expected=409)
        assert provider(LOCAL,'/v1/execute',proof)==receipt
    check('15 approval mutations fail at the signer; original customer approval yields only a non-transaction protocol result',tampering)
    def ttl_and_inputs():
        short=request(ca,orga,shared['binding'],ttl=1)['approval'];time.sleep(1.2);complete(LOCAL,customer,short,ok=False)
        for key,value in [('amount_raw','0'),('amount_raw','1.1'),('amount_raw',1),('recipient','0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913'),('ttl_seconds',301),('asset_id','USDT_BASE')]:
            body={'asset_id':'USDT_SOL','asset_version':'2026-11-12.1','recipient':'fixture_wallet_bob','amount_raw':'1000000','ttl_seconds':300};body[key]=value;ca.call(endpoint(orga)+'/bindings/'+shared['binding']+'/requests',body,expected=400)
        request(ca,orga,shared['binding'],asset='USDC_BASE',expected=400)
    check('TTL expiry, real wallet addresses, zero/floating amounts, wrong network and unsupported assets rejected',ttl_and_inputs)
    def observe():
        binding=connect(ca,orga,pub,profile='fixture_observe_only');receipt=complete(LOCAL,customer,binding['approval']);accept(ca,orga,receipt)
        request(ca,orga,binding['binding_id'],expected=403)
        forged=request(ca,orga,shared['binding'])['approval'];forged.update(binding_id=binding['binding_id'],profile='fixture_observe_only');complete(LOCAL,customer,forged,ok=False)
        row=ca.call(endpoint(orga)+'/bindings/'+binding['binding_id'])['bindings'][0];assert row['mode']=='observe_only' and not row['policy_enforced'] and not row['automated_sweep']
    check('observe-only connections cannot obtain signing results even with a valid customer proof',observe)
    roles={'owner':a}
    def roles_and_scopes():
        for role in ['admin','developer','operator','finance','approver','auditor']:
            account=signup('m11-'+role);roles[role]=account;ca.call('/v1/organizations/'+orga+'/invitations',{'email':account['email'],'role':role},expected=201);account['client'].call('/v1/invitations/accept',{'token':iam.mailbox(account['email'])['token']})
        for role,account in roles.items():
            client=account['client'];client.call(endpoint(orga)+'/bindings');client.call(endpoint(orga)+'/operations')
            request(client,orga,shared['binding'],expected=201 if role in ['owner','admin','developer','operator'] else 403)
            client.call(endpoint(orga)+'/bindings',{},expected=400 if role in ['owner','admin'] else 403)
        read=iam.key(ca,orga,['organization:read','signers:read']);reader=iam.Client(read['secret']);reader.call(endpoint(orga)+'/bindings');request(reader,orga,shared['binding'],expected=403)
        key=iam.key(ca,orga,['organization:read','signers:read','signers:write']);service=iam.Client(key['secret']);request(service,orga,shared['binding']);service.call(endpoint(orga)+'/bindings',{},expected=403)
        ca.call('/v1/organizations/'+orga+'/keys/'+key['id'],{},method='DELETE');service.call(endpoint(orga)+'/bindings',expected=401)
        shared['auditor']=roles['auditor']
    check('all seven roles enforce connection/request permissions; scoped keys cannot manage control bindings and revoke immediately',roles_and_scopes)
    def isolation():
        ca.call(endpoint(orgb)+'/bindings',expected=404);cb.call(endpoint(orga)+'/bindings',expected=404)
        cb.call(endpoint(orgb)+'/bindings/'+shared['binding'],expected=404)
        cb.call(endpoint(orgb)+'/operations/'+shared['signed']['proof']['approval']['operation_id'],expected=404)
        assert not cb.call(endpoint(orgb)+'/operations')['operations']
        accept(cb,orgb,shared['signed'],expected=404)
    check('real binding, approval and receipt IDs cannot be read or submitted under another tenant',isolation)
    def revocation():
        pending=request(ca,orga,shared['binding'])['approval'];row=ca.call(endpoint(orga)+'/bindings/'+shared['binding'])['bindings'][0]
        revoke=ca.call(endpoint(orga)+'/bindings/'+shared['binding']+'/revoke-challenge',{'expected_revision':row['revision']},expected=201)['approval']
        # Local disable is separate from external revocation: a customer-side result
        # can still exist, but cannot regain API authorization or be certified there.
        receipt=complete(LOCAL,customer,pending);accept(ca,orga,receipt,expected=409)
        revoked=complete(LOCAL,customer,revoke);independent(revoked);accept(ca,orga,revoked);TRANSCRIPTS.append(revoked)
        fresh=copy.deepcopy(pending);fresh['operation_id']=str(uuid.uuid4());fresh['nonce']='ab'*32;fresh['expires_at']=int(time.time())+300;complete(LOCAL,customer,fresh,ok=False)
        request(ca,orga,shared['binding'],expected=403)
        shared['revoked']=revoked
    check('local disable voids pending packages; externally approved revocation blocks signer requests without fabricating provider success',revocation)
    def persistence():
        base.compose(LOCAL,'restart','signer-fixture',capture=True)
        for _ in range(30):
            try:
                result=provider(LOCAL,'/v1/operations/'+shared['revoked']['proof']['approval']['operation_id']);assert result==shared['revoked'];break
            except (OSError,AssertionError):time.sleep(.2)
        else:raise AssertionError('fixture signer did not recover persistent evidence')
        independent(result)
        sid=uuid.UUID(shared['signed']['proof']['approval']['operation_id']);assert sql(f"UPDATE signer_operations SET approval='{{}}'::jsonb WHERE id='{sid}'",ok=False)!=0;assert sql(f"DELETE FROM signer_operations WHERE id='{sid}'",ok=False)!=0
        assert sql(f"UPDATE signer_bindings SET customer_public_key='{'00'*32}' WHERE id='{uuid.UUID(shared['binding'])}'",ok=False)!=0
    check('signer restart retains revocation/idempotency journal; database approval context and completed evidence are immutable',persistence)
    sandbox={}
    def environments():
        user=signup('m11-sandbox',SANDBOX);client=user['client'];org=client.call('/v1/organizations',{'name':'M11 Isolated Control'},expected=201)['organization']['id']
        name='m11-'+uuid.uuid4().hex[:12];key=init(SANDBOX,name)['public_key'];binding=connect(client,org,key,network='base-mainnet');receipt=complete(SANDBOX,name,binding['approval']);independent(receipt,SANDBOX);accept(client,org,receipt)
        pending=request(client,org,binding['binding_id'],asset='USDC_BASE')['approval'];receipt=complete(SANDBOX,name,pending);independent(receipt,SANDBOX);accept(client,org,receipt)
        provider(LOCAL,'/v1/execute',receipt['proof'],expected=403)
        sandbox.update(user,organization_id=org,customer=name,customer_public_key=key,binding_id=binding['binding_id'])
    check('separate sandbox completes Base protocol approval and cannot replay its proof into local signer',environments)
    def no_secrets_or_live():
        ca.call('/v1/organizations/'+orga+'/production/activate',{},expected=403)
        assert sql('SELECT count(*) FROM organizations WHERE production_enabled')=='0'
        for env in [LOCAL,SANDBOX]:
            logs=base.compose(env,'logs','--no-color','--no-log-prefix','api','signer-fixture',capture=True).stdout.decode()
            assert all(value not in logs for value in iam.SECRETS if value),'credential present in logs (value omitted)'
            assert (ROOT/env['AZUMS_SECRET_DIRECTORY']/'signer_transport_token').read_text().strip() not in logs
        events=ca.call('/v1/organizations/'+orga+'/audit')['events'];assert any(e['action']=='signer.fixture_receipt_verified' for e in events)
    check('fixture protocol results never enable production and credential-free audit/logs retain actor and operation metadata',no_secrets_or_live)
    # Leave a usable connected fixture for console QA without reviving the revoked one.
    fresh=connect(ca,orga,pub);accept(ca,orga,complete(LOCAL,customer,fresh['approval']))
    serial={k:{x:y for x,y in v.items() if x!='client'} for k,v in roles.items()};serial.update(organization_a=orga,organization_b=orgb,customer=customer,customer_public_key=pub,binding_id=fresh['binding_id'],sandbox_owner={k:v for k,v in sandbox.items() if k!='client'})
    (ROOT/'.local/m11-fixtures.json').write_text(json.dumps(serial,indent=2));(ROOT/'.local/m11-fixtures.json').chmod(0o600)
    out=ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m11');out.mkdir(parents=True,exist_ok=True)
    (out/'api-checks.json').write_text(json.dumps({'milestone':'V2 M11','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'independent_crypto_implementation':'Node/OpenSSL verifies Rust/ring protocol signatures','independent_custody_certification':False,'customer_asset_signing':False,'real_signer_partner_acceptance':False,'mainnet_enabled':False},indent=2)+'\n')
    (out/'protocol-transcripts.json').write_text(json.dumps({'purpose':'Public fixture protocol proofs, not asset transactions','receipts':TRANSCRIPTS,'independently_certified':False},indent=2)+'\n')
    print(f'V2 M11: {len(CHECKS)} local adapter API groups PASS; real custody certification remains open.')
if __name__=='__main__':main()
