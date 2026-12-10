"""Offline scope checks; no SSH, staging data or provider requests."""
import unittest
import finalization_rollout_continuation as continuation


class Continuation(unittest.TestCase):
    def test_new_journal_and_old_evidence_are_separate(self):
        self.assertNotEqual(continuation.RUN, continuation.PRIOR)
        self.assertTrue(continuation.RUN.is_relative_to(continuation.BASE))

    def test_export_bound_explicit_and_remote_database_timeout_unchanged(self):
        text = continuation.controller_source()
        self.assertIn('archive, key, seconds=300)', text)
        self.assertIn('assert slot <= 3', text)
        self.assertIn('datetime.timedelta(seconds=1800)', text)
        self.assertIn('time.monotonic() + 900', text)
        self.assertIn('timeout=150', continuation.original.release.helper.backup.REMOTE)

    def test_phase_diagnostics_contain_no_database_records(self):
        text = continuation.remote_source()
        self.assertIn("file=sys.stderr,flush=True", text)
        self.assertIn("'stage':name,'provider_requests':0", text)
        self.assertIn("'wallets_created':0", text)
        self.assertNotIn('provider-oneoff', text)
        self.assertIn('canonical_before()', text)
        self.assertIn('assert snapshot()==before', text)


if __name__ == '__main__':
    unittest.main()
