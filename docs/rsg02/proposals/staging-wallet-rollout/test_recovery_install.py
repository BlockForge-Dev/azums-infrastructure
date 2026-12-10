"""Loader acceptance on local processes: binary framing and command boundaries."""
import hashlib,json,subprocess,sys,unittest
from unittest.mock import patch
import recovery_install as recovery
class Loader(unittest.TestCase):
    def test_exact_header_and_all_binary_values_survive(self):
        program=b'import sys,hashlib,json;h=json.loads(sys.stdin.buffer.readline());p=sys.stdin.buffer.read();print(json.dumps(dict(header=h,digest=hashlib.sha256(p).hexdigest(),size=len(p))))'
        binary=bytes(range(256))*4096;header={'kind':'local-only','counter':1}
        result=subprocess.run([sys.executable,'-c',recovery.LOADER],input=program.hex().encode()+b'\n'+json.dumps(header).encode()+b'\n'+binary,capture_output=True,timeout=10,check=True)
        value=json.loads(result.stdout);self.assertEqual(value,{'header':header,'digest':hashlib.sha256(binary).hexdigest(),'size':len(binary)})
    def test_scope_cannot_dispatch(self):
        with patch('subprocess.Popen') as dispatch:
            recovery.main(False);dispatch.assert_not_called()
    def test_missing_exact_approval_blocks(self):
        with patch.object(recovery,'AUTH',recovery.ROOT/'docs/rsg02/DOES-NOT-EXIST-APPROVAL.json'),patch('subprocess.Popen') as dispatch:
            with self.assertRaises(AssertionError):recovery.main(True)
            dispatch.assert_not_called()
    def test_remote_command_contains_no_embedded_quote_or_program(self):
        self.assertNotIn(chr(34),recovery.LOADER);self.assertNotIn(chr(39),recovery.LOADER)
        self.assertLess(len(recovery.LOADER),100)
if __name__=='__main__':unittest.main()
