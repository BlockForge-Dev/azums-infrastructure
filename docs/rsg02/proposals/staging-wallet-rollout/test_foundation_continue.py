"""Continuation authorization and source gates; no external process is run."""
import json,pathlib,tempfile,unittest
from unittest.mock import patch
import foundation_continue as flow
class Continuation(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        self.root=pathlib.Path(self.temp.name);self.base=self.root/'private';self.base.mkdir()
        self.packet=self.root/'packet';self.packet.mkdir();(self.packet/'index.json').write_text('{}')
        (self.root/'control').write_text('reviewed local control')
        self.inputs=self.root/'inputs.json';self.inputs.write_text(json.dumps({'controls':{'control':flow.prior.sha(self.root/'control')},'foundation_packet_index_sha256':flow.prior.sha(self.packet/'index.json')}))
        self.request=self.root/'request.md';self.request.write_text(flow.prior.sha(self.inputs))
        self.auth=self.root/'approval.json';self.write_auth()
        old=self.root/'old';old.mkdir()
        (old/'reconciliation-result.json').write_text(json.dumps({'live_state':'UNCHANGED_SCHEMA_45_ALL_SERVICES_RUNNING','operation_folder_exists':False,'ssh_sessions_used':3}))
        (self.base/'foundation-current-execution.json').write_text(json.dumps({'folder':'old'}))
        for name,value in [('ROOT',self.root),('BASE',self.base),('AUTH',self.auth),('INPUTS',self.inputs),('REQUEST',self.request)]:
            p=patch.object(flow,name,value);p.start();self.addCleanup(p.stop)
        for obj,name,value in [(flow.prior.adapter,'PACKET',self.packet),(flow.prior,'fingerprint',lambda _:flow.prior.adapter.SOURCE),(flow.prior,'sources',lambda:{})]:
            p=patch.object(obj,name,value);p.start();self.addCleanup(p.stop)
    def write_auth(self,**changes):
        value={'status':'APPROVED_EXACT_FOUNDATION_CONTINUATION_ONLY','request_sha256':flow.prior.sha(self.request),'inputs_manifest_sha256':flow.prior.sha(self.inputs),'approval_reference':'unit-test-only','source_sha256':flow.prior.adapter.SOURCE}
        value.update(changes);self.auth.write_text(json.dumps(value))
    def test_exact_source_review_and_reconciled_old_attempt_pass(self):self.assertTrue(flow.verify()['approval_reference'])
    def test_missing_approval_stops_before_ssh(self):
        self.auth.unlink()
        with patch.object(flow.prior.controller,'ssh_args',side_effect=AssertionError('Must not dispatch')) as ssh:
            with self.assertRaises(AssertionError):flow.start()
            ssh.assert_not_called()
    def test_wrong_approval_scope_blocks(self):
        self.write_auth(status='APPROVED_EXACT_FOUNDATION_ROLLOUT_ONLY')
        with self.assertRaises(AssertionError):flow.verify()
    def test_control_drift_blocks(self):
        (self.root/'control').write_text('changed')
        with self.assertRaises(AssertionError):flow.verify()
    def test_unreconciled_original_operation_blocks(self):
        (self.root/'old/reconciliation-result.json').write_text(json.dumps({'live_state':'UNVERIFIED'}))
        with self.assertRaises(AssertionError):flow.verify()
    def test_changed_request_blocks(self):
        self.request.write_text('changed request')
        with self.assertRaises(AssertionError):flow.verify()
if __name__=='__main__':unittest.main()
