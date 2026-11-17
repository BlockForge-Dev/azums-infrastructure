"""Offline adversarial checks of operational paths, alerts and incident records."""
from pathlib import Path
from unittest.mock import patch
import copy
import json
import tempfile
import unittest

import operations_m32 as ops

ROOT = Path(__file__).resolve().parents[1]
SECRETS = ['sandbox_token', 'identity_key', 'lab_token', 'billing_psp_key', 'signer_transport_token', 'postgres_password', 'database_url', 'database_url_host']
KEYS = ['provider_private.pk8', 'provider_public.hex', 'sponsor_private.pk8', 'sponsor_public.hex', 'base_sponsor_private.pk8', 'base_sponsor_public.hex', 'receipt_private.pk8', 'receipt_public.hex']


class OperationsTests(unittest.TestCase):
    def setUp(self):
        (ROOT / '.local').mkdir(exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(prefix='m32-operations-tests-', dir=ROOT / '.local')
        self.folder = Path(self.temp.name)
        self.addCleanup(self.temp.cleanup)
        self.scope = patch.object(ops, 'PRIVATE', self.folder)
        self.scope.start()
        self.addCleanup(self.scope.stop)
        self.env = ops.environment('local')

    def snapshot(self):
        return {'environment': 'local', 'counts': dict.fromkeys(ops.CODES, 0)}

    def bundle(self):
        folder = self.folder / 'bundle'
        folder.mkdir()
        files = {'database.dump': b'unit-test-dump-not-restorable', 'signer-journal.json': b'{}', 'tables.json': b'[]'}
        files.update({'secrets/' + x: b'UNIT-TEST-NON-SECRET' for x in SECRETS})
        files.update({'keys/' + x: b'UNIT-TEST-NON-KEY' for x in KEYS})
        for name, value in files.items():
            p = folder / name
            p.parent.mkdir(exist_ok=True)
            p.write_bytes(value)
        manifest = {'format': 'azums-m32-private-backup-v1', 'environment': 'local', 'runtime_image_id': 'sha256:' + '0' * 64, 'files': {k: ops.sha(v) for k, v in files.items()}, 'secret_files': list(SECRETS), 'key_files': list(KEYS)}
        ops.write_private(folder / 'manifest.json', manifest)
        return folder, manifest

    def test_01_only_loopback_environment_names(self):
        for name in ['production', 'staging', 'local;other', '../local', 'https://host']:
            with self.assertRaises(ValueError):
                ops.environment(name)
        self.assertEqual(ops.environment('sandbox')['port'], 18090)

    def test_02_all_six_alert_classes_fire_independently(self):
        for code in ops.CODES:
            value = self.snapshot()
            value['counts'][code] = 1
            self.assertEqual([x['code'] for x in ops.alerts(value)], [code])
        self.assertEqual(ops.alerts(self.snapshot()), [])

    def test_03_counts_are_exact_integers(self):
        for bad in [-1, True, 1.5, '1', float('nan')]:
            value = self.snapshot()
            value['counts']['invoice_mismatch'] = bad
            with self.assertRaises(ValueError):
                ops.alerts(value)

    def test_04_missing_or_unknown_metric_is_not_healthy(self):
        for change in [lambda v: v.pop('provider_outage'), lambda v: v.update(unexpected=0)]:
            value = self.snapshot()
            change(value['counts'])
            with self.assertRaises(ValueError):
                ops.alerts(value)

    def test_05_alert_identity_is_stable_and_environment_specific(self):
        a = self.snapshot()
        a['counts']['fee_sponsor_overrun'] = 1
        b = copy.deepcopy(a)
        b['counts']['fee_sponsor_overrun'] = 2
        self.assertEqual(ops.alerts(a)[0]['fingerprint'], ops.alerts(b)[0]['fingerprint'])
        b['environment'] = 'sandbox'
        self.assertNotEqual(ops.alerts(a)[0]['fingerprint'], ops.alerts(b)[0]['fingerprint'])
        self.assertEqual(ops.alerts(a)[0]['severity'], 'critical')

    def test_06_fingerprint_identifiers_cannot_inject_sql(self):
        for names in [[], ['payouts', 'payouts'], ['public.payouts'], ['payouts;select'], ['"quoted"'], ['../escape']]:
            with self.assertRaises(ValueError):
                ops.fingerprint_sql(names)
        self.assertIn('sha256', ops.fingerprint_sql(['payouts']))

    def test_07_complete_private_bundle_roundtrip(self):
        folder, manifest = self.bundle()
        self.assertEqual(ops.verify_bundle(folder), manifest)

    def test_08_key_loss_is_rejected_even_if_manifest_is_rehashed(self):
        folder, manifest = self.bundle()
        (folder / 'keys/provider_private.pk8').unlink()
        manifest['key_files'].remove('provider_private.pk8')
        manifest['files'].pop('keys/provider_private.pk8')
        ops.write_private(folder / 'manifest.json', manifest)
        with self.assertRaises(ValueError):
            ops.verify_bundle(folder)

    def test_09_bundle_byte_tampering(self):
        folder, _ = self.bundle()
        (folder / 'database.dump').write_bytes(b'changed')
        with self.assertRaises(ValueError):
            ops.verify_bundle(folder)

    def test_10_extra_or_missing_private_files(self):
        folder, _ = self.bundle()
        extra = folder / 'extra.txt'
        extra.write_bytes(b'extra')
        with self.assertRaises(ValueError):
            ops.verify_bundle(folder)
        extra.unlink()
        (folder / 'secrets/identity_key').unlink()
        with self.assertRaises(ValueError):
            ops.verify_bundle(folder)

    def test_11_private_paths_cannot_escape(self):
        for path in [ROOT / 'evidence', self.folder / '../outside', ROOT / '.git']:
            with self.assertRaises(ValueError):
                ops.private_path(path)

    def test_12_stale_and_foreign_resume_cannot_start_docker(self):
        ops.write_private(self.folder / 'quarantine-local.json', {'id': 'current', 'environment': 'local', 'status': 'QUARANTINED'})
        with patch.object(ops, 'docker', side_effect=AssertionError('Must reject before Docker')):
            with self.assertRaises(ValueError):
                ops.resume(self.env, 'old')

    def test_13_six_scripted_operator_lifecycles_retain_18_events(self):
        for code in ops.CODES:
            for revision, action in enumerate(['OPEN', 'ACKNOWLEDGE', 'RESOLVE']):
                event = ops.incident(self.env, code, action, revision, 'fixture_operator')
                self.assertFalse(event['independent_operator_verified'])
        self.assertEqual(len(ops.journal_read(self.folder / 'incidents-local.jsonl')), 18)

    def test_14_stale_incident_revision_is_rejected(self):
        ops.incident(self.env, 'webhook_dlq', 'OPEN', 0, 'fixture_operator')
        with self.assertRaises(ValueError):
            ops.incident(self.env, 'webhook_dlq', 'ACKNOWLEDGE', 0, 'fixture_operator')

    def test_15_resolve_requires_prior_acknowledgement(self):
        with self.assertRaises(ValueError):
            ops.incident(self.env, 'invoice_mismatch', 'ACKNOWLEDGE', 0, 'fixture_operator')
        ops.incident(self.env, 'invoice_mismatch', 'OPEN', 0, 'fixture_operator')
        with self.assertRaises(ValueError):
            ops.incident(self.env, 'invoice_mismatch', 'RESOLVE', 1, 'fixture_operator')

    def test_16_journal_edit_is_detected(self):
        ops.incident(self.env, 'provider_outage', 'OPEN', 0, 'fixture_operator')
        path = self.folder / 'incidents-local.jsonl'
        record = json.loads(path.read_text())
        record['actor'] = 'edited_operator'
        path.write_bytes(ops.encoded(record) + b'\n')
        with self.assertRaises(ValueError):
            ops.journal_read(path)

    def test_17_operation_locks_are_exclusive_and_released(self):
        with ops.lock('test'):
            with self.assertRaises(FileExistsError):
                with ops.lock('test'):
                    pass
        with ops.lock('test'):
            pass

    def test_18_incident_actor_and_revision_inputs_are_bounded(self):
        for actor, revision in [('operator\nforged', 0), ('fixture_operator', True), ('x', 0), ('fixture_operator', -1)]:
            with self.assertRaises(ValueError):
                ops.incident(self.env, 'stuck_order', 'OPEN', revision, actor)

    def test_19_readonly_restore_configuration_can_be_reused_without_rewrite(self):
        path = self.folder / 'config/database_url'
        ops.readonly_config(path, b'UNIT-TEST-CONFIGURATION')
        try:
            ops.readonly_config(path, b'UNIT-TEST-CONFIGURATION')
            with self.assertRaises(ValueError):
                ops.readonly_config(path, b'CHANGED-CONFIGURATION')
            self.assertEqual(path.read_bytes(), b'UNIT-TEST-CONFIGURATION')
        finally:
            path.chmod(0o600)


if __name__ == '__main__':
    result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(OperationsTests))
    folder = ROOT / 'evidence/v2/m32'
    folder.mkdir(parents=True, exist_ok=True)
    record = {'milestone': 'V2 M32', 'checked_at_utc': ops.now(), 'status': 'PASS' if result.wasSuccessful() else 'FAIL', 'tests': result.testsRun, 'checks': unittest.defaultTestLoader.getTestCaseNames(OperationsTests), 'operations_tool_git_text_sha256': ops.sha((ROOT / 'tools/operations_m32.py').read_bytes().replace(b'\r\n', b'\n')), 'test_tool_git_text_sha256': ops.sha(Path(__file__).read_bytes().replace(b'\r\n', b'\n')), 'synthetic_alert_classes': 6, 'scripted_operator_acknowledgements': 6, 'actual_operator_response_verified': False, 'messages_sent': 0, 'production_enabled': False}
    (folder / 'tool-checks.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
    if not result.wasSuccessful():
        raise SystemExit(1)
