"""No-network tests for the bounded original-wallet readback operator."""
import contextlib
import copy
import io
import json
from pathlib import Path
import tempfile
import types
import unittest
from unittest.mock import patch

import rsg02_wallet_reconcile as probe

CHILD = '94dbb0ce-1d15-48d1-a834-51f7699c8db0'
ACTIVITY = '11111111-1111-4111-8111-111111111111'
READER = '22222222-2222-4222-8222-222222222222'
SECRET = 'ISOLATED_PRIVATE_VALUE_DO_NOT_EMIT_' + 'z'*32


def plan():
    return {'parameters': {'subOrganizationName': 'Azums staging control proof '+probe.ATTEMPT,
                           'rootUsers': [{'authenticators': [{'attestation': {'credentialId': 'a'*32}}]}]}}


def activity(status='ACTIVITY_STATUS_REJECTED'):
    return {'id': ACTIVITY, 'organizationId': probe.PARENT,
            'type': 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8', 'status': status,
            'intent': {'createSubOrganizationIntentV8': plan()['parameters']}, 'result': None,
            'createdAt': {'seconds': '1795157500', 'nanos': 0}}


class Fake:
    def __init__(self, activities=None):
        self.calls = []
        self.identity = {'organizationId': probe.PARENT, 'userId': READER}
        self.config = {'configs': {'quorum': {'userIds': [probe.DEVICE], 'threshold': 1}}}
        self.policies = []
        self.activities = activities or []
        self.children = [CHILD]
        self.bindings = []
        self.direct = None

    def call(self, method, **parameters):
        assert probe.allowed(method, parameters)
        self.calls.append(method)
        assert len(self.calls) <= 7
        return copy.deepcopy({'whoami': self.identity, 'get_organization_configs': self.config,
                              'list_policies': {'policies': self.policies},
                              'list_activities': {'activities': self.activities},
                              'list_suborgs': {'organizationIds': self.bindings if 'filterType' in parameters else self.children},
                              'get_activity': {'activity': self.direct or (self.activities[0] if self.activities else None)}}[method])


class Tests(unittest.TestCase):
    def test_absence_keeps_unknown_and_never_authorizes(self):
        f = Fake(); result = probe.read_case(f, plan(), [CHILD])
        self.assertEqual(len(f.calls), 6)
        self.assertEqual(result['status'], 'READBACK_COMPLETE_UNKNOWN_REMAINS_HELD')
        self.assertFalse(result['continuation_authorized'])
        self.assertFalse(result['database_state_reconciled'])
        self.assertTrue(result['child_inventory_unchanged'])

    def test_each_status_is_readback_only_not_ownership_or_retry(self):
        for status in ['ACTIVITY_STATUS_REJECTED', 'ACTIVITY_STATUS_COMPLETED', 'ACTIVITY_STATUS_PENDING', 'ACTIVITY_STATUS_FAILED']:
            with self.subTest(status=status):
                f = Fake([activity(status)]); result = probe.read_case(f, plan(), [CHILD])
                self.assertEqual(len(f.calls), 7)
                self.assertEqual(result['matching_activity']['status'], status)
                self.assertFalse(result['continuation_authorized'])
                self.assertFalse(result['customer_ownership_proven'])

    def test_root_changed_parent_or_policy_aborts_before_inventory(self):
        for change in [lambda f: f.identity.update(userId=probe.DEVICE),
                       lambda f: f.identity.update(organizationId=CHILD),
                       lambda f: f.config['configs']['quorum'].update(threshold=2),
                       lambda f: f.policies.append({'effect': 'EFFECT_ALLOW'}),
                       lambda f: f.policies.append({'unexpected': SECRET})]:
            f = Fake(); change(f)
            with self.assertRaises((AssertionError, ValueError)):
                probe.read_case(f, plan(), [CHILD])
            self.assertLessEqual(len(f.calls), 3)

    def test_full_missing_duplicate_and_foreign_inventories_fail_closed(self):
        for field, values in [('activities', [activity()]*100), ('activities', [activity(), activity()]),
                              ('activities', [{**activity(), 'organizationId': CHILD}]),
                              ('children', [CHILD]*100), ('children', [CHILD, CHILD]),
                              ('children', [probe.PARENT]), ('bindings', [CHILD]*100)]:
            f = Fake(); setattr(f, field, values)
            with self.subTest(field=field), self.assertRaises(AssertionError):
                probe.read_case(f, plan(), [CHILD])
        with self.assertRaises(AssertionError):
            probe.page({}, 'activities')

    def test_duplicate_or_earlier_case_cannot_be_substituted(self):
        old = activity(); old['id'] = CHILD
        old['intent']['createSubOrganizationIntentV8']['subOrganizationName'] = 'Azums staging control proof '+probe.EARLIER
        f = Fake([activity(), old]); result = probe.read_case(f, plan(), [CHILD])
        self.assertEqual(result['matching_activity_count'], 2)
        self.assertEqual(len(f.calls), 6)
        self.assertFalse(result['continuation_authorized'])

    def test_direct_result_disagreement_cannot_certify_resolution(self):
        f = Fake([activity()]); f.direct = activity('ACTIVITY_STATUS_COMPLETED')
        with self.assertRaises(AssertionError):
            probe.read_case(f, plan(), [CHILD])

    def test_changed_intent_and_unexplained_child_are_visible_and_held(self):
        a = activity(); a['intent']['createSubOrganizationIntentV8']['extra'] = True
        f = Fake([a]); f.children += [READER]; f.bindings = [READER]
        result = probe.read_case(f, plan(), [CHILD])
        self.assertFalse(result['matching_activity']['exact_original_intent'])
        self.assertFalse(result['child_inventory_unchanged'])
        self.assertEqual(result['credential_binding_count'], 1)
        self.assertFalse(result['continuation_authorized'])

    def test_allowlist_never_accepts_submit_or_unreviewed_parameters(self):
        for method in ['create_sub_organization', '../submit/create_sub_organization', 'approve_activity', 'sign_raw_payload', 'delete_policy']:
            self.assertFalse(probe.allowed(method, {}))
        self.assertFalse(probe.allowed('whoami', {'organizationId': CHILD}))
        self.assertFalse(probe.allowed('get_activity', {'activityId': 'invalid'}))
        self.assertFalse(probe.allowed('list_activities', {'paginationOptions': {'limit': '100', 'after': ACTIVITY}}))

    def test_real_transport_stamps_only_query_and_bounds_calls_without_network(self):
        import base64
        from cryptography.hazmat.primitives import hashes
        from cryptography.hazmat.primitives.asymmetric import ec
        from cryptography.hazmat.primitives.serialization import Encoding, PrivateFormat, NoEncryption, PublicFormat
        key = ec.generate_private_key(ec.SECP256R1())
        credential = {'role': 'platform_staging', 'organization_id': probe.PARENT,
                      'public_key': key.public_key().public_bytes(Encoding.X962, PublicFormat.CompressedPoint).hex(),
                      'private_key_pkcs8': base64.b64encode(key.private_bytes(Encoding.DER, PrivateFormat.PKCS8, NoEncryption())).decode()}
        calls = []
        class Connection:
            def __init__(self, host, **kwargs):
                assert host == 'api.turnkey.com' and 0 < kwargs['timeout'] <= 8
                self.sock = types.SimpleNamespace(settimeout=lambda t: None)
            def request(self, method, path, body, headers):
                assert method == 'POST' and path == '/public/v1/query/whoami'
                stamp = json.loads(base64.urlsafe_b64decode(headers['X-Stamp']+'='*((4-len(headers['X-Stamp'])%4)%4)))
                key.public_key().verify(bytes.fromhex(stamp['signature']), body, ec.ECDSA(hashes.SHA256()))
                calls.append(path)
            def getresponse(self):
                parts = iter([b'{"ok":true}', b''])
                return types.SimpleNamespace(status=200, read1=lambda limit: next(parts))
            def close(self):
                pass
        with patch.object(probe.http.client, 'HTTPSConnection', Connection):
            reader = probe.Reader(credential)
            for _ in range(7): self.assertEqual(reader.call('whoami'), {'ok': True})
            with self.assertRaises(AssertionError): reader.call('whoami')
            with self.assertRaises(AssertionError): reader.call('create_sub_organization')
        self.assertEqual(len(calls), 7)
        for code in [301, 403, 429]:
            with patch.object(probe.http.client, 'HTTPSConnection', Connection), \
                 patch.object(Connection, 'getresponse', return_value=types.SimpleNamespace(status=code)):
                reader = probe.Reader(credential)
                with self.assertRaises(AssertionError): reader.call('whoami')
                self.assertEqual(reader.calls, 1)
        with patch.object(probe.http.client, 'HTTPSConnection', Connection), \
             patch.object(Connection, 'getresponse', return_value=types.SimpleNamespace(status=200, read1=lambda limit: b'x'*2_000_001)):
            reader = probe.Reader(credential)
            with self.assertRaises(AssertionError): reader.call('whoami')
            self.assertEqual(reader.calls, 1)
        with patch.object(probe.time, 'monotonic', side_effect=[0, 91]):
            reader = probe.Reader(credential)
            with self.assertRaises(AssertionError): reader.call('whoami')
            self.assertEqual(reader.calls, 0)

    def test_execution_receipt_is_once_and_failure_text_never_reaches_output(self):
        with tempfile.TemporaryDirectory(prefix='azums-readback-offline-') as directory:
            root = Path(directory).resolve()
            assert root.is_relative_to(Path(tempfile.gettempdir()).resolve()) and root.name.startswith('azums-readback-offline-')
            base = root/'.local/rsg02/20261121T222247Z-5e023960'; base.mkdir(parents=True)
            private = root/'.local/provider-secrets'; private.mkdir(parents=True)
            (private/'turnkey-staging.json').write_text('{}')
            class Failed:
                def __init__(self, credential): self.calls = 1; self.responses = []
            output = io.StringIO()
            with patch.object(probe, 'ROOT', root), patch.object(probe, 'Reader', Failed), \
                 patch.object(probe, 'load_plan', return_value=(plan(), [CHILD], '0'*64)), \
                 patch.object(probe, 'read_case', side_effect=RuntimeError(SECRET)), \
                 patch('sys.argv', ['operator', '--execute', '--approval-reference', 'SYNTHETIC_ISOLATED_ONLY']), \
                 contextlib.redirect_stdout(output):
                probe.main()
                with self.assertRaises(FileExistsError): probe.main()
            self.assertNotIn(SECRET, output.getvalue())
            result = json.loads(output.getvalue())
            self.assertEqual(result['provider_queries_attempted'], 1)
            self.assertFalse(result['continuation_authorized'])


if __name__ == '__main__':
    unittest.main(verbosity=2)
