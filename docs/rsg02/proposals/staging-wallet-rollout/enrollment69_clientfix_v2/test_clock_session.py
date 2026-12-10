"""Real local pipes exercise the finite session; no network/provider operations."""
import contextlib,io,json,pathlib,sys,tempfile,threading,time,unittest
from unittest.mock import patch
import clock_flow as flow

class SessionTests(unittest.TestCase):
    def test_open_freeze_cleanup_share_one_transport(self):
        script="""import sys,json,time
sys.stdin.buffer.readline();h=json.loads(sys.stdin.buffer.readline())
print(json.dumps({'status':'NEED_FRESH_BROWSER_PROOF','candidate_id':h['candidate_id'],'nonce':'a'*64}),flush=True)
p=json.loads(sys.stdin.buffer.readline());assert p['nonce']=='a'*64 and p['candidate_id']==h['candidate_id']
print(json.dumps({'status':'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN','remaining_seconds':60,'expires_epoch':int(time.time())+60}),flush=True)
second=json.loads(sys.stdin.buffer.readline());assert second['action']=='freeze'
print(json.dumps({'status':'PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED','plan':{'offline_test_public_intent':True}}),flush=True)
print(json.dumps({'status':'PASS_ENROLLMENT_SCOPE_REMOVED'}),flush=True)
"""
        with tempfile.TemporaryDirectory() as tmp:
            parent=pathlib.Path(tmp);resume=parent/'clock-domain-resume';control=parent/'control';control.mkdir();(control/'remote.py').write_text('not executed by the local stub')
            (parent/'execution.json').write_text(json.dumps({'deadline_epoch':int(time.time())+1800}))
            for n in (1,2):(parent/f'ssh-{n}-reserved.json').write_text('{}')
            a={'approval_reference':'offline-real-pipe-test','request_sha256':'b'*64}
            def freeze_after_open():
                end=time.monotonic()+15
                while time.monotonic()<end:
                    if (resume/'open-result.json').exists():
                        (resume/'001.command.json').write_text(json.dumps({'action':'freeze'}));return
                    time.sleep(.02)
            t=threading.Thread(target=freeze_after_open,daemon=True)
            with patch.object(flow.repair,'verify',return_value={}),patch.object(flow.repair,'RUN',resume),patch.object(flow.repair,'CONTROL',control),patch.object(flow.r,'RUN',parent),patch.object(flow.r,'verify',return_value=(a,{})),patch.object(flow.r,'command',return_value={}),patch.object(flow.r,'browser_proof',return_value={'offline_public_proof':True}),patch.object(flow.r.rollout.gate.approved.f.controller,'ssh_args',return_value=[sys.executable,'-c',script]),contextlib.redirect_stdout(io.StringIO()):
                t.start();flow.serve();t.join(timeout=2)
            result=json.loads((resume/'session-result.json').read_text());self.assertEqual(result['status'],'PASS_FINITE_ENROLLMENT_SESSION_CLOSED')
            self.assertEqual(result['new_ssh_sessions'],1);self.assertTrue(result['closed'])
            self.assertEqual(len(list(parent.glob('ssh-*-reserved.json'))),3)
            self.assertEqual(json.loads((resume/'frozen-plan.json').read_text()),{'offline_test_public_intent':True})
    def test_insufficient_time_holds_before_transport_reservation(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=pathlib.Path(tmp);(p/'execution.json').write_text(json.dumps({'deadline_epoch':int(time.time())+100}))
            with patch.object(flow.repair,'verify',return_value={}),patch.object(flow.r,'RUN',p),patch.object(flow.r,'verify',return_value=({},{})),patch.object(flow.r,'command',return_value={}),patch.object(flow.r,'browser_proof',return_value={}),patch.object(flow.r,'reserve') as reserve,patch.object(flow.subprocess,'Popen') as transport:
                with self.assertRaises(AssertionError):flow.serve()
                reserve.assert_not_called();transport.assert_not_called()

if __name__=='__main__':unittest.main()
