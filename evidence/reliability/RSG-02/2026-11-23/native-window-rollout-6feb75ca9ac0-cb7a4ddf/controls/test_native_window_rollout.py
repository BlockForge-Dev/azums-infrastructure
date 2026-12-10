"""Local rollout boundary checks. No SSH, providers or real staging data."""
import copy
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import native_window_rollout as rollout
import test_native_window_service_spec as fixtures


class Controls(unittest.TestCase):
    def test_transported_spec_executes_without_local_module_imports(self):
        namespace = {}
        exec(compile(rollout.service_source(rollout.SOURCE), 'transported_spec', 'exec'), namespace)
        original = fixtures.original()
        snapshot = copy.deepcopy(original)
        after = namespace['prepare'](original, fixtures.IMAGE, rollout.SOURCE)
        after['services']['api']['image'] = rollout.OLD_IMAGE
        after['services']['api']['labels']['com.azums.source-sha256'] = rollout.OLD_SOURCE
        self.assertEqual(after, snapshot)
        self.assertEqual(original, snapshot)

    def test_wrong_source_refused_before_transport(self):
        with self.assertRaises(ValueError):
            rollout.service_source('f'*64)

    def test_original_closed_unknown_and_retained_registration_are_required(self):
        text = rollout.remote_source()
        self.assertIn("'unknown|1|true'", text)
        self.assertIn('314db30e-3943-47f9-9409-8db7f479451b', text)
        self.assertIn('9742feda-e642-423e-b492-e6fbecb075f3', text)
        self.assertIn("'71|71|0'", text)
        self.assertIn("public.turnkey_native_device_windows') IS NULL", text)

    def test_old_and_new_compose_and_schema_are_separate(self):
        text = rollout.remote_source()
        self.assertIn("previous/'api71.compose.json'", text)
        self.assertIn("str(folder/'api72.compose.json')", text)
        self.assertIn('version<=71', text)
        self.assertIn("'schema':72", text)
        self.assertIn("'PASS_APPROVED_SCHEMA71_API_UPGRADE'", text)

    def test_historical_resolution_projection_ignores_only_new_nullable_link(self):
        text = rollout.remote_source()
        block = text[text.index('def snapshot():'):text.index('def canonical_before():')]
        self.assertEqual(block.count("to_jsonb(x)-'device_window_id'"), 2)
        self.assertEqual(block.count("CASE WHEN %L='turnkey_oneoff_resolutions'"), 2)
        self.assertIn('$q$,t,t,t,t);', block)
        self.assertIn('current[\'sequences_sha256\']==before[\'sequences_sha256\']', text)

    def test_clone_preserves_original_column_values_and_sequences(self):
        _, text = rollout.clone.adapted()
        self.assertIn('before_version in (45,68,69,70,71)', text)
        self.assertIn('migrations_after=72,', text)
        self.assertIn('original_column_values_unchanged=True', text)
        self.assertIn('original_sequences_unchanged=True', text)

    def test_no_provider_or_creation_commands_in_remote(self):
        text = rollout.remote_source()
        for forbidden in ['provider-oneoff', 'CREATE_SUB_ORGANIZATION', 'native-window-prepare',
                          'native-window-submit', 'wallet-operator', 'api.turnkey.com']:
            self.assertNotIn(forbidden, text)
        self.assertIn("'wallets_created':0", text)
        self.assertIn("'workers_paused':True", text)
        self.assertIn("for service in ('web','presentation')", text)

    def test_budgets_markers_encryption_and_no_standing_authority(self):
        text = rollout.controller_source()
        self.assertIn('archive, key, seconds=300)', text)
        self.assertIn('assert slot <= 3', text)
        self.assertIn('datetime.timedelta(seconds=1800)', text)
        self.assertIn('time.monotonic() + 900', text)
        self.assertIn('backup.dpapi(key, True)', text)
        self.assertIn('reserved_once_no_retry', text)
        self.assertNotIn('standing direction', text)
        self.assertIn("decision['request_sha256']", text)

    def test_policy_only_cannot_execute_and_no_network_attempted(self):
        with tempfile.TemporaryDirectory() as directory:
            decision = Path(directory)/'decision.json'
            decision.write_text(json.dumps({'status':'FOUNDER_APPROVED_POLICY_AND_METHOD_ONLY'}))
            with patch.object(rollout.previous.subprocess, 'run', side_effect=AssertionError('no process permitted')):
                with self.assertRaisesRegex(ValueError, 'policy approval is insufficient'):
                    rollout.execute('backup', Path(directory), decision)

    def test_forged_or_stale_request_digest_cannot_execute(self):
        with tempfile.TemporaryDirectory() as directory:
            decision = Path(directory)/'decision.json'
            decision.write_text(json.dumps({'status':'APPROVED_EXACT_NATIVE72_STAGING_ROLLOUT','request_sha256':'f'*64}))
            with patch.object(rollout.previous.subprocess, 'run', side_effect=AssertionError('no process permitted')):
                with self.assertRaises((ValueError, FileNotFoundError)):
                    rollout.execute('backup', Path(directory), decision)


if __name__ == '__main__':
    unittest.main(verbosity=2)
