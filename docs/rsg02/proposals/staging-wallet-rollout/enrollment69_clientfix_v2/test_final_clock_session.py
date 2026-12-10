"""Verify the new append-only allowance is one connection, not a counter reset."""
import contextlib,io,json,pathlib,sys,tempfile,threading,time,unittest
from unittest.mock import patch
import final_clock_flow as flow

class FinalSession(unittest.TestCase):
    def test_one_new_session_open_export_cleanup(self):
        script="""import sys,json,time
sys.stdin.buffer.readline();h=json.loads(sys.stdin.buffer.readline())
print(json.dumps({'status':'NEED_FRESH_BROWSER_PROOF','candidate_id':h['candidate_id'],'nonce':'a'*64}),flush=True)
p=json.loads(sys.stdin.buffer.readline());assert p['nonce']=='a'*64
print(json.dumps({'status':'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN','remaining_seconds':60,'expires_epoch':int(time.time())+60}),flush=True)
second=json.loads(sys.stdin.buffer.readline());assert second['action']=='freeze'
print(json.dumps({'status':'PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED','plan':{'isolated_local_public_intent':True}}),flush=True)
print(json.dumps({'status':'PASS_ENROLLMENT_SCOPE_REMOVED'}),flush=True)
"""
        with tempfile.TemporaryDirectory() as tmp:
            root=pathlib.Path(tmp);budget=root/'budget';resume=root/'final';control=root/'control';control.mkdir();(control/'remote.py').write_text('never executed by local stub')
            a={'approval_reference':'isolated-local-pipe-test','request_sha256':'a'*64}
            def send_freeze():
                end=time.monotonic()+15
                while time.monotonic()<end:
                    if (resume/'open-result.json').exists():
                        (resume/'001.command.json').write_text(json.dumps({'action':'freeze'}));return
                    time.sleep(.02)
            t=threading.Thread(target=send_freeze,daemon=True)
            with patch.object(flow,'BUDGET',budget),patch.object(flow.repair,'RUN',resume),patch.object(flow.repair,'CONTROL',control),patch.object(flow.repair,'verify',return_value={}),patch.object(flow.r,'verify',return_value=(a,{})),patch.object(flow.r,'command',return_value={}),patch.object(flow.r,'browser_proof',return_value={}),patch.object(flow.r.rollout.gate.approved.f.controller,'ssh_args',return_value=[sys.executable,'-c',script]),contextlib.redirect_stdout(io.StringIO()):
                t.start();flow.serve();t.join(timeout=2)
            result=json.loads((resume/'session-result.json').read_text());self.assertEqual(result['status'],'PASS_FINITE_ENROLLMENT_SESSION_CLOSED')
            self.assertEqual(len(list(budget.glob('ssh-*-reserved.json'))),1)
            self.assertEqual(json.loads((budget/'execution.json').read_text())['max_ssh_sessions'],1)
    def test_existing_budget_is_never_reinitialized(self):
        with tempfile.TemporaryDirectory() as tmp:
            budget=pathlib.Path(tmp);(budget/'execution.json').write_text('immutable-old-budget')
            with patch.object(flow,'BUDGET',budget),patch.object(flow.repair,'verify',return_value={}),patch.object(flow.r,'verify',return_value=({},{})),patch.object(flow.r,'command',return_value={}),patch.object(flow.r,'browser_proof',return_value={}),patch.object(flow.subprocess,'Popen') as transport:
                with self.assertRaises(AssertionError):flow.serve()
                transport.assert_not_called();self.assertEqual((budget/'execution.json').read_text(),'immutable-old-budget')

if __name__=='__main__':unittest.main()
