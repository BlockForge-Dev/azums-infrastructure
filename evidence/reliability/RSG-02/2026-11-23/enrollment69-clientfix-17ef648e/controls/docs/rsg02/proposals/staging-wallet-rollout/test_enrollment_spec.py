"""Offline exact-tenant enrollment configuration tests, no service changes."""
import copy,unittest
from enrollment_spec import prepare,scope,CANDIDATE,CONTINUATION,ORG,OWNER,PARENT
from service_spec import prepare as foundation
import test_service_spec
class Enrollment(unittest.TestCase):
    def initial(self):return foundation(test_service_spec.Scope().fixture(),'sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b','/opt/azums/rsg02/staging-wallet-activation/approved/private/runtime_database_url','3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a')
    def path(self):return '/opt/azums/rsg02/staging-wallet-activation/enrollment_'+CANDIDATE+'/manual-scope.json'
    def test_one_owner_one_candidate_exact_expiry(self):
        value=scope(1795381200)
        self.assertEqual(value['attempt_id'],CANDIDATE);self.assertEqual(value['continuation_id'],CONTINUATION)
        self.assertEqual((value['organization_id'],value['owner_id'],value['provider_parent']),(ORG,OWNER,PARENT))
        self.assertEqual(value['expires_epoch']-value['issued_epoch'],900)
    def test_only_manual_scope_and_wallet_read_flag_added(self):
        before=self.initial();saved=copy.deepcopy(before);after=prepare(before,self.path());self.assertEqual(before,saved)
        service=after['services']['api'];self.assertEqual(len(service['volumes']),4)
        service['volumes'].pop();service['environment'].pop('AZUMS_MANUAL_WALLET_ENROLLMENT_FILE');service['environment']['AZUMS_NATIVE_WALLETS_ENABLED']='false'
        self.assertEqual(after,before)
    def test_provider_key_in_app_is_refused(self):
        before=self.initial();before['services']['api']['environment']['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE']='/run/key'
        with self.assertRaises(AssertionError):prepare(before,self.path())
    def test_financial_dispatch_is_refused(self):
        before=self.initial();before['services']['api']['environment']['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED']='true'
        with self.assertRaises(AssertionError):prepare(before,self.path())
    def test_foreign_target_or_second_service_is_refused(self):
        before=self.initial();before['services']['api']['environment']['AZUMS_ENV']='production'
        with self.assertRaises(AssertionError):prepare(before,self.path())
        before=self.initial();before['services']['worker']={}
        with self.assertRaises(AssertionError):prepare(before,self.path())
    def test_scope_path_outside_reviewed_folder_is_refused(self):
        with self.assertRaises(AssertionError):prepare(self.initial(),'/opt/azums/production/scope.json')
if __name__=='__main__':unittest.main()
