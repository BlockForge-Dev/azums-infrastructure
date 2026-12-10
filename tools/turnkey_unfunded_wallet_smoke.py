"""One API-key-authenticated unfunded wallet in the retained operator test org.

Private local diagnostic, not an HTTP backend or customer enrollment bypass.
No parent provisioning, credential mutation, signing, export, funding or broadcast.
Default is inert. An uncertain write is never repeated.
"""
import argparse,base64,datetime,hashlib,json,os,re,time,uuid
from pathlib import Path
from urllib.request import Request,build_opener,HTTPRedirectHandler,ProxyHandler
from urllib.error import HTTPError
from cryptography.hazmat.primitives import hashes,serialization
from cryptography.hazmat.primitives.asymmetric import ec

ROOT=Path(__file__).resolve().parents[1]
ORG='94dbb0ce-1d15-48d1-a834-51f7699c8db0'
OWNER='2068deca-a150-4b0e-9f6f-572faf550c25'
OLD_WALLET='eb299ca3-1f2d-5d10-88e1-c121bd5fa843'
CASE=ROOT/'.local/provider-tests/passkey-free-wallet-20261124'
ACCOUNTS=[{'curve':'CURVE_ED25519','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/501'/0'/0'",'addressFormat':'ADDRESS_FORMAT_SOLANA'},
          {'curve':'CURVE_SECP256K1','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/60'/0'/0/0",'addressFormat':'ADDRESS_FORMAT_ETHEREUM'}]
QUERIES={'whoami','get_organization_configs','list_users','list_wallets','get_activity','list_wallet_accounts'}


def save(path,value):
    with path.open('x',encoding='utf-8') as out:
        json.dump(value,out,indent=2);out.flush();os.fsync(out.fileno())


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self,*args,**kwargs):return None


class Client:
    def __init__(self,credential):
        assert credential['role']=='customer_local' and credential.get('organization_id') in (None,ORG)
        self.key=serialization.load_der_private_key(base64.b64decode(credential['private_key_pkcs8'],validate=True),password=None)
        assert isinstance(self.key,ec.EllipticCurvePrivateKey) and isinstance(self.key.curve,ec.SECP256R1)
        public=self.key.public_key().public_bytes(serialization.Encoding.X962,serialization.PublicFormat.CompressedPoint).hex()
        assert public==credential['public_key'];self.public=public
        self.http=build_opener(ProxyHandler({}),NoRedirect());self.reads=0;self.writes=0;self.end=time.monotonic()+180

    def call(self,path,parameters,write=False):
        assert time.monotonic()<self.end and parameters['organizationId']==ORG
        if write:
            assert path=='create_wallet' and self.writes==0
            assert parameters['type']=='ACTIVITY_TYPE_CREATE_WALLET' and parameters['parameters']['accounts']==ACCOUNTS
            self.writes+=1
        else:
            assert path in QUERIES and self.reads<7;self.reads+=1
        body=json.dumps(parameters,separators=(',',':')).encode()
        signature=self.key.sign(body,ec.ECDSA(hashes.SHA256())).hex()
        stamp={'publicKey':self.public,'signature':signature,'scheme':'SIGNATURE_SCHEME_TK_API_P256'}
        encoded=base64.urlsafe_b64encode(json.dumps(stamp,separators=(',',':')).encode()).rstrip(b'=').decode()
        url='https://api.turnkey.com/public/v1/'+('submit/' if write else 'query/')+path
        request=Request(url,data=body,headers={'X-Stamp':encoded,'Content-Type':'application/json','User-Agent':'Azums-Unfunded-ApiKey-Smoke/1'})
        try:
            with self.http.open(request,timeout=min(20,max(1,self.end-time.monotonic()))) as response:
                raw=response.read(2_000_001);assert len(raw)<=2_000_000
                return json.loads(raw)
        except HTTPError as error:
            # Never print provider request stamps, credentials or raw errors.
            raise RuntimeError('Turnkey rejected '+path+' with HTTP '+str(error.code)) from None


def query(client,name,**fields):return client.call(name,{'organizationId':ORG,**fields})


def wallets(value):
    rows=value['wallets'];assert isinstance(rows,list) and len(rows)<100
    ids=[str(uuid.UUID(row['walletId'])) for row in rows];assert len(ids)==len(set(ids))
    return set(ids)


def preflight(client,folder):
    identity=query(client,'whoami');assert identity['organizationId']==ORG and identity['userId']==OWNER
    config=query(client,'get_organization_configs');assert config['configs']['quorum']['userIds']==[OWNER]
    users=query(client,'list_users')['users'];assert len(users)==1 and users[0]['userId']==OWNER
    user=users[0];assert user.get('authenticators')==[] and user.get('oauthProviders')==[]
    keys=user['apiKeys'];assert len(keys)==1 and keys[0]['credential']['publicKey']==client.public
    before=wallets(query(client,'list_wallets'));assert before=={OLD_WALLET},'Inspect existing or uncertain extra wallets instead of creating another'
    save(folder/'preflight.json',{'organization_id':ORG,'root_user':OWNER,'root_is_existing_local_api_key':True,
      'passkeys_registered':0,'before_wallets':sorted(before),'provider_reads':client.reads})
    return before


def checked_activity(value,body,expected_id=None):
    activity=value['activity']
    assert activity['organizationId']==ORG and activity['type']=='ACTIVITY_TYPE_CREATE_WALLET'
    assert activity['status']=='ACTIVITY_STATUS_COMPLETED','Original activity must be reconciled; never repeat creation'
    uuid.UUID(activity['id'])
    if expected_id is not None:assert activity['id']==expected_id
    intent=activity['intent']['createWalletIntent']
    assert intent['walletName']==body['parameters']['walletName']
    if 'mnemonicLength' in intent:assert intent['mnemonicLength']==12
    accounts=intent['accounts'];assert isinstance(accounts,list) and len(accounts)==2
    by_path={row['path']:row for row in accounts};assert len(by_path)==2
    for expected in ACCOUNTS:
        assert all(by_path[expected['path']].get(k)==v for k,v in expected.items())
    wallet=activity['result']['createWalletResult'];uuid.UUID(wallet['walletId'])
    assert isinstance(wallet['addresses'],list) and len(wallet['addresses'])==2
    assert all(isinstance(address,str) for address in wallet['addresses']) and len(set(wallet['addresses']))==2
    return activity,wallet


def checked_accounts(value,wallet_id,addresses):
    rows=value['accounts'];assert isinstance(rows,list) and len(rows)==2
    found={row['path']:row for row in rows};assert len(found)==2
    result=[]
    for expected,network in zip(ACCOUNTS,['solana_devnet','base_sepolia']):
        row=found[expected['path']]
        assert row['walletId']==wallet_id and all(row[k]==v for k,v in expected.items())
        address=row['address'];assert address in addresses
        if network=='base_sepolia':assert re.fullmatch('0x[0-9a-fA-F]{40}',address)
        else:
            alphabet='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';number=0
            for char in address:number=number*58+alphabet.index(char)
            decoded=b'\0'*(len(address)-len(address.lstrip('1')))+number.to_bytes((number.bit_length()+7)//8,'big')
            assert len(decoded)==32
        result.append({'network':network,'address':address,'derivation_path':expected['path']})
    return result


def run(client,folder):
    assert not (folder/'dispatch.json').exists(),'Original write may have happened; reconcile instead of creating again'
    before=preflight(client,folder)
    body={'type':'ACTIVITY_TYPE_CREATE_WALLET','timestampMs':str(int(time.time()*1000)),'organizationId':ORG,
      'parameters':{'walletName':'Azums UNFUNDED API-key smoke 2026-11-24','accounts':ACCOUNTS,'mnemonicLength':12}}
    save(folder/'frozen-request.json',body)
    # The claim is durable before the only effect. Any exception leaves it held.
    save(folder/'dispatch.json',{'state':'possibly_submitted','body_sha256':hashlib.sha256(json.dumps(body,separators=(',',':')).encode()).hexdigest(),
      'one_creation_only':True,'no_automatic_retry':True,'organization_id':ORG})
    response=client.call('create_wallet',body,write=True);save(folder/'original-response.private.json',response)
    activity=response['activity'];uuid.UUID(activity['id'])
    readback=query(client,'get_activity',activityId=activity['id']);save(folder/'activity-readback.private.json',readback)
    activity,wallet=checked_activity(readback,body,activity['id'])
    assert wallet['walletId'] not in before
    after=wallets(query(client,'list_wallets'));assert after==before|{wallet['walletId']}
    accounts=query(client,'list_wallet_accounts',walletId=wallet['walletId'],paginationOptions={'limit':'100'})
    save(folder/'accounts-readback.private.json',accounts)
    verified=checked_accounts(accounts,wallet['walletId'],wallet['addresses'])
    report={'status':'PASS_GENUINE_PASSKEY_FREE_UNFUNDED_WALLET_CREATION','observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),
      'organization_id':ORG,'provider_activity_id':activity['id'],'wallet_id':wallet['walletId'],'accounts':verified,
      'authentication':'existing isolated test API key','passkey_used':False,'provider_reads':client.reads,'provider_creation_posts':client.writes,
      'exactly_one_wallet_added':True,'existing_wallet_preserved':True,'new_suborganization_created':False,
      'operator_controlled_smoke_test':True,'customer_ownership_acceptance':False,'platform_database_changed':False,
      'signing_export_funding_broadcast_requested':False,'production_ready':False,'real_balance_observations_performed':False}
    save(folder/'report.json',report);return report


def main():
    parser=argparse.ArgumentParser();parser.add_argument('--execute',action='store_true');args=parser.parse_args()
    if not args.execute:print(json.dumps({'status':'INERT_PASSKEY_FREE_SMOKE_ONLY','provider_requests':0}));return
    assert not CASE.exists(),'Preserve the original run and reconcile any original result; do not repeat'
    CASE.mkdir(parents=True)
    save(CASE/'execution-scope.json',{'observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),
      'authority':'Latest direct user instruction: remove passkey friction and try genuine wallet creation',
      'scope':'One unfunded API-key-only wallet in the existing isolated operator test child; not founder customer ownership',
      'organization_id':ORG,'existing_root_user':OWNER,'provider_read_ceiling':7,'provider_creation_ceiling':1,
      'parent_permissions_changed':False,'customer_financial_state_changed':False,
      'signing_export_funding_broadcast_authorized':False,'no_automatic_write_retry':True})
    credential=json.loads((ROOT/'.local/provider-secrets/turnkey-customer-local.json').read_text())
    client=Client(credential)
    try:report=run(client,CASE)
    except Exception as error:
        save(CASE/'held.json',{'status':'HELD_RECONCILE_ORIGINAL_NO_CREATE_RETRY','error_type':type(error).__name__,
          'reason':str(error) if isinstance(error,RuntimeError) else 'Provider response failed exact verification',
          'provider_reads':client.reads,'provider_write_calls':client.writes,'may_have_created_wallet':(CASE/'dispatch.json').exists()})
        print(json.dumps({'status':'HELD_RECONCILE_ORIGINAL_NO_CREATE_RETRY','provider_write_calls':client.writes}));raise SystemExit(1) from None
    print(json.dumps(report))

if __name__=='__main__':main()
