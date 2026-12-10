"""No Docker: ensure the reviewed upgrade cannot open financial/provider scope."""
import copy,unittest
import test_enrollment_spec as fixtures
from replacement_service_spec import prepare,SOURCE,OLD

class ReplacementService(unittest.TestCase):
    def test_changes_only_image_and_source_label(self):
        before=fixtures.Enrollment().initial();saved=copy.deepcopy(before)
        after=prepare(before,'sha256:'+'a'*64,SOURCE)
        self.assertEqual(before,saved)
        after['services']['api']['image']=OLD
        after['services']['api']['labels']['com.azums.source-sha256']=before['services']['api']['labels']['com.azums.source-sha256']
        self.assertEqual(after,before)
    def test_any_open_financial_gate_is_rejected(self):
        for key in ['AZUMS_NATIVE_WALLETS_ENABLED','AZUMS_PAYSTACK_ENABLED','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED']:
            before=fixtures.Enrollment().initial();before['services']['api']['environment'][key]='true'
            with self.subTest(key=key),self.assertRaises(AssertionError):prepare(before,'sha256:'+'a'*64,SOURCE)
    def test_extra_authority_mount_or_scope_is_rejected(self):
        for kind in ['mount','manual','provider','replacement']:
            before=fixtures.Enrollment().initial();api=before['services']['api']
            if kind=='mount':api['volumes'].append({'target':'/run/secrets/operator_database_url','read_only':True})
            else:
                key={'manual':'AZUMS_MANUAL_WALLET_ENROLLMENT_FILE','provider':'AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE','replacement':'AZUMS_UNUSED_PREPARATION_REPLACEMENT_ENABLED'}[kind]
                api['environment'][key]='unexpected'
            with self.subTest(kind=kind),self.assertRaises(AssertionError):prepare(before,'sha256:'+'a'*64,SOURCE)
    def test_wrong_origin_revision_image_or_service_rejected(self):
        for image,source in [(OLD,SOURCE),('tag:latest',SOURCE),('sha256:'+'a'*64,'f'*64)]:
            with self.assertRaises(AssertionError):prepare(fixtures.Enrollment().initial(),image,source)
        before=fixtures.Enrollment().initial();before['services']['api']['environment']['AZUMS_ENV']='production'
        with self.assertRaises(AssertionError):prepare(before,'sha256:'+'a'*64,SOURCE)

if __name__=='__main__':unittest.main()
