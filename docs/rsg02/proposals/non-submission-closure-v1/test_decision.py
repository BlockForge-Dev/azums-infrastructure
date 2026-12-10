"""Local policy-model tests only: no DB, provider, wallet or owner impersonation."""
import copy
import datetime
from pathlib import Path
import unittest

import decision as model

ROOT = Path(__file__).resolve().parents[4]
ORIGINAL = (ROOT/'evidence/wallet-creation/2026-11-20/replacement-attempt.json').read_bytes()
NOW = int(datetime.datetime(2026, 11, 22, 12, tzinfo=datetime.timezone.utc).timestamp())


def snapshot():
    return {'provider_parent': model.PARENT, 'attempt_id': model.ATTEMPT,
            'original_intent_sha256': model.INTENT_SHA, 'observed_epoch': NOW,
            'complete_activity_inventory': True, 'complete_child_inventory': True,
            'complete_credential_lookup': True, 'child_inventory_unchanged': True,
            'platform_reader_outside_original_root': True, 'original_root_quorum_unchanged': True,
            'matching_activity_count': 0, 'credential_binding_count': 0,
            'delegated_allow_policy_count': 0, 'activities_scanned': 5, 'children_scanned': 1}


def simulated_review():
    # A synthetic review is NEVER an actual founder authorization.
    return {'attempt_id': model.ATTEMPT, 'organization_id': model.ORG, 'owner_id': model.OWNER,
            'provider_parent': model.PARENT, 'original_intent_sha256': model.INTENT_SHA,
            'operator_record_sha256': model.SOURCE_SHA, 'decision': model.DECISION,
            'attests_no_turnkey_creation_approval_for_this_case': True,
            'issued_epoch': NOW-1, 'expires_epoch': NOW+300, 'approval_sha256': 'a'*64}


class Tests(unittest.TestCase):
    def test_full_review_only_classifies_and_never_dispatches(self):
        original_before = bytes(ORIGINAL); s = snapshot(); r = simulated_review()
        before = copy.deepcopy((s, r))
        result = model.evaluate(ORIGINAL, s, r, NOW)
        self.assertEqual(result['disposition'], 'REVIEWED_NOT_SUBMITTED')
        self.assertEqual(result['retained_guard_state'], 'unknown')
        self.assertEqual(result['retained_reservation_count'], 1)
        self.assertFalse(result['dispatch_allowed'])
        self.assertFalse(result['new_creation_authorized'])
        self.assertFalse(result['provider_rejected_asserted'])
        self.assertFalse(result['provider_confirmation_asserted'])
        self.assertEqual(ORIGINAL, original_before)
        self.assertEqual((s, r), before)

    def test_missing_review_is_not_inferred_from_provider_absence(self):
        for review in [None, {}, {**simulated_review(), 'attests_no_turnkey_creation_approval_for_this_case': False}]:
            with self.assertRaises(model.Held): model.evaluate(ORIGINAL, snapshot(), review, NOW)

    def test_operator_history_cannot_be_changed_or_replaced(self):
        for raw in [b'{}', ORIGINAL+b'\n', ORIGINAL.replace(b'"actual_provider_submissions_by_helper": 0', b'"actual_provider_submissions_by_helper": 1')]:
            with self.assertRaises(model.Held): model.evaluate(raw, snapshot(), simulated_review(), NOW)

    def test_stale_future_incomplete_and_unbounded_provider_results_block(self):
        mutations = [('observed_epoch', NOW-61), ('observed_epoch', NOW+1), ('observed_epoch', True),
                     ('activities_scanned', 100), ('children_scanned', 2)]
        mutations += [(k, False) for k in ['complete_activity_inventory', 'complete_child_inventory',
                                          'complete_credential_lookup', 'child_inventory_unchanged',
                                          'platform_reader_outside_original_root', 'original_root_quorum_unchanged']]
        for key, value in mutations:
            s = snapshot(); s[key] = value
            with self.subTest(key=key), self.assertRaises(model.Held): model.evaluate(ORIGINAL, s, simulated_review(), NOW)

    def test_existing_activity_child_or_permission_conflicts_always_block(self):
        for key in ['matching_activity_count', 'credential_binding_count', 'delegated_allow_policy_count']:
            for value in [1, None, False]:
                s = snapshot(); s[key] = value
                with self.subTest(key=key, value=value), self.assertRaises(model.Held): model.evaluate(ORIGINAL, s, simulated_review(), NOW)

    def test_another_case_owner_tenant_parent_or_intent_is_not_covered(self):
        for key in ['attempt_id', 'organization_id', 'owner_id', 'provider_parent', 'original_intent_sha256', 'operator_record_sha256', 'decision']:
            r = simulated_review(); r[key] = 'unreviewed'
            with self.subTest(key=key), self.assertRaises(model.Held): model.evaluate(ORIGINAL, snapshot(), r, NOW)
        for key in ['attempt_id', 'provider_parent', 'original_intent_sha256']:
            s = snapshot(); s[key] = 'unreviewed'
            with self.subTest(key=key), self.assertRaises(model.Held): model.evaluate(ORIGINAL, s, simulated_review(), NOW)

    def test_review_expiry_cannot_be_extended_or_future_dated(self):
        for change in [{'expires_epoch': NOW}, {'issued_epoch': NOW+1},
                       {'issued_epoch': NOW-1, 'expires_epoch': NOW+900}, {'approval_sha256': ''}]:
            r = {**simulated_review(), **change}
            with self.assertRaises(model.Held): model.evaluate(ORIGINAL, snapshot(), r, NOW)

    def test_open_original_submission_window_cannot_be_ignored(self):
        earlier = int(datetime.datetime(2026, 11, 20, 7, tzinfo=datetime.timezone.utc).timestamp())
        s = snapshot(); s['observed_epoch'] = earlier
        r = simulated_review(); r.update(issued_epoch=earlier-1, expires_epoch=earlier+300)
        with self.assertRaises(model.Held): model.evaluate(ORIGINAL, s, r, earlier)


if __name__ == '__main__':
    unittest.main(verbosity=2)
