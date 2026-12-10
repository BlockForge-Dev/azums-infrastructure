"""Offline target/preservation/credential tests; no network or service change."""
import copy
import unittest
from service_spec import prepare,OLD_IMAGE

class Scope(unittest.TestCase):
    def fixture(self):
        return {'Image':OLD_IMAGE,'Config':{'User':'10001:10001','Labels':{'com.docker.compose.project':'azums-staging','com.docker.compose.service':'api'},
            'Env':['AZUMS_ENV=staging','AZUMS_BROWSER_ORIGIN=https://staging.getazums.com','AZUMS_HOSTED_ORIGIN=https://staging.getazums.com','AZUMS_TRUSTED_PROXY_IP=172.29.45.10','AZUMS_MAIL_DELIVERY=smtp','AZUMS_MAIL_RECIPIENTS=qa@example.test','AZUMS_IDENTITY_KEY_FILE=/run/secrets/identity_key','AZUMS_SANDBOX_TOKEN_FILE=/run/secrets/sandbox_token','AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE=/run/old-provider','AZUMS_PAYSTACK_ENABLED=true']},
            'HostConfig':{'Privileged':False,'PortBindings':{}},'Mounts':[{'Type':'bind','RW':False,'Source':'/private/staging/'+x,'Destination':'/run/secrets/'+x} for x in ['identity_key','sandbox_token']]+[{'Type':'bind','RW':False,'Source':'/private/old-superuser-url','Destination':'/run/secrets/database_url'}],
            'NetworkSettings':{'Networks':{'azums_hosted_ingress':{'IPAddress':'172.29.45.12','Aliases':['staging-api']},'azums-staging_backend':{'IPAddress':'172.30.0.2','Aliases':['api']}}}}
    def result(self,value):return prepare(value,'sha256:'+'a'*64,'/opt/azums/rsg02/staging-wallet-activation/approved/secrets/runtime_database_url','b'*64)
    def test_only_api_and_original_identity_networks_are_preserved(self):
        old=self.fixture();before=copy.deepcopy(old);out=self.result(old);self.assertEqual(old,before)
        self.assertEqual(list(out['services']),['api']);api=out['services']['api'];self.assertEqual(api['networks']['azums_hosted_ingress']['ipv4_address'],'172.29.45.12')
        self.assertEqual(api['environment']['AZUMS_IDENTITY_KEY_FILE'],'/run/secrets/identity_key');self.assertEqual(len(api['volumes']),3)
        self.assertNotIn('/private/old-superuser-url',str(out));self.assertNotIn('/run/old-provider',str(out));self.assertEqual(api['environment']['AZUMS_PAYSTACK_ENABLED'],'false')
    def test_wrong_project_service_image_and_runtime_are_denied(self):
        for change in [lambda c:c['Config']['Labels'].update({'com.docker.compose.project':'production'}),lambda c:c['Config']['Labels'].update({'com.docker.compose.service':'postgres'}),lambda c:c.update(Image='sha256:'+'f'*64),lambda c:c['Config'].update(User='root'),lambda c:c['HostConfig'].update(Privileged=True)]:
            c=self.fixture();change(c)
            with self.assertRaises(ValueError):self.result(c)
    def test_secret_rebinding_and_gateway_drift_are_denied(self):
        for change in [lambda c:c['Mounts'][0].update(RW=True),lambda c:c['Mounts'].pop(0),lambda c:c['Config']['Env'].append('AZUMS_DATABASE_URL=FORBIDDEN_DIRECT_CREDENTIAL'),lambda c:c['NetworkSettings']['Networks'].update({'production_backend':{'IPAddress':'172.20.0.2'}})]:
            c=self.fixture();change(c)
            with self.assertRaises(ValueError):self.result(c)
    def test_no_external_or_parent_credential_path(self):
        for path in ['/tmp/runtime_database_url','/opt/azums/rsg02/staging-wallet-activation/../runtime_database_url','/opt/azums/rsg02/staging-wallet-activation/a/operator_database_url']:
            with self.assertRaises(ValueError):prepare(self.fixture(),'sha256:'+'a'*64,path,'b'*64)

if __name__=='__main__':unittest.main()
