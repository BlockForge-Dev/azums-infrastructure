"""Clock-domain and append-only repair checks; all execution is local/inert."""
import copy,contextlib,io,json,time,unittest
from unittest.mock import patch
import clock_handoff as clock
import prepare_clock_resume as repair
import clock_flow
from test_bound_enrollment import base

def proof():
    return {'nonce':'a'*64,'candidate_id':'17ef648e-f797-4556-b96f-25e988862b78','local_verified_epoch':1000,'browser':{'observed_epoch':1000,'browser_pid':123},'foreground':{'observed_epoch':1000,'controlled_browser_pid':123}}

def bind(p=None,**changes):
    args={'nonce':'a'*64,'issued_epoch':1007,'issued_monotonic':200.0,'now_monotonic':201.0};args.update(changes)
    return clock.bind_proof(proof() if p is None else p,**args)

class ClockProof(unittest.TestCase):
    def test_host_clock_difference_uses_conservative_nonce_bound(self):
        for epoch in (1,1000,1007,2000000000):
            result=bind(issued_epoch=epoch)
            self.assertEqual(result['browser']['observed_epoch'],epoch)
            self.assertEqual(result['foreground']['local_observed_epoch'],1000)
            self.assertEqual(result['browser']['time_basis'],'server_nonce_issued_before_capture')
    def test_does_not_mutate_source_proof(self):
        p=proof();old=copy.deepcopy(p);bind(p);self.assertEqual(p,old)
    def test_changed_nonce_or_customer_attempt_rejected(self):
        for k,v in [('nonce','b'*64),('candidate_id','9402a069-8dda-4b91-991a-a3f910ab6ee0')]:
            p=proof();p[k]=v
            with self.assertRaises(ValueError):bind(p)
    def test_server_challenge_lifetime_not_extended(self):
        for now in (199.9,205.001,1000):
            with self.assertRaises(ValueError):bind(now_monotonic=now)
    def test_stale_local_browser_or_focus_not_refreshed_by_nonce(self):
        for kind,stamp in [('browser',989),('foreground',994),('browser',1001),('foreground',1001)]:
            p=proof();p[kind]['observed_epoch']=stamp
            with self.assertRaises(ValueError):bind(p)
    def test_missing_or_noninteger_times_rejected(self):
        p=proof();p['local_verified_epoch']=1000.0
        with self.assertRaises(ValueError):bind(p)
        p=proof();p['browser']['observed_epoch']=True
        with self.assertRaises(ValueError):bind(p)
    def test_remote_program_retains_identity_and_is_inert_on_import(self):
        ns={'__name__':'offline_clock_program'};source=repair.remote_source();exec(compile(source,'offline','exec'),ns)
        self.assertEqual(ns['CANDIDATE'],repair.runner.spec.CANDIDATE)
        result=ns['prepare'](base(),'/opt/azums/rsg02/staging-wallet-activation/enrollment_'+ns['CANDIDATE']+'/clock-domain-resume/manual-scope.json')
        self.assertEqual(result['services']['api']['environment']['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED'],'false')
        self.assertEqual(result['services']['api']['environment']['AZUMS_PAYSTACK_ENABLED'],'false')
        self.assertEqual(ns['folder'],None)
    def test_old_scope_file_path_cannot_be_reused(self):
        ns={'__name__':'offline_clock_program'};exec(compile(repair.remote_source(),'offline','exec'),ns)
        with self.assertRaises(AssertionError):ns['prepare'](base(),'/opt/azums/rsg02/staging-wallet-activation/enrollment_'+ns['CANDIDATE']+'/manual-scope.json')
    def test_browser_reads_append_only_result_path(self):
        old,new=repair.browser_source()
        self.assertIn("+'/clock-domain-resume/open-result.json'",new)
        self.assertIn('customer-enrollment-'+repair.runner.spec.CANDIDATE+'-clock-resume',new)
        self.assertIn("candidate='17ef648e-f797-4556-b96f-25e988862b78'",new)
        self.assertNotEqual(old,new)
    def test_default_controller_is_inert(self):
        with patch.object(repair,'verify',side_effect=AssertionError('no authority read')),contextlib.redirect_stdout(io.StringIO()) as output:clock_flow.main('scope')
        self.assertEqual(json.loads(output.getvalue())['status'],'INERT')

if __name__=='__main__':unittest.main()
