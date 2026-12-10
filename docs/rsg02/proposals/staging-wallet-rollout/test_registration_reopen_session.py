"""Real local pipes and journals with an explicitly simulated remote; zero SSH."""
import contextlib
import io
import json
import pathlib
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch
import registration_reopen_enrollment_run as flow


class RegistrationSession(unittest.TestCase):
    def test_one_session_handshake_freeze_and_cleanup(self):
        self.run_session(False)

    def test_directory_resume_preserves_failed_budget_and_publishes_one_handoff(self):
        self.run_session(True)

    def run_session(self, resume):
        script = """import json,sys,time
sys.stdin.buffer.readline();h=json.loads(sys.stdin.buffer.readline())
print(json.dumps({'status':'NEED_FRESH_BROWSER_PROOF','candidate_id':h['candidate_id'],'nonce':'a'*64}),flush=True)
p=json.loads(sys.stdin.buffer.readline());assert p['nonce']=='a'*64
print(json.dumps({'status':'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN','remaining_seconds':60,'expires_epoch':int(time.time())+60}),flush=True)
next=json.loads(sys.stdin.buffer.readline());assert next['action']=='freeze'
print(json.dumps({'status':'PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED','plan':{'simulated_local_public_plan':True}}),flush=True)
print(json.dumps({'status':'PASS_ENROLLMENT_SCOPE_REMOVED'}),flush=True)
"""
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            control = root / 'control'
            control.mkdir()
            original_remote = 'folder.mkdir(mode=0o700)'
            (control / 'remote.py').write_text(original_remote)
            (root / 'authorization.json').write_text('isolated local authorization')
            value = {'candidate_id': '00000000-0000-0000-0000-000000000070',
                     'rollout_operation': 'preparation70_' + 'a' * 32, 'authority': 'isolated local simulation'}
            original_run = root / ('enrollment-' + value['candidate_id']) / 'registration-reopen'
            if resume:
                original_run.mkdir(parents=True)
                (original_run / 'remote-held-result.json').write_text(json.dumps({'phase': 'header',
                    'failure_type': 'FileNotFoundError', 'origin_function': 'mkdir', 'provider_creation_submitted': False}))
                (original_run / 'session-result.json').write_text(json.dumps({'statuses': ['HELD_NO_RETRY'], 'exit_code': 1}))
                (original_run / 'ssh-1-reserved.json').write_text('original-reservation-retained')
                old_failure = (original_run / 'remote-held-result.json').read_bytes()
            def send_freeze():
                _, run = flow.paths(value)
                if resume:
                    run = run / 'directory-preflight-resume'
                end = time.monotonic() + 15
                while time.monotonic() < end:
                    if (run / 'open-result.json').exists():
                        with (run / '001.command.json').open('x') as out:
                            json.dump({'action': 'freeze'}, out)
                        return
                    time.sleep(.02)
            thread = threading.Thread(target=send_freeze, daemon=True)
            with patch.object(flow.release, 'BASE', root), patch.object(flow, 'CONTROL', control), \
                 patch.object(flow, 'binding', return_value=value), patch.object(flow, 'browser_proof', return_value={}), \
                 patch.object(flow.release.helper.backup, 'protect_private'), \
                 patch.object(flow.release.helper.controller, 'ssh_args', return_value=[sys.executable, '-c', script]), \
                 contextlib.redirect_stdout(io.StringIO()):
                thread.start()
                flow.serve(directory_resume=resume)
                thread.join(timeout=2)
                _, run = flow.paths(value)
                if resume:
                    run = run / 'directory-preflight-resume'
                    self.assertEqual((original_run / 'remote-held-result.json').read_bytes(), old_failure)
                    self.assertEqual((original_run / 'ssh-1-reserved.json').read_text(), 'original-reservation-retained')
                    self.assertTrue((original_run / 'open-result.json').exists())
                    self.assertIn('parents=True', (run / 'corrected-remote.py').read_text())
                    self.assertEqual((control / 'remote.py').read_text(), original_remote)
                proof = json.loads((run / 'session-result.json').read_text())
                self.assertEqual(proof['status'], 'PASS_FINITE_ENROLLMENT_SESSION_CLOSED')
                self.assertEqual(proof['new_ssh_sessions'], 1)
                self.assertFalse(proof['provider_creation_submitted'])
                self.assertEqual(len(list(run.glob('ssh-*-reserved.json'))), 1)
                with patch.object(flow.subprocess, 'Popen') as second:
                    with self.assertRaises(AssertionError):
                        flow.serve(directory_resume=resume)
                    second.assert_not_called()

    def test_failed_browser_proof_consumes_no_scope_or_connection(self):
        with patch.object(flow, 'binding', return_value={}), \
             patch.object(flow, 'browser_proof', side_effect=AssertionError('not the visible founder browser')), \
             patch.object(flow.subprocess, 'Popen') as transport:
            with self.assertRaises(AssertionError):
                flow.serve()
            transport.assert_not_called()

    def test_directory_resume_rejects_any_later_or_uncertain_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            control = root / 'control'
            control.mkdir()
            (control / 'remote.py').write_text('folder.mkdir(mode=0o700)')
            value = {'candidate_id': '00000000-0000-0000-0000-000000000070'}
            with patch.object(flow.release, 'BASE', root), patch.object(flow, 'CONTROL', control), \
                 patch.object(flow, 'binding', return_value=value), patch.object(flow, 'browser_proof', return_value={}), \
                 patch.object(flow.subprocess, 'Popen') as transport:
                _, run = flow.paths(value)
                run.mkdir(parents=True)
                (run / 'remote-held-result.json').write_text(json.dumps({'phase': 'replacement_observation_dispatched_once',
                    'failure_type': 'FileNotFoundError', 'origin_function': 'mkdir', 'provider_creation_submitted': False}))
                (run / 'session-result.json').write_text(json.dumps({'statuses': ['HELD_NO_RETRY'], 'exit_code': 1}))
                with self.assertRaises(AssertionError):
                    flow.serve(directory_resume=True)
                transport.assert_not_called()
                self.assertFalse((run / 'directory-preflight-resume').exists())


if __name__ == '__main__':
    unittest.main()
