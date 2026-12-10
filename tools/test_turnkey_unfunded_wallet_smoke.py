"""Isolated guards for the one-write smoke operator; no credentials/providers."""
import contextlib,copy,json,tempfile,unittest,uuid
from pathlib import Path
from unittest.mock import patch
import turnkey_unfunded_wallet_smoke as smoke


@contextlib.contextmanager
def fixture_directory():
    base=(smoke.ROOT/'.local/tmp').resolve();base.mkdir(exist_ok=True)
    assert base.is_relative_to(smoke.ROOT.resolve())
    with tempfile.TemporaryDirectory(dir=base) as directory:
        assert Path(directory).resolve().is_relative_to(base)
        yield directory


class Fake:
    def __init__(self,fail=None):self.public='fixture-public';self.reads=0;self.writes=0;self.calls=[];self.fail=fail;self.body=None
    def call(self,path,parameters,write=False):
        self.calls.append((path,write))
        if write:
            self.writes+=1;self.body=copy.deepcopy(parameters)
            if self.fail=='write':raise TimeoutError('isolated uncertain result')
            return activity(self.body)
        self.reads+=1
        if path=='whoami':return {'organizationId':smoke.ORG,'userId':str(uuid.uuid4()) if self.fail=='identity' else smoke.OWNER}
        if path=='get_organization_configs':return {'configs':{'quorum':{'userIds':[smoke.OWNER]}}}
        if path=='list_users':return {'users':[{'userId':smoke.OWNER,'authenticators':[],'oauthProviders':[],'apiKeys':[{'credential':{'publicKey':self.public}}]}]}
        if path=='list_wallets':return {'wallets':[{'walletId':smoke.OLD_WALLET}]+([{'walletId':NEW}] if self.writes else [])}
        if path=='get_activity':return activity(self.body)
        if path=='list_wallet_accounts':return {'accounts':[{**expected,'walletId':NEW,'address':address} for expected,address in zip(smoke.ACCOUNTS,ADDRESSES)]}
        raise AssertionError('Unexpected simulated request')


NEW='17bed5a4-c2c6-421f-bafa-a1bf8e33edce';ACT='33f6d49b-bae5-45d3-a2cc-d2bd04f6d321'
ADDRESSES=['11111111111111111111111111111111','0x'+'2'*40]
def body():return {'type':'ACTIVITY_TYPE_CREATE_WALLET','organizationId':smoke.ORG,'parameters':{'walletName':'isolated','accounts':copy.deepcopy(smoke.ACCOUNTS),'mnemonicLength':12}}
def activity(request):return {'activity':{'id':ACT,'organizationId':smoke.ORG,'type':'ACTIVITY_TYPE_CREATE_WALLET','status':'ACTIVITY_STATUS_COMPLETED','intent':{'createWalletIntent':copy.deepcopy(request['parameters'])},'result':{'createWalletResult':{'walletId':NEW,'addresses':ADDRESSES[:]}}}}


class Tests(unittest.TestCase):
    def test_success_uses_seven_reads_and_one_write_with_correct_paths(self):
        with fixture_directory() as directory:
            client=Fake();report=smoke.run(client,Path(directory))
            self.assertEqual((client.reads,client.writes),(7,1));self.assertTrue(report['exactly_one_wallet_added']);self.assertFalse(report['customer_ownership_acceptance']);self.assertFalse(report['passkey_used'])

    def test_bad_preflight_never_creates_or_claims_dispatch(self):
        with fixture_directory() as directory:
            folder=Path(directory);client=Fake('identity')
            with self.assertRaises(AssertionError):smoke.run(client,folder)
            self.assertEqual(client.writes,0);self.assertFalse((folder/'dispatch.json').exists())

    def test_uncertain_write_is_durably_held_before_effect_and_never_repeated(self):
        with fixture_directory() as directory:
            folder=Path(directory);client=Fake('write')
            with self.assertRaises(TimeoutError):smoke.run(client,folder)
            retained=(folder/'dispatch.json').read_bytes();self.assertEqual(json.loads(retained)['state'],'possibly_submitted')
            with self.assertRaises(AssertionError):smoke.run(client,folder)
            self.assertEqual(client.writes,1);self.assertEqual((folder/'dispatch.json').read_bytes(),retained)

    def test_activity_binding_requires_original_id_org_type_and_parameters(self):
        request=body()
        for field,value in [('id',str(uuid.uuid4())),('organizationId',str(uuid.uuid4())),('type','ACTIVITY_TYPE_SIGN_TRANSACTION'),('status','ACTIVITY_STATUS_PENDING')]:
            response=activity(request);response['activity'][field]=value
            with self.subTest(field=field),self.assertRaises(AssertionError):smoke.checked_activity(response,request,ACT)
        for mutate in [lambda i:i.update(walletName='different'),lambda i:i.update(mnemonicLength=24),lambda i:i['accounts'].append(copy.deepcopy(i['accounts'][0])),lambda i:i['accounts'][0].update(path='different')]:
            response=activity(request);mutate(response['activity']['intent']['createWalletIntent'])
            with self.assertRaises((AssertionError,KeyError)):smoke.checked_activity(response,request,ACT)

    def test_provider_default_fields_are_allowed_but_exact_two_derivations_required(self):
        request=body();response=activity(request)
        for row in response['activity']['intent']['createWalletIntent']['accounts']:row['providerDefault']='harmless'
        smoke.checked_activity(response,request,ACT)

    def test_account_readback_rejects_wrong_wallet_or_derivation(self):
        rows=[{**expected,'walletId':NEW,'address':address} for expected,address in zip(smoke.ACCOUNTS,ADDRESSES)]
        smoke.checked_accounts({'accounts':rows},NEW,ADDRESSES)
        changed=copy.deepcopy(rows);changed[0]['walletId']=smoke.OLD_WALLET
        with self.assertRaises(AssertionError):smoke.checked_accounts({'accounts':changed},NEW,ADDRESSES)
        changed=copy.deepcopy(rows);changed[1]['path']=rows[0]['path']
        with self.assertRaises(AssertionError):smoke.checked_accounts({'accounts':changed},NEW,ADDRESSES)

    def test_client_rejects_wrong_org_endpoint_type_and_eighth_read_without_network(self):
        client=object.__new__(smoke.Client);client.reads=0;client.writes=0;client.end=smoke.time.monotonic()+60
        client.http=type('Forbidden',(),{'open':lambda *a,**k:(_ for _ in ()).throw(AssertionError('network must never be called'))})()
        cases=[('/evil',{'organizationId':smoke.ORG},False),('whoami',{'organizationId':str(uuid.uuid4())},False),('sign_transaction',body(),True),('create_wallet',{**body(),'type':'ACTIVITY_TYPE_SIGN_TRANSACTION'},True)]
        for path,parameters,write in cases:
            with self.subTest(path=path),self.assertRaises(AssertionError):client.call(path,parameters,write)
        client.reads=7
        with self.assertRaises(AssertionError):client.call('whoami',{'organizationId':smoke.ORG})


if __name__=='__main__':unittest.main(verbosity=2)
