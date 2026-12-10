"""Pure command wiring; zero Docker, SSH or provider calls."""
import copy
import re
import unittest
from pathlib import Path
import native_window_operator_command as op


class CommandTests(unittest.TestCase):
    def fixture(self):
        image = 'sha256:'+'1'*64
        rust = (Path(__file__).resolve().parents[4]/'.local/rsg02/20261121T222247Z-5e023960/native-stamp-completion-local/source/crates/platform/src/lib.rs').read_text()
        environment_name = re.search(r'let environment = env::var\("([A-Z_]+)"\)', rust).group(1)
        common = {'image': image, 'user': '10001:10001', 'read_only': True, 'labels': {'com.azums.source-sha256': op.SOURCE},
                  'environment': {environment_name: 'staging', 'AZUMS_BROWSER_ORIGIN': 'https://staging.getazums.com', 'AZUMS_NATIVE_WALLETS_ENABLED': 'false', 'AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED': 'false', 'AZUMS_PAYSTACK_ENABLED': 'false', 'AZUMS_DATABASE_URL_FILE': '/run/secrets/database_url'},
                  'volumes': [{'source': '/opt/azums/private/'+name, 'target': '/run/secrets/'+name, 'read_only': True} for name in ['database_url', 'identity_key', 'sandbox_token']]}
        params = {'image_id': image, 'source_sha256': op.SOURCE, 'window_id': '00000000-0000-4000-8000-000000000111', 'policy_sha256': op.POLICY, 'execution_approved': True, 'provider_source': '/opt/azums/private/turnkey-reader', 'action': 'prepare'}
        return common, params

    def test_policy_only_wrong_source_image_and_environment_are_rejected(self):
        for field, value in [('execution_approved', False), ('source_sha256', '0'*64), ('policy_sha256', '0'*64), ('image_id', 'latest'), ('window_id', op.ATTEMPT)]:
            c,p=self.fixture();p[field]=value
            with self.subTest(field=field),self.assertRaises(Exception):op.prepare(c,**p)
        c,p=self.fixture();c['environment']['AZUMS_ENV']='production'
        with self.assertRaises(Exception):op.prepare(c,**p)
        c,p=self.fixture();c['environment']['AZUMS_BROWSER_ORIGIN']='https://getazums.com'
        with self.assertRaises(Exception):op.prepare(c,**p)
        for field,value in [('user','root'),('read_only',False),('ports',['8080:8080'])]:
            c,p=self.fixture();c[field]=value
            with self.subTest(field=field),self.assertRaises(Exception):op.prepare(c,**p)

    def test_only_private_operator_gets_reader_and_operator_database_mounts(self):
        c,p=self.fixture();before=copy.deepcopy(c);value=op.prepare(c,**p)
        self.assertEqual(c,before)
        text=' '.join(value.args)
        self.assertIn('target=/run/secrets/operator_database_url,readonly',text)
        self.assertIn('target=/run/secrets/turnkey_platform,readonly',text)
        self.assertNotIn('target=/run/secrets/database_url,readonly',text)
        self.assertIn('AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED=false',text)
        self.assertEqual(value.provider_read_ceiling,8)
        self.assertEqual(value.provider_submission_ceiling,0)

    def test_native_authorization_uses_stdin_and_never_arguments_or_repr(self):
        c,p=self.fixture();p.update(action='submit',stdin=b'isolated-sensitive-native-approval');value=op.prepare(c,**p)
        self.assertEqual(value.stdin,p['stdin']);self.assertNotIn('isolated-sensitive',' '.join(value.args));self.assertNotIn('isolated-sensitive',repr(value));self.assertIn('-i',value.args)
        self.assertEqual(value.provider_submission_ceiling,1);self.assertEqual(value.provider_read_ceiling,0)
        self.assertIn('core=0',value.args)

    def test_wrong_writable_extra_or_traversing_mount_is_rejected(self):
        for change in ['writable','extra','traversal','provider-path']:
            c,p=self.fixture()
            if change=='writable':c['volumes'][0]['read_only']=False
            elif change=='extra':c['volumes'].append(c['volumes'][0])
            elif change=='traversal':c['volumes'][0]['source']='/opt/azums/../../etc/shadow'
            else:p['provider_source']='/etc/shadow'
            with self.subTest(change=change),self.assertRaises(Exception):op.prepare(c,**p)

    def test_no_generic_sign_export_recovery_broadcast_or_unbounded_stdin(self):
        for action in ['sign','export','recover','broadcast','fund']:
            c,p=self.fixture();p['action']=action
            with self.assertRaises(Exception):op.prepare(c,**p)
        for raw in [None,b'',b'x'*65537]:
            c,p=self.fixture();p.update(action='submit',stdin=raw)
            with self.assertRaises(Exception):op.prepare(c,**p)

    def test_reconcile_targets_only_original_activity_and_has_no_submit(self):
        c,p=self.fixture();p.update(action='reconcile',activity_id='00000000-0000-4000-8000-000000000222');value=op.prepare(c,**p)
        self.assertEqual(value.args[-3:],['native-window-reconcile',p['window_id'],p['activity_id']]);self.assertIsNone(value.stdin);self.assertEqual(value.provider_submission_ceiling,0)


if __name__=='__main__':unittest.main(verbosity=2)
