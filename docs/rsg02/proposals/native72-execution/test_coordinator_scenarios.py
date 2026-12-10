"""Simulated coordinator scenarios, isolated from the running real workflow.

No provider, SSH, passkey, browser or staging database operation is performed.
The already accepted coordinator sources are not modified by these tests.
"""
import contextlib
import json
import tempfile
import time
import types
import unittest
from pathlib import Path
from unittest.mock import patch
import workflow


class Scenarios(unittest.TestCase):
    def scenario(self,folder,failure=None):
        provider=folder/'provider';provider.mkdir()
        calls=[]
        def read(path):
            name=path.name
            if name=='coordinator-local-acceptance.json':return {'status':'PASS_LOCAL_COORDINATOR_BOUNDARY_TESTS_ONLY','tests_passed':22,'control_hashes':{}}
            if name=='state.json':return {'phase':'unarmed_card_visible','user_device_ready':True,'device_ready_epoch_ms':time.time()*1000}
            if name=='active-review.json':return {'expires_epoch':int(time.time())+900}
            raise AssertionError('Unexpected synthetic read '+name)
        def inbox(target,action,**kwargs):
            calls.append(('inbox',action))
            if action=='status':return {'phase':'ENCRYPTED_ONE_WORKSPACE_APPROVAL_READY'}
            if action=='connect-original':return {'connected':True,'connected_wallet_accounts':2}
            if action=='wallets':return {'ownership_verified':True}
            return {}
        def operator(action,**kwargs):
            calls.append(('operator',action))
            if failure==action:raise TimeoutError('Isolated synthetic failure')
            if action=='prepare':return {'window_id':workflow.local.W,'creation_submitted':False}
            if action=='reconcile':return {k:True for k in ['customer_root_verified','exactly_one_child_added','delegated_policies_absent']}
            if action=='finish':return {'status':'PASS_FIRST_CUSTOMER_WALLET_CREATED_CONNECTED_AND_OWNERSHIP_VERIFIED'}
            return {}
        def wait_file(path,seconds=90):
            if path.name=='preflight-result.json':return {'status':'complete','result':{'window_started':False}}
            if path.name=='submit-result.json':
                if failure=='lost-submit-result':raise TimeoutError('Isolated uncertain response')
                return {'result':{'provider_submissions':1,'wallet_accepted':False,'provider_activity':'00000000-0000-0000-0000-000000000123','http_status':200}}
            if path.name=='cleanup-heartbeat.json':return {}
            raise AssertionError('Unexpected synthetic wait '+path.name)
        stack=contextlib.ExitStack()
        for target,value in [('CASE',folder),('PROVIDER',provider),('STATE',{'creation_submitted':False,'ownership_verified':False}),
                             ('read',read),('inbox',inbox),('operator',operator),('wait_file',wait_file),('child',lambda *a:None),('ensure_customer',lambda:folder/'customer')]:
            stack.enter_context(patch.object(workflow,target,value))
        stack.enter_context(patch.object(workflow.local,'sha',return_value='a'*64))
        stack.enter_context(patch.object(workflow.subprocess,'run',return_value=types.SimpleNamespace(returncode=0)))
        return stack,calls

    def test_complete_simulated_sequence_runs_once_in_dependency_order(self):
        with tempfile.TemporaryDirectory() as directory:
            folder=Path(directory);stack,calls=self.scenario(folder)
            with stack:workflow.main()
            self.assertEqual([action for kind,action in calls if kind=='operator'],['prepare','reserve','reconcile','connect-reader','finish'])
            queued=[json.loads(p.read_text()) for p in folder.glob('*.command.json')]
            self.assertEqual(queued,[{'action':'relay'}])
            accepted=json.loads((folder/'workflow-state.json').read_text())
            self.assertEqual(accepted['status'],'PASS_GENUINE_WALLET_CREATION_AND_OWNERSHIP')
            self.assertTrue(accepted['ownership_verified'])
            # All PASS data in this test is synthetic and confined to Temp.

    def test_failed_prepare_never_dispatches_or_claims_ownership(self):
        with tempfile.TemporaryDirectory() as directory:
            folder=Path(directory);stack,calls=self.scenario(folder,'prepare')
            with stack,self.assertRaises(TimeoutError):workflow.main()
            self.assertEqual([action for kind,action in calls if kind=='operator'],['prepare'])
            self.assertEqual(list(folder.glob('*.command.json')),[])
            self.assertFalse((folder/'workflow-accepted.json').exists())

    def test_lost_submission_result_retains_uncertainty_without_repeat(self):
        with tempfile.TemporaryDirectory() as directory:
            folder=Path(directory);stack,calls=self.scenario(folder,'lost-submit-result')
            with stack,self.assertRaises(TimeoutError):workflow.main()
            queued=[json.loads(p.read_text()) for p in folder.glob('*.command.json')]
            self.assertEqual(queued,[{'action':'relay'}])
            state=json.loads((folder/'workflow-state.json').read_text())
            self.assertIsNone(state['creation_submitted']);self.assertFalse(state['ownership_verified'])
            self.assertNotIn(('operator','reconcile'),calls)
            self.assertFalse((folder/'workflow-accepted.json').exists())


if __name__=='__main__':unittest.main(verbosity=2)
