"""Prevent mixed original/corrected candidate identities before any authority use."""
import json,pathlib,subprocess,sys,types,unittest
from unittest.mock import patch
import enrollment_clientfix_run as runner

EXPECTED='17ef648e-f797-4556-b96f-25e988862b78'

class BindingTests(unittest.TestCase):
    def test_actual_loaded_spec_and_paths_are_the_fresh_candidate(self):
        self.assertEqual(runner.spec.CANDIDATE,EXPECTED)
        self.assertEqual(pathlib.Path(runner.spec.__file__).parent.resolve(),runner.HERE)
        self.assertEqual(runner.RUN.name,'enrollment-'+EXPECTED)
        self.assertEqual(runner.BROWSER.name,'customer-enrollment-'+EXPECTED)
        self.assertFalse(runner.RUN.exists());self.assertFalse(runner.BROWSER.exists())
    def test_remote_and_public_scope_share_exact_identity(self):
        ns={'__name__':'offline_bound_program'}
        exec(compile(runner.remote_program(),'offline_bound_program','exec'),ns)
        self.assertEqual(ns['CANDIDATE'],EXPECTED)
        self.assertEqual(ns['scope'](1000,1890)['attempt_id'],EXPECTED)
        self.assertNotEqual(ns['CANDIDATE'],'9402a069-8dda-4b91-991a-a3f910ab6ee0')
    def test_wrong_module_location_holds_before_approval_read(self):
        wrong=types.SimpleNamespace(__file__=str(runner.HERE.parent/'enrollment69_spec.py'))
        with patch.object(runner,'spec',wrong):
            with self.assertRaises(AssertionError):runner.verify()
    def test_parent_module_preload_cannot_replace_bound_module(self):
        code="import json,sys;sys.path.insert(0,sys.argv[1]);import enrollment69_spec as old;sys.path.insert(0,sys.argv[2]);import enrollment_clientfix_run as new;print(json.dumps({'old':old.CANDIDATE,'new':new.spec.CANDIDATE,'path':str(new.HERE)}))"
        p=subprocess.run([sys.executable,'-c',code,str(runner.HERE.parent),str(runner.HERE)],capture_output=True,timeout=20)
        self.assertEqual(p.returncode,0,p.stderr.decode());v=json.loads(p.stdout)
        self.assertEqual(v['old'],'9402a069-8dda-4b91-991a-a3f910ab6ee0');self.assertEqual(v['new'],EXPECTED)
        self.assertEqual(pathlib.Path(v['path']),runner.HERE)
    def test_direct_entrypoint_and_browser_inert_report_fresh_candidate(self):
        commands=[[sys.executable,str(runner.HERE/'enrollment_clientfix_run.py'),'scope'],['node',str(runner.HERE/'enrollment_clientfix_browser.cjs')]]
        for args in commands:
            with self.subTest(command=args[0]):
                p=subprocess.run(args,capture_output=True,timeout=20);self.assertEqual(p.returncode,0,p.stderr.decode())
                self.assertEqual(json.loads(p.stdout)['candidate_id'],EXPECTED)

if __name__=='__main__':unittest.main()
