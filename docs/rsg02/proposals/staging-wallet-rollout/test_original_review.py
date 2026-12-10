"""Offline controls for the private disposition runner; no provider/SSH calls."""
import ast,pathlib,unittest
from unittest.mock import patch
import review_original as flow
class OriginalReview(unittest.TestCase):
    def test_default_is_inert(self):
        with patch('subprocess.run') as dispatch:flow.main(False);dispatch.assert_not_called()
    def test_approval_is_required_before_any_process(self):
        with patch.object(flow,'AUTH',flow.ROOT/'docs/rsg02/ABSENT-ORIGINAL-REVIEW-AUTH.json'),patch('subprocess.run') as dispatch:
            with self.assertRaises(AssertionError):flow.main(True)
            dispatch.assert_not_called()
    def test_frozen_remote_has_only_review_cli(self):
        source=(flow.HERE/'original_review_remote.py').read_text();ast.parse(source)
        self.assertIn("'provider-oneoff','review-original'",source)
        for forbidden in ["'continuation-authorize'","'prepare'","'reserve'","'sign'","'submit'","'database-migrate'","'integration-status'"]:self.assertNotIn(forbidden,source)
    def test_provider_and_operator_are_ephemeral_not_api(self):
        source=(flow.HERE/'original_review_remote.py').read_text()
        self.assertIn("'--network','container:azums-staging-api-1'",source)
        self.assertIn("'/run/secrets/operator_database_url'",source)
        self.assertIn("'--read-only'",source)
        self.assertIn("'--cap-drop','ALL'",source)
        self.assertIn("run(['docker','rm',container]",source)
        self.assertNotIn("'compose'",source)
if __name__=='__main__':unittest.main()
