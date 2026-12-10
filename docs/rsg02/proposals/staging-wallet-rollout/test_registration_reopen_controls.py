"""No network: final repair packaging/rollout boundaries and exact history binding."""
import copy
import re
import unittest
import pathlib
import subprocess
import uuid
import registration_reopen_rollout as rollout
import registration_reopen_clone as clone
import prepare_registration_reopen_enrollment as enrollment
import test_enrollment_spec as fixtures

SOURCE = '73d76a5a0ffb1470521328148f0517baa9bb532e5a6c2e12f289c2deade597e8'
IMAGE = 'sha256:' + 'a' * 64


class RegistrationReopenControls(unittest.TestCase):
    def initial(self):
        value = fixtures.Enrollment().initial()
        value['services']['api']['image'] = rollout.OLD_IMAGE
        value['services']['api']['labels']['com.azums.source-sha256'] = rollout.OLD_SOURCE
        return value

    def spec(self):
        namespace = {}
        exec(compile(rollout.service_source(SOURCE), 'test_api_spec', 'exec'), namespace)
        return namespace['prepare']

    def test_api_spec_changes_only_image_and_source_label(self):
        before = self.initial()
        saved = copy.deepcopy(before)
        after = self.spec()(before, IMAGE, SOURCE)
        self.assertEqual(before, saved)
        after['services']['api']['image'] = rollout.OLD_IMAGE
        after['services']['api']['labels']['com.azums.source-sha256'] = rollout.OLD_SOURCE
        self.assertEqual(after, before)

    def test_financial_flags_stay_closed(self):
        for key in ['AZUMS_NATIVE_WALLETS_ENABLED', 'AZUMS_PAYSTACK_ENABLED', 'AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED']:
            before = self.initial()
            before['services']['api']['environment'][key] = 'true'
            with self.subTest(key=key), self.assertRaises(AssertionError):
                self.spec()(before, IMAGE, SOURCE)

    def test_extra_operator_provider_and_manual_authority_rejected(self):
        for key in ['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE', 'AZUMS_MANUAL_WALLET_ENROLLMENT_FILE',
                    'AZUMS_UNSIGNED_REGISTRATION_REOPEN_ENABLED', 'AZUMS_UNUSED_PREPARATION_REPLACEMENT_ENABLED']:
            before = self.initial()
            before['services']['api']['environment'][key] = 'unexpected'
            with self.subTest(key=key), self.assertRaises(AssertionError):
                self.spec()(before, IMAGE, SOURCE)
        before = self.initial()
        before['services']['api']['volumes'].append({'target': '/run/secrets/operator', 'read_only': True})
        with self.assertRaises(AssertionError):
            self.spec()(before, IMAGE, SOURCE)

    def test_wrong_image_source_and_environment_rejected(self):
        for image, source in [(rollout.OLD_IMAGE, SOURCE), ('latest', SOURCE), (IMAGE, 'b' * 64)]:
            with self.subTest(image=image), self.assertRaises(AssertionError):
                self.spec()(self.initial(), image, source)
        before = self.initial()
        before['services']['api']['environment']['AZUMS_ENV'] = 'production'
        with self.assertRaises(AssertionError):
            self.spec()(before, IMAGE, SOURCE)

    def test_version_shift_preserves_every_original_uuid(self):
        original = (rollout.HERE / 'replacement_rollout_remote.py').read_text()
        changed = rollout.remote_source()
        uuids = set(re.findall(r'[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}', original))
        self.assertTrue(uuids)
        self.assertTrue(uuids.issubset(set(re.findall(r'[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}', changed))))
        self.assertIn("id='f1577464-b68b-43c1-abc2-da162d1b7f17'", changed)

    def test_previous_api_compose_retained_for_recovery(self):
        changed = rollout.remote_source()
        self.assertIn("previous/'api69.compose.json'", changed)
        self.assertIn("BASE/'" + rollout.PREVIOUS_OPERATION + "'/'api69.compose.json'", changed)
        self.assertIn("str(folder/'api70.compose.json')", changed)
        self.assertNotIn("str(foundation/'api.compose.json')", changed)

    def test_schema69_to70_and_old_projection(self):
        changed = rollout.remote_source()
        self.assertIn("success;\")=='69'", changed)
        self.assertIn("success;')=='70'", changed)
        self.assertIn('version<=69', changed)
        self.assertIn("'schema':70", changed)
        self.assertIn("e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337", changed)

    def test_rollout_has_no_provider_or_wallet_activation_command(self):
        changed = rollout.remote_source()
        self.assertNotIn('provider-oneoff', changed)
        self.assertNotIn("AZUMS_NATIVE_WALLETS_ENABLED']='true'", changed)
        self.assertIn("'wallets_created':0", changed)
        self.assertIn("'workers_paused':True", changed)
        compile(changed, 'reviewed_schema70_remote', 'exec')

    def test_clone_uses_original_version_prefix_and_exact_70(self):
        original, changed = clone.adapted()
        self.assertIn('before_version in (45,68,69)', changed)
        self.assertIn("success;')=='70'", changed)
        self.assertIn('original_sequences_unchanged=True', changed)
        self.assertIn("where=' WHERE version<='+str(before_version)", changed)

    def fresh_config(self):
        return {'candidate_id': str(uuid.uuid4()), 'approval_id': str(uuid.uuid4()),
                'restart_id': str(uuid.uuid4()), 'image_id': IMAGE, 'source_sha256': SOURCE,
                'rollout_operation': 'preparation70_' + 'c' * 32}

    def test_new_enrollment_binds_old_unsigned_registration_without_reuse(self):
        config = self.fresh_config()
        text = enrollment.remote_source(config)
        namespace = {'__name__': 'offline_enrollment_only'}
        exec(compile(text, 'offline_enrollment_only', 'exec'), namespace)
        self.assertEqual(namespace['CANDIDATE'], config['candidate_id'])
        self.assertEqual(namespace['PRIOR'], enrollment.OLD_APPROVAL)
        self.assertEqual(namespace['UNUSED'], enrollment.OLD_CANDIDATE)
        self.assertIn(enrollment.OLD_ENROLLMENT, text)
        manual = namespace['scope'](1000, 1900)
        closure = {'status': 'PASS_ENROLLMENT_SCOPE_REMOVED', 'candidate_id': enrollment.OLD_CANDIDATE,
                   'scope_removed': True, 'workers_paused': True, 'provider_requests': 0,
                   'new_creation_authorized': False, 'observed_epoch': 1000, 'receipt_sha256': 'a' * 64}
        request = namespace['replacement'](manual, closure, 'b' * 64)
        self.assertEqual(request['restart_id'], config['restart_id'])
        self.assertEqual(request['approval']['id'], config['approval_id'])
        self.assertEqual(request['approval']['candidate_id'], config['candidate_id'])
        self.assertEqual(request['prior_approval_id'], enrollment.OLD_APPROVAL)
        self.assertNotIn('abandonment_id', request)
        self.assertIn('continuation-reopen-registration', text)
        self.assertNotIn('continuation-replace-preparation', text)

    def test_enrollment_uses_schema70_and_preserves_time_and_cleanup_bounds(self):
        text = enrollment.remote_source(self.fresh_config())
        self.assertIn('schema_version") != 70', text)
        self.assertNotIn('schema_version") != 69', text)
        self.assertIn("AZUMS_UNSIGNED_REGISTRATION_REOPEN_ENABLED='true'", text)
        self.assertIn("h=json.loads(sys.stdin.buffer.readline(65537))\n    deadline=time.monotonic()+150", text)
        self.assertIn("str(BASE/ROLLOUT/'api70.compose.json')", text)
        self.assertIn("'new_creation_authorized':False", text)
        self.assertIn('signal.alarm(max(1,opened[\'expires_epoch\']-int(time.time())))', text)

    def test_browser_is_real_customer_gesture_and_never_fake_authenticator(self):
        config = self.fresh_config()
        text = enrollment.browser_source(config, pathlib.Path('C:/isolated-test/binding.json'))
        check = subprocess.run(['node', '--check', '-'], input=text.encode(), capture_output=True, timeout=20)
        self.assertEqual(check.returncode, 0)
        self.assertIn("getByRole('button',{name:'Create wallet passkey'", text)
        self.assertIn('chromiumSandbox:true', text)
        self.assertNotIn('addVirtualAuthenticator', text)
        self.assertNotIn('ignoreHTTPSErrors', text)
        self.assertIn("if(value.action==='begin')", text)
        begin = text[text.index("if(value.action==='begin')"):text.index("if(value.action==='request_passkey')")]
        self.assertNotIn('.create(', begin)
        self.assertNotIn("name:'Create wallet passkey',exact:true}).click()", begin)
        self.assertIn(config['candidate_id'], text)


if __name__ == '__main__':
    unittest.main()
