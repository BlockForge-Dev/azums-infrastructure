"""Adversarial tests for the M31 offline assessor packet, without Docker or secrets."""
from datetime import datetime, timezone
from pathlib import Path
from unittest.mock import patch
import io
import json
import os
import tempfile
import unittest
import warnings
import zipfile

import security_review as review

ROOT = Path(__file__).resolve().parents[1]


class PacketTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        baseline = json.loads((ROOT / 'evidence/v2/m30/release.json').read_text())
        cls.source = review.committed_files(baseline['source_commit'])
        for path in (ROOT / 'docs/v2/m31').glob('*'):
            if path.is_file():
                cls.source[path.relative_to(ROOT).as_posix()] = path.read_bytes().replace(b'\r\n', b'\n')
        for name in ['tools/security_review.py', 'tools/check_v2_m31.py', 'tools/check_v2_m31_review.py'] + review.EVIDENCE:
            if name != 'evidence/v2/m31/tool-checks.json':
                cls.source[name] = (ROOT / name).read_bytes().replace(b'\r\n', b'\n')
        # This synthetic self-test input is never exported as independent evidence.
        cls.source['evidence/v2/m31/tool-checks.json'] = review.json_bytes({'status': 'PASS', 'independent_review': False, 'tests': 24, 'mode': 'UNIT_TEST_INPUT_ONLY', 'tool_git_text_sha256': {name: review.sha(cls.source[name]) for name in ['tools/security_review.py', 'tools/check_v2_m31_review.py']}})
        (ROOT / '.local').mkdir(exist_ok=True)
        cls.temp = tempfile.TemporaryDirectory(prefix='m31-review-tests-', dir=ROOT / '.local')
        cls.folder = Path(cls.temp.name)
        cls.addClassCleanup(cls.temp.cleanup)
        cls.packet = cls.folder / 'original.zip'
        with patch.object(review, 'committed_files', return_value=cls.source):
            cls.result = review.build('1' * 40, cls.packet)
        cls.raw = cls.packet.read_bytes()

    @classmethod
    def tearDownClass(cls):
        cls.temp.cleanup()

    def members(self):
        with zipfile.ZipFile(io.BytesIO(self.raw)) as archive:
            return {i.filename: archive.read(i) for i in archive.infolist()}

    def changed(self, edit, update_manifest=False):
        files = self.members()
        edit(files)
        if update_manifest:
            manifest = review.read_json(files['manifest.json'])
            manifest['files'] = {n: {'sha256': review.sha(v), 'bytes': len(v)} for n, v in files.items() if n != 'manifest.json'}
            files['manifest.json'] = review.json_bytes(manifest)
        path = self.folder / 'mutated.zip'
        with zipfile.ZipFile(path, 'w', compression=zipfile.ZIP_DEFLATED) as archive:
            for name, data in files.items():
                archive.writestr(name, data)
        return path

    def reject(self, edit, update_manifest=False):
        path = self.changed(edit, update_manifest)
        with self.assertRaises((review.ReviewError, KeyError, ValueError)):
            review.verify(path, review.sha(path.read_bytes()))

    def json_change(self, name, edit):
        def mutate(files):
            value = review.read_json(files[name])
            edit(value)
            files[name] = review.json_bytes(value)
        self.reject(mutate, True)

    def test_01_reproducible_build_and_false_authority(self):
        second = self.folder / 'second.zip'
        with patch.object(review, 'committed_files', return_value=self.source):
            result = review.build('1' * 40, second)
        self.assertEqual(self.raw, second.read_bytes())
        for name in ['live_authorization', 'full_m31_done', 'independent_identity_verified', 'signed_report_verified']:
            self.assertIs(result[name], False)
        self.assertEqual(result['attack_groups'], 14)

    def test_02_standalone_verify_needs_no_repository_or_runtime(self):
        with patch.object(review, 'git', side_effect=AssertionError('Verifier must not call Git')):
            result = review.verify(self.packet, review.sha(self.raw))
        self.assertEqual(result['status'], 'INTEGRITY_VERIFIED_CERTIFICATION_OPEN')

    def test_03_expected_outer_digest_is_required(self):
        for value in ['0' * 64, '', 'not-a-hash']:
            with self.assertRaises(review.ReviewError):
                review.verify(self.packet, value)

    def test_04_source_tamper_rejected_without_new_member_digest(self):
        self.reject(lambda f: f.__setitem__('source/crates/identity/src/payouts.rs', b'changed'))

    def test_05_source_tamper_rejected_even_with_rehashed_manifest(self):
        self.reject(lambda f: f.__setitem__('source/crates/identity/src/payouts.rs', b'changed'), True)

    def test_06_missing_member(self):
        self.reject(lambda f: f.pop('source/crates/identity/src/payouts.rs'))

    def test_07_extra_member(self):
        self.reject(lambda f: f.__setitem__('extra.txt', b'extra'), True)

    def test_08_zip_traversal_absolute_backslash_and_private_paths(self):
        for name in ['../escape', '/absolute', 'C:/escape', 'source/../escape', 'source\\escape', 'source/.local/secret', 'source/private.pk8', 'source/node_modules/test']:
            with self.subTest(name=name):
                self.reject(lambda f: f.__setitem__(name, b'extra'), True)

    def test_09_duplicate_and_case_alias_members(self):
        for name in ['manifest.json', 'MANIFEST.JSON']:
            path = self.folder / 'duplicates.zip'
            path.write_bytes(self.raw)
            with warnings.catch_warnings():
                warnings.simplefilter('ignore', UserWarning)
                with zipfile.ZipFile(path, 'a') as archive:
                    archive.writestr(name, b'{}')
            with self.assertRaises(review.ReviewError):
                review.verify(path, review.sha(path.read_bytes()))

    def test_10_symlink_member(self):
        path = self.folder / 'link.zip'
        path.write_bytes(self.raw)
        with zipfile.ZipFile(path, 'a') as archive:
            info = zipfile.ZipInfo('source/link')
            info.create_system = 3
            info.external_attr = 0o120777 << 16
            archive.writestr(info, b'../../secret')
        with self.assertRaises(review.ReviewError):
            review.verify(path, review.sha(path.read_bytes()))

    def test_11_per_entry_and_total_decompression_bounds(self):
        for limit in ['MAX_FILE', 'MAX_BYTES', 'MAX_ENTRIES']:
            with patch.object(review, limit, 1):
                with self.assertRaises(review.ReviewError):
                    review.verify(self.packet, review.sha(self.raw))

    def test_12_changed_runtime_image(self):
        self.json_change('source/docs/v2/m31/review-target.json', lambda v: v.__setitem__('runtime_image_id', 'sha256:' + '0' * 64))

    def test_13_wrong_asset_or_provider_scope(self):
        for key, value in [('token_identifier', 'attacker'), ('provider_profile', 'live_signer'), ('asset_id', 'USDT_BASE'), ('native_execution_tested', True)]:
            self.json_change('source/docs/v2/m31/review-target.json', lambda v: v['scope'][0].__setitem__(key, value))

    def test_14_incomplete_asset_lane_or_attack_class(self):
        self.json_change('source/docs/v2/m31/review-target.json', lambda v: v['scope'].pop())
        self.json_change('evidence/v2/m31/attack-checks.json', lambda v: v['required_attack_classes'].pop())

    def test_15_internal_pass_cannot_claim_independence(self):
        for key in ['independent_security_review', 'signed_external_report', 'actual_chain_execution', 'full_m31_done', 'production_enabled']:
            self.json_change('evidence/v2/m31/attack-checks.json', lambda v: v.__setitem__(key, True))

    def test_16_failed_missing_or_wrong_asset_attack(self):
        self.json_change('evidence/v2/m31/attack-checks.json', lambda v: v['checks'][0].__setitem__('status', 'FAIL'))
        self.json_change('evidence/v2/m31/attack-checks.json', lambda v: v['checks'].pop())
        self.json_change('evidence/v2/m31/attack-checks.json', lambda v: v['checks'][1]['observations'].__setitem__('asset', 'USDT_BASE'))

    def test_17_duplicate_economic_effect_rejected(self):
        def mutate(v):
            next(x for x in v['checks'] if x['attack'] == 'double_payout')['observations']['dispatches'] = 2
        self.json_change('evidence/v2/m31/attack-checks.json', mutate)

    def test_18_stale_baseline_commitment_or_source(self):
        for field in ['baseline_release_sha256', 'reviewed_source_commit']:
            self.json_change('evidence/v2/m31/attack-checks.json', lambda v: v.__setitem__(field, '0' * 64))

    def test_19_unknown_findings_are_not_zero(self):
        self.json_change('source/docs/v2/m31/findings.json', lambda v: v.__setitem__('critical_findings_count', 0))
        self.json_change('source/docs/v2/m31/findings.json', lambda v: v.__setitem__('assessment_status', 'CERTIFIED'))

    def test_20_unverified_report_or_risk_acceptance(self):
        self.json_change('source/docs/v2/m31/review-target.json', lambda v: v.__setitem__('signed_report', {'signature': 'untrusted'}))
        self.json_change('source/docs/v2/m31/review-target.json', lambda v: v['acceptance_blockers'][0].__setitem__('accepted_by', 'unverified'))
        self.json_change('source/docs/v2/m31/findings.json', lambda v: v['risk_acceptances'].append({'accepted': True}))

    def test_21_changed_gate_or_manifest_target(self):
        self.json_change('manifest.json', lambda v: v['gate'].__setitem__('live_authorization', True))
        self.json_change('manifest.json', lambda v: v.__setitem__('reviewed_runtime_source_commit', '0' * 40))

    def test_22_ambiguous_json_rejected(self):
        self.reject(lambda f: f.__setitem__('manifest.json', b'{"format":"one","format":"two"}'))
        with self.assertRaises(review.ReviewError):
            review.read_json(b'{"number":NaN}')

    def test_23_full_source_commit_and_new_output_required(self):
        with self.assertRaises(review.ReviewError):
            review.build('HEAD', self.folder / 'no.zip')
        with patch.object(review, 'committed_files', return_value=self.source):
            with self.assertRaises(review.ReviewError):
                review.build('1' * 40, self.packet)

    def test_24_ignore_private_working_tree_and_non_source(self):
        for name in ['.local/secret.json', 'evidence/v2/m31/review-packet.zip', '.env', 'docs/source/v2/blueprint.pdf']:
            self.assertFalse(review.source_allowed(name))
        self.assertTrue(review.source_allowed('crates/identity/src/payouts.rs'))


if __name__ == '__main__':
    folder = ROOT / os.environ.get('AZUMS_EVIDENCE_DIRECTORY', 'evidence/v2/m31')
    assert folder.resolve().is_relative_to(ROOT)
    folder.mkdir(parents=True, exist_ok=True)
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(PacketTests)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    (folder / 'tool-checks.json').write_text(json.dumps({'milestone': 'V2 M31', 'checked_at_utc': datetime.now(timezone.utc).isoformat(), 'status': 'PASS' if result.wasSuccessful() else 'FAIL', 'tests': result.testsRun, 'checks': unittest.defaultTestLoader.getTestCaseNames(PacketTests), 'tool_git_text_sha256': {name: review.sha((ROOT / name).read_bytes().replace(b'\r\n', b'\n')) for name in ['tools/security_review.py', 'tools/check_v2_m31_review.py']}, 'trust_scope': 'internal_offline_packet_integrity_and_fail_closed_claim_validation', 'independent_review': False, 'live_authorization': False}, indent=2) + '\n', encoding='utf-8')
    if not result.wasSuccessful():
        raise SystemExit(1)
