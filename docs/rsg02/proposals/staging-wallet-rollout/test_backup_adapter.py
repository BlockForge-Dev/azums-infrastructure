"""Offline target/quiescence tests. Every subprocess is intercepted; no SSH."""
import json,types,unittest
from unittest.mock import patch
from backup_adapter import remote

class Target(unittest.TestCase):
    def run_remote(self,case):
        dumps=[]
        def output(args,**kwargs):
            if args[:2]==['docker','inspect']:
                name=args[2]
                if name.endswith('-postgres-1'):
                    return json.dumps([{'Config':{'Labels':{'com.docker.compose.project':'azums-staging','com.docker.compose.service':'postgres'},'Env':['POSTGRES_USER=azums_staging','POSTGRES_DB='+('wrong' if case=='database' else 'azums_staging')]},'State':{'Running':True},'Image':('wrong' if case=='image' else 'sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675')}]).encode()
                service=name.removeprefix('azums-staging-').removesuffix('-1')
                assert service in ['api','payment-worker','native-observer','mailer']
                return json.dumps([{'Config':{'Labels':{'com.docker.compose.project':('production' if case=='project' else 'azums-staging'),'com.docker.compose.service':('unknown' if case=='service' else service)}},'State':{'Running':case=='running'}}]).encode()
            assert args[0:2]==['docker','exec'] and 'psql' in args
            assert 'default_transaction_read_only=on' in args[3]
            return b'f\n' if case=='guard_or_sessions' else b't\n'
        def run(args,**kwargs):
            assert args[:2]==['docker','exec'] and 'pg_dump' in args and '--format=custom' in args
            dumps.append(args);return types.SimpleNamespace(returncode=0)
        with patch('subprocess.check_output',output),patch('subprocess.run',run):
            with self.assertRaises(SystemExit) as stopped:exec(compile(remote(),'<reviewed backup remote>','exec'),{})
        self.assertEqual(stopped.exception.code,0 if case=='valid' else 91)
        self.assertEqual(len(dumps),1 if case=='valid' else 0)
    def test_quiesced_exact_staging_reaches_one_readonly_dump(self):self.run_remote('valid')
    def test_running_service_blocks_dump(self):self.run_remote('running')
    def test_wrong_project_blocks_dump(self):self.run_remote('project')
    def test_wrong_service_blocks_dump(self):self.run_remote('service')
    def test_wrong_database_blocks_dump(self):self.run_remote('database')
    def test_wrong_image_blocks_dump(self):self.run_remote('image')
    def test_guard_or_session_mismatch_blocks_dump(self):self.run_remote('guard_or_sessions')

if __name__=='__main__':unittest.main()
