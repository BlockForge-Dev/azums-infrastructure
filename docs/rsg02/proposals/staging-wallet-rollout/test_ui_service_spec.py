"""Offline tests: only two existing staging UI services can be replaced."""
import copy,unittest
from ui_service_spec import prepare,OLD
class UI(unittest.TestCase):
    def values(self):
        return {name:{'Image':OLD,'State':{'Running':True},'Config':{'Cmd':['node','.output/server/index.mjs'] if name=='web' else ['node','tools/hosted-renderer.mjs'],'Labels':{'com.docker.compose.project':'azums-staging','com.docker.compose.service':name},'Env':['NODE_ENV=production','AZUMS_HOSTED_ORIGIN=https://staging.getazums.com']},'HostConfig':{'PortBindings':{},'Privileged':False},'Mounts':[],'NetworkSettings':{'Networks':{'azums_hosted_ingress':{'IPAddress':'172.29.45.'+str(13+i),'Aliases':[name]}}}} for i,name in enumerate(['web','presentation'])}
    def test_preserves_commands_and_addresses_without_mutating_input(self):
        values=self.values();saved=copy.deepcopy(values);out=prepare(values,'sha256:'+'a'*64)
        self.assertEqual(values,saved);self.assertEqual(set(out['services']),{'web','presentation'})
        for name,item in out['services'].items():self.assertEqual(item['command'],values[name]['Config']['Cmd']);self.assertFalse(item.get('volumes'));self.assertFalse(item.get('ports'));self.assertEqual(item['user'],'node')
    def test_provider_or_database_credentials_refused(self):
        for key in ['AZUMS_DATABASE_URL','AZUMS_TURNKEY_SETTINGS','API_KEY','SMTP_PASSWORD']:
            values=self.values();values['web']['Config']['Env'].append(key+'=unusable')
            with self.assertRaises(AssertionError):prepare(values,'sha256:'+'a'*64)
    def test_production_service_and_foreign_network_refused(self):
        values=self.values();values['web']['Config']['Labels']['com.docker.compose.project']='production'
        with self.assertRaises(AssertionError):prepare(values,'sha256:'+'a'*64)
        values=self.values();values['web']['NetworkSettings']['Networks']['other']={'IPAddress':'172.30.0.2'}
        with self.assertRaises(AssertionError):prepare(values,'sha256:'+'a'*64)
    def test_third_service_or_mount_refused(self):
        values=self.values();values['api']={}
        with self.assertRaises(AssertionError):prepare(values,'sha256:'+'a'*64)
        values=self.values();values['presentation']['Mounts']=[{'Destination':'/run/key'}]
        with self.assertRaises(AssertionError):prepare(values,'sha256:'+'a'*64)
if __name__=='__main__':unittest.main()
