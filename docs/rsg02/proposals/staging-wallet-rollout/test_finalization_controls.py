"""Offline API-only transport scope; no SSH, provider or native device use."""
import copy
import re
import unittest
import finalization_rollout as rollout
import finalization_clone as clone
import test_enrollment_spec as fixtures

SOURCE = 'f' * 64
IMAGE = 'sha256:' + 'a' * 64


class FinalizationControls(unittest.TestCase):
    def initial(self):
        value = fixtures.Enrollment().initial()
        value['services']['api']['image'] = rollout.OLD_IMAGE
        value['services']['api']['labels']['com.azums.source-sha256'] = rollout.OLD_SOURCE
        return value

    def prepare(self):
        namespace = {}
        exec(compile(rollout.service_source(SOURCE), 'isolated_finalization_spec', 'exec'), namespace)
        return namespace['prepare']

    def test_api_changes_only_image_and_source_label(self):
        original = self.initial()
        saved = copy.deepcopy(original)
        after = self.prepare()(original, IMAGE, SOURCE)
        self.assertEqual(original, saved)
        after['services']['api']['image'] = rollout.OLD_IMAGE
        after['services']['api']['labels']['com.azums.source-sha256'] = rollout.OLD_SOURCE
        self.assertEqual(after, original)

    def test_financial_and_provider_operator_flags_stay_closed(self):
        for key in ['AZUMS_NATIVE_WALLETS_ENABLED', 'AZUMS_PAYSTACK_ENABLED', 'AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED',
                    'AZUMS_ACCEPTED_PASSKEY_FINALIZATION_ENABLED', 'AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE',
                    'AZUMS_MANUAL_WALLET_ENROLLMENT_FILE', 'AZUMS_UNSIGNED_REGISTRATION_REOPEN_ENABLED']:
            value = self.initial()
            value['services']['api']['environment'][key] = 'true'
            with self.subTest(key=key), self.assertRaises(AssertionError):
                self.prepare()(value, IMAGE, SOURCE)

    def test_operator_mounts_and_wrong_environment_are_rejected(self):
        value = self.initial()
        value['services']['api']['volumes'].append({'target': '/run/secrets/operator', 'read_only': True})
        with self.assertRaises(AssertionError):
            self.prepare()(value, IMAGE, SOURCE)
        value = self.initial()
        value['services']['api']['environment']['AZUMS_ENV'] = 'production'
        with self.assertRaises(AssertionError):
            self.prepare()(value, IMAGE, SOURCE)

    def test_wrong_source_or_reused_image_are_rejected(self):
        for image, source in [(rollout.OLD_IMAGE, SOURCE), (IMAGE, 'b' * 64), ('latest', SOURCE)]:
            with self.subTest(image=image), self.assertRaises(AssertionError):
                self.prepare()(self.initial(), image, source)

    def test_new_schema_preserves_original_case_ids(self):
        text = rollout.remote_source()
        compile(text, 'isolated_remote_source', 'exec')
        self.assertIn("success;\")=='70'", text)
        self.assertIn("success;')=='71'", text)
        self.assertIn('version<=70', text)
        self.assertIn("'schema':71", text)
        for fixed in ['f1577464-b68b-43c1-abc2-da162d1b7f17', '9742feda-e642-423e-b492-e6fbecb075f3',
                      '314db30e-3943-47f9-9409-8db7f479451b', 'c0337663-6346-4a2d-8739-2fe73091302d']:
            self.assertIn(fixed, text)
        self.assertIn(rollout.OLD_IMAGE, text)

    def test_previous_compose_and_new_compose_are_separate(self):
        text = rollout.remote_source()
        self.assertIn("previous/'api70.compose.json'", text)
        self.assertIn("BASE/'" + rollout.PREVIOUS_OPERATION + "'/'api70.compose.json'", text)
        self.assertIn("str(folder/'api71.compose.json')", text)
        self.assertIn("'PASS_APPROVED_SCHEMA70_API_UPGRADE'", text)
        self.assertNotIn("previous/'api71.compose.json'", text)

    def test_server_acceptance_check_does_not_export_registration_or_audit(self):
        text = rollout.remote_source()
        self.assertIn("a.action='wallet.manual_passkey_ready'", text)
        self.assertIn('a.created_at<=e.expires_at', text)
        self.assertIn("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments e", text)
        self.assertNotIn('SELECT * FROM iam_audit', text)
        self.assertNotIn("'credential_id':", text)
        self.assertNotIn("'attestation_sha256':", text)

    def test_rollout_contains_no_wallet_or_provider_request(self):
        text = rollout.remote_source()
        self.assertNotIn('provider-oneoff', text)
        self.assertNotIn('CREATE_SUB_ORGANIZATION', text)
        self.assertIn("'wallets_created':0", text)
        self.assertIn("'workers_paused':True", text)
        self.assertIn("'AZUMS_NATIVE_WALLETS_ENABLED','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED','AZUMS_PAYSTACK_ENABLED'", text)

    def test_clone_checks_old_column_projection_and_sequences(self):
        _, text = clone.adapted()
        self.assertIn('before_version in (45,68,69,70)', text)
        self.assertIn("success;')=='71'", text)
        self.assertIn('original_sequences_unchanged=True', text)
        self.assertIn("where=' WHERE version<='+str(before_version)", text)
        self.assertIn('migrations_after=71,', text)

    def test_grant_is_metadata_read_only_on_exact_staging_schema(self):
        text = (rollout.HERE / 'finalization_grants_delta.sql').read_text()
        self.assertIn('success)<>71', text)
        self.assertIn('SELECT(organization_id,actor_id,action,object_id,created_at)', text)
        self.assertNotRegex(text, re.compile(r'GRANT\s+(INSERT|UPDATE|DELETE|ALL)', re.I))
        self.assertNotIn('SELECT(details)', text)


if __name__ == '__main__':
    unittest.main()
