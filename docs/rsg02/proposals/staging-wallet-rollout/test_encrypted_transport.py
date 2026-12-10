"""Real local child processes only: no SSH, network, provider or staged data."""
import io,pathlib,secrets,sys,tempfile,unittest
from encrypted_transport import export,ExportFailure,backup,classify
class Transport(unittest.TestCase):
    def test_valid_output_is_authenticated_and_matches(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive=pathlib.Path(tmp)/'archive';key=secrets.token_bytes(32)
            facts=export([sys.executable,'-c',"import sys;sys.stdin.buffer.read();sys.stdout.buffer.write(b'PGDMP'+b'x'*8192)"],b'local test input',archive,key,seconds=5)
            result=io.BytesIO()
            with archive.open('rb') as stream:backup.verified_decrypt(stream,key,result)
            self.assertEqual(result.getvalue(),b'PGDMP'+b'x'*8192);self.assertEqual(facts['classification'],'SUCCESS')
    def test_early_rejection_retains_safe_diagnostic_without_raw_secret(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ExportFailure) as failure:
                export([sys.executable,'-c',"import sys;sys.stderr.write('Connection timed out SECRET');sys.exit(255)"],b'x'*1048576,pathlib.Path(tmp)/'archive',secrets.token_bytes(32),seconds=5)
            facts=failure.exception.facts
            self.assertEqual(facts['classification'],'CONNECT_TIMEOUT');self.assertNotIn('SECRET',str(facts));self.assertEqual(facts['exit_code'],255)
    def test_timeout_does_not_pass_empty_archive(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ExportFailure) as failure:
                export([sys.executable,'-c','import time;time.sleep(10)'],b'',pathlib.Path(tmp)/'archive',secrets.token_bytes(32),seconds=.3)
            self.assertNotEqual(failure.exception.facts['exit_code'],0)
    def test_size_limit_fails_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ExportFailure):
                export([sys.executable,'-c',"import sys;sys.stdin.buffer.read();sys.stdout.buffer.write(b'x'*200)"],b'',pathlib.Path(tmp)/'archive',secrets.token_bytes(32),seconds=5,limit=100)
    def test_pinned_host_and_auth_errors_classified(self):
        self.assertEqual(classify(b'Host key verification failed.'),'HOST_KEY_REJECTED')
        self.assertEqual(classify(b'Permission denied (publickey).'),'SSH_AUTH_REJECTED')
if __name__=='__main__':unittest.main()
