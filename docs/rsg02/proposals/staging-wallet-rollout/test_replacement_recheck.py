"""Offline proof that unapproved inventory is inert and diagnostics stay read-only."""
import unittest
from unittest.mock import patch
import replacement_recheck as inventory
import replacement_recheck_remote as remote

class Recheck(unittest.TestCase):
    def test_default_has_no_external_call(self):
        with patch('subprocess.run') as called:inventory.main();called.assert_not_called()
    def test_missing_approval_never_dispatches(self):
        with patch.object(inventory,'AUTH',inventory.gate.ROOT/'docs/rsg02/ABSENT-RECHECK-AUTH.json'),patch('subprocess.run') as called:
            with self.assertRaises(FileNotFoundError):inventory.main(True)
            called.assert_not_called()
    def test_read_rejects_any_write_before_subprocess(self):
        with patch.object(remote,'run') as called:
            for statement in ('UPDATE organizations SET name=name','DELETE FROM native_wallet_accounts','WITH x AS (DELETE FROM organizations) SELECT 1'):
                with self.assertRaises(AssertionError):remote.read(statement)
            called.assert_not_called()
    def test_read_sets_readonly_and_time_limits(self):
        with patch.object(remote,'run',return_value=b'{"safe":true}') as called:
            self.assertEqual(remote.read('SELECT true'),{'safe':True})
            args=called.call_args.args[0]
            self.assertIn('PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=5000 -c lock_timeout=2000',args)
    def test_wrong_container_project_is_rejected(self):
        with patch.object(remote,'run',return_value=b'[{"Config":{"Labels":{"com.docker.compose.project":"production"}},"State":{"Running":true}}]'):
            with self.assertRaises(AssertionError):remote.inspect('api')

if __name__=='__main__':unittest.main()
