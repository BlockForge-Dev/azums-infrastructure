"""Offline metadata-reader boundaries; genuine provider acceptance is separate."""
import copy
import unittest
import test_finalization_controls as fixtures
import finalization_wallet_reader as reader


class WalletReader(unittest.TestCase):
    def inputs(self):
        image='sha256:'+'a'*64
        source='b'*64
        value=fixtures.FinalizationControls().initial()
        value['services']['api']['image']=image
        value['services']['api']['labels']['com.azums.source-sha256']=source
        receipt={'attempt_id':'314db30e-3943-47f9-9409-8db7f479451b',
                 'customer_root_verified':True,'exactly_one_child_added':True,
                 'delegated_policies_absent':True,'creation_or_signing_submitted':False}
        return value,image,source,{'source':'/opt/azums/staging/provider-config/readonly-test.json','read_only':True},receipt

    def test_reader_keeps_runtime_identity_and_all_financial_dispatch_closed(self):
        args=self.inputs();before=copy.deepcopy(args[0]);result=reader.prepare(*args)
        self.assertEqual(args[0],before)
        service=result['services']['api'];env=service['environment']
        self.assertEqual(env['AZUMS_NATIVE_WALLETS_ENABLED'],'true')
        for name in ['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED','AZUMS_PAYSTACK_ENABLED']:
            self.assertEqual(env[name],'false')
        self.assertEqual(service['volumes'][:3],before['services']['api']['volumes'])
        self.assertEqual(len(service['volumes']),4)
        self.assertNotIn('AZUMS_ONEOFF_CONTINUATION_INTENT_APPROVAL_FILE',env)

    def test_missing_original_root_or_extra_child_evidence_never_opens_reader(self):
        for field in ('customer_root_verified','exactly_one_child_added','delegated_policies_absent'):
            args=list(self.inputs());args[4][field]=False
            with self.subTest(field=field),self.assertRaises(AssertionError):reader.prepare(*args)

    def test_no_operator_authority_or_other_environment(self):
        for name in ('AZUMS_MANUAL_WALLET_ENROLLMENT_FILE','AZUMS_ONEOFF_CONTINUATION_INTENT_APPROVAL_FILE',
                     'AZUMS_ACCEPTED_PASSKEY_FINALIZATION_ENABLED','AZUMS_TURNKEY_CUSTOMER_SETTINGS_FILE'):
            args=list(self.inputs());args[0]['services']['api']['environment'][name]='unexpected'
            with self.subTest(name=name),self.assertRaises(AssertionError):reader.prepare(*args)
        args=list(self.inputs());args[0]['services']['api']['environment']['AZUMS_ENV']='production'
        with self.assertRaises(AssertionError):reader.prepare(*args)

    def test_no_writable_mount_or_database_operator_mount(self):
        for change in ({'read_only':False},{'source':'/opt/private/operator_database_url'},
                       {'source':'/opt/../private/anything'}):
            args=list(self.inputs());args[3].update(change)
            with self.subTest(change=change),self.assertRaises(AssertionError):reader.prepare(*args)


if __name__ == '__main__':unittest.main()
