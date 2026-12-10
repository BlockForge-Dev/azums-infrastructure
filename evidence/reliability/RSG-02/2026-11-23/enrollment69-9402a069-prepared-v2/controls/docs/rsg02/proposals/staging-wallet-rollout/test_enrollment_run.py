"""Readiness and approval refusals; no real browser, provider, host or login."""
import datetime,json,pathlib,tempfile,unittest
from unittest.mock import patch
import enrollment_run as flow
import ui_rollout as ui
class EnrollmentRunner(unittest.TestCase):
    def test_missing_approval_blocks_both_controllers(self):
        with patch.object(flow,'AUTH',flow.ROOT/'docs/rsg02/ABSENT-ENROLLMENT-AUTH.json'),patch('subprocess.run') as call:
            with self.assertRaises(AssertionError):flow.main('open')
            call.assert_not_called()
        with patch.object(ui,'AUTH',ui.ROOT/'docs/rsg02/ABSENT-UI-AUTH.json'),patch('subprocess.Popen') as call:
            with self.assertRaises(AssertionError):ui.main(True)
            call.assert_not_called()
    def test_default_commands_are_inert(self):
        with patch('subprocess.run') as one,patch('subprocess.Popen') as two:
            flow.main('scope');ui.main(False);one.assert_not_called();two.assert_not_called()
    def test_readiness_requires_fresh_owner_mfa_and_exact_foreground_pid(self):
        with tempfile.TemporaryDirectory() as tmp,patch.object(flow,'BROWSER',pathlib.Path(tmp)):
            now=datetime.datetime.now(datetime.timezone.utc).isoformat()
            state={'observed_utc':now,'founder_authenticated':True,'mfa_verified':True,'workspace_member':True,'owner_id':flow.spec.OWNER,'organization_id':flow.spec.ORG,'browser_pid':87}
            foreground={'observed_utc':now,'foreground_matches_controlled_chrome':True,'controlled_browser_pid':87}
            for changed in [{'mfa_verified':False},{'owner_id':'not-founder'},{'observed_utc':'2026-01-01T00:00:00+00:00'}]:
                (flow.BROWSER/'public-state.json').write_text(json.dumps(state|changed));(flow.BROWSER/'foreground-proof.json').write_text(json.dumps(foreground))
                with self.assertRaises(AssertionError):flow.readiness()
            (flow.BROWSER/'public-state.json').write_text(json.dumps(state));(flow.BROWSER/'foreground-proof.json').write_text(json.dumps(foreground|{'controlled_browser_pid':88}))
            with self.assertRaises(AssertionError):flow.readiness()
            (flow.BROWSER/'foreground-proof.json').write_text(json.dumps(foreground));flow.readiness()
    def test_preparation_contains_no_arm_or_provider_submit(self):
        code=(flow.HERE/'enrollment_remote.py').read_text()
        for forbidden in ["'prepare'","'reserve'","'submit'","'create_sub_organization'","'sign'"]:self.assertNotIn(forbidden,code)
        self.assertIn("'continuation-authorize'",code);self.assertIn("'export-intent'",code)
        browser=(flow.HERE/'customer_wallet_browser.cjs').read_text();self.assertNotIn('https://app.turnkey.com',browser);self.assertNotIn('WebAuthn.addVirtualAuthenticator',browser)
if __name__=='__main__':unittest.main()
