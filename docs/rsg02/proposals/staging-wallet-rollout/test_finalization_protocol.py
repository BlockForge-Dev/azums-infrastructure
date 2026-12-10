"""Isolated simulated protocol control tests; no provider or device evidence."""
import contextlib
import hashlib
import io
import json
import pathlib
import tempfile
import types
import unittest
from unittest.mock import patch
import finalization_device_protocol as protocol


LIBRARY = '''
import pathlib,json
class Handoff:
 def __init__(self,c):
  self.config=c;self.folder=pathlib.Path(c['fixture_folder']);self.folder.mkdir()
 def record(self,v):
  with (self.folder/'simulated-calls.log').open('a') as f:f.write(v+'\\n')
 def prepare(self):self.record('prepare');return {'simulation_only':True}
 def reserve(self):self.record('reserve');return {'simulation_only':True}
 def reconcile(self,a):self.record('reconcile');return {'simulation_only':True}
 def close(self):self.record('close');return {'simulation_only':True}
'''


class ProtocolControls(unittest.TestCase):
    def execute(self, folder, commands, library_sha=None):
        reader = '# deliberately inert test reader'
        header = {'config':{'candidate_id':'314db30e-3943-47f9-9409-8db7f479451b',
                            'fixture_folder':str(folder)},
                  'library_sha256':library_sha or hashlib.sha256(LIBRARY.encode()).hexdigest(),
                  'reader_sha256':hashlib.sha256(reader.encode()).hexdigest()}
        data='\n'.join(json.dumps(v) for v in [header]+commands)+'\n'
        with patch.object(protocol.sys,'stdin',types.SimpleNamespace(buffer=io.BytesIO(data.encode()))), \
             patch.object(protocol.signal,'SIGALRM',14,create=True), \
             patch.object(protocol.signal,'signal'), patch.object(protocol.signal,'alarm',create=True), \
             contextlib.redirect_stdout(io.StringIO()):
            protocol.run(LIBRARY,reader)

    def test_changed_library_cannot_open_a_scope(self):
        with tempfile.TemporaryDirectory(prefix='azums-simulated-protocol-') as parent:
            folder=pathlib.Path(parent)/'scope'
            with self.assertRaises(AssertionError):
                self.execute(folder,[{'action':'close'}],library_sha='0'*64)
            self.assertFalse(folder.exists())

    def test_reserve_and_original_reconciliation_then_one_close(self):
        with tempfile.TemporaryDirectory(prefix='azums-simulated-protocol-') as parent:
            folder=pathlib.Path(parent)/'scope'
            self.execute(folder,[{'action':'reserve'},{'action':'reconcile','activity_id':'synthetic'}, {'action':'close'}])
            self.assertEqual((folder/'simulated-calls.log').read_text().splitlines(),['prepare','reserve','reconcile','close'])

    def test_unknown_command_closes_original_scope_and_cannot_create(self):
        with tempfile.TemporaryDirectory(prefix='azums-simulated-protocol-') as parent:
            folder=pathlib.Path(parent)/'scope'
            with self.assertRaises(ValueError):
                self.execute(folder,[{'action':'unreviewed-create'}])
            self.assertEqual((folder/'simulated-calls.log').read_text().splitlines(),['prepare','close'])

    def test_connection_loss_closes_without_reset_or_retry(self):
        with tempfile.TemporaryDirectory(prefix='azums-simulated-protocol-') as parent:
            folder=pathlib.Path(parent)/'scope'
            with self.assertRaises(AssertionError):
                self.execute(folder,[{'action':'reserve'}])
            self.assertEqual((folder/'simulated-calls.log').read_text().splitlines(),['prepare','reserve','close'])


if __name__=='__main__':unittest.main()
