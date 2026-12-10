"""Pure service-privilege checks; no live service or provider access."""
import copy
import unittest
import native_window_service_spec as spec

IMAGE = 'sha256:36c56cd91411af03d7bfe6e7d245e9d1d7024433846dad156e1fa7a6a6323de7'


def original():
    return {'services': {'api': {'image': spec.OLD_IMAGE, 'labels': {'com.azums.source-sha256': spec.OLD_SOURCE},
            'environment': {'AZUMS_ENV': 'staging', 'AZUMS_BROWSER_ORIGIN': 'https://staging.getazums.com',
                            'AZUMS_NATIVE_WALLETS_ENABLED': 'false', 'AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED': 'false', 'AZUMS_PAYSTACK_ENABLED': 'false'},
            'volumes': [{'source':'/opt/azums/private/'+n,'target':'/run/secrets/'+n,'read_only':True} for n in ['database_url','identity_key','sandbox_token']],
            'user':'10001:10001','read_only':True}}}


class ServiceTests(unittest.TestCase):
    def test_only_image_and_source_label_change(self):
        before=original();snapshot=copy.deepcopy(before);after=spec.prepare(before,IMAGE,spec.SOURCE)
        self.assertEqual(before,snapshot)
        after['services']['api']['image']=spec.OLD_IMAGE;after['services']['api']['labels']['com.azums.source-sha256']=spec.OLD_SOURCE
        self.assertEqual(after,before)

    def test_wrong_baseline_origin_or_open_gate_is_rejected(self):
        for name,value in [('AZUMS_ENV','production'),('AZUMS_BROWSER_ORIGIN','https://getazums.com'),('AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED','true'),('AZUMS_NATIVE_WALLETS_ENABLED','true'),('AZUMS_PAYSTACK_ENABLED','true')]:
            value_before=original();value_before['services']['api']['environment'][name]=value
            with self.subTest(name=name),self.assertRaises(Exception):spec.prepare(value_before,IMAGE,spec.SOURCE)

    def test_operator_flags_and_extra_secret_mounts_are_rejected(self):
        for name in ['AZUMS_NATIVE_STAMP_WINDOW_ENABLED','AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE','AZUMS_MANUAL_WALLET_ENROLLMENT_FILE']:
            value=original();value['services']['api']['environment'][name]='forbidden'
            with self.assertRaises(Exception):spec.prepare(value,IMAGE,spec.SOURCE)
        value=original();value['services']['api']['volumes'].append({'target':'/run/secrets/operator_database_url','source':'/opt/azums/private/operator','read_only':True})
        with self.assertRaises(Exception):spec.prepare(value,IMAGE,spec.SOURCE)

    def test_positive_resolution_allows_metadata_reader_only(self):
        value=spec.prepare(original(),IMAGE,spec.SOURCE)
        resolution={'attempt_id':'314db30e-3943-47f9-9409-8db7f479451b','customer_root_verified':True,'exactly_one_child_added':True,'delegated_policies_absent':True,'creation_or_signing_submitted':False}
        provider={'source':'/opt/azums/private/turnkey-reader','read_only':True}
        with self.assertRaises(Exception):spec.prepare_reader(value,IMAGE,spec.SOURCE,provider,resolution,device_window_bound=False)
        result=spec.prepare_reader(value,IMAGE,spec.SOURCE,provider,resolution,device_window_bound=True)
        env=result['services']['api']['environment'];self.assertEqual(env['AZUMS_NATIVE_WALLETS_ENABLED'],'true');self.assertEqual(env['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED'],'false');self.assertEqual(env['AZUMS_PAYSTACK_ENABLED'],'false')
        self.assertEqual(len(result['services']['api']['volumes']),4);self.assertNotIn('AZUMS_NATIVE_STAMP_WINDOW_ENABLED',env)


if __name__ == '__main__':unittest.main(verbosity=2)
