"""Boundary and failure tests for the private bridge; no external operations."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import remote


class Tests(unittest.TestCase):
    def test_review_file_ownership_precedes_private_operator(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory)
            s.config={k:'a'*64 for k in ['founder_decision_sha256','root_credential_sha256','transport_evidence_sha256']}
            s.start_watchdog=lambda:None
            body='isolated synthetic body'
            def command(action):
                self.assertEqual(action,'prepare')
                chown.assert_called_once_with(s.folder/'review-native-window.json',10001,10001)
                chmod.assert_called_once_with(s.folder/'review-native-window.json',0o400)
                return {'request_sha256':remote.hashlib.sha256(body.encode()).hexdigest()}
            s.command=command;s.sql=lambda q:body
            with patch.object(remote.os,'chown',create=True) as chown,patch.object(remote.os,'chmod') as chmod:
                self.assertEqual(s.prepare()['body'],body)

    def unarmed_session(self,folder):
        s=object.__new__(remote.Session);s.folder=folder;s.image='image'
        s.config={'source_sha256':remote.SOURCE,'founder_decision_sha256':'a'*64,'unarmed_preflight_continuation':True}
        s.call=lambda *a,**k:json.dumps([{'Image':'image','State':{'Running':True},'Mounts':[1,2,3]}]).encode()
        def sql(query):
            if '_sqlx_migrations' in query:return '72|72'
            if "state||'|'" in query:return 'unknown|1|true'
            return '0'
        s.sql=sql
        (folder/'execution.json').write_text(json.dumps({'window_id':remote.W,'source_sha256':remote.SOURCE,'founder_decision_sha256':'a'*64}))
        return s

    def test_only_unarmed_preflight_can_continue_once(self):
        with tempfile.TemporaryDirectory() as directory:
            s=self.unarmed_session(Path(directory))
            self.assertFalse(s.preflight()['window_started'])
            with self.assertRaises(FileExistsError):s.preflight()

    def test_armed_preparation_cannot_continue(self):
        for marker in ['review-native-window.json','prepare-started.json','reserve-started.json','submit-started.json']:
            with tempfile.TemporaryDirectory() as directory:
                s=self.unarmed_session(Path(directory));(s.folder/marker).write_text('{}')
                with self.assertRaises(ValueError):s.preflight()

    def test_existing_window_cannot_continue(self):
        with tempfile.TemporaryDirectory() as directory:
            s=self.unarmed_session(Path(directory));prior=s.sql
            s.sql=lambda query:'1' if 'FROM turnkey_native_device_windows' in query else prior(query)
            with self.assertRaises(ValueError):s.preflight()

    def test_different_decision_cannot_continue(self):
        with tempfile.TemporaryDirectory() as directory:
            s=self.unarmed_session(Path(directory));s.config['founder_decision_sha256']='b'*64
            with self.assertRaises(ValueError):s.preflight()

    def test_wrong_source_rejected_before_io(self):
        with patch.object(remote.subprocess,'run',side_effect=AssertionError('no IO')):
            with self.assertRaises(ValueError):remote.Session({'source_sha256':'0'*64,'policy_sha256':remote.POLICY})

    def test_sql_cannot_mutate(self):
        s=object.__new__(remote.Session)
        with self.assertRaises(ValueError):s.sql('UPDATE anything SET state=1')

    def test_library_hash_mismatch_rejected(self):
        with self.assertRaises(ValueError):remote.libraries({'libraries':{'operator':{'hex':b'raise Exception()'.hex(),'sha256':'0'*64}}})

    def test_creation_command_is_claimed_before_call_and_cannot_repeat(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory);s.queries=0;s.common={};s.image='image';s.provider='provider'
            class Prepared:
                provider_read_ceiling=0
                provider_submission_ceiling=1
                args=['opaque-command']
                stdin=b'private-authorization-never-written'
            s.operator={'prepare':lambda *a,**k:Prepared()}
            def call(args,seconds,input):
                self.assertTrue((s.folder/'submit-started.json').exists())
                self.assertEqual(input,Prepared.stdin)
                raise TimeoutError('uncertain')
            s.call=call
            with self.assertRaises(TimeoutError):s.command('submit',stdin=Prepared.stdin)
            with self.assertRaises(ValueError):s.command('submit',stdin=Prepared.stdin)
            self.assertNotIn('private-authorization',(s.folder/'submit-started.json').read_text())
            self.assertEqual(len(list(s.folder.iterdir())),1)

    def test_provider_read_ceiling_rejects_before_call(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory);s.queries=40;s.common={};s.image='image';s.provider='provider'
            class Prepared:
                provider_read_ceiling=8
                provider_submission_ceiling=0
            s.operator={'prepare':lambda *a,**k:Prepared()}
            s.call=lambda *a,**k:(_ for _ in ()).throw(AssertionError('no call'))
            with self.assertRaises(ValueError):s.command('prepare')
            self.assertEqual(list(s.folder.iterdir()),[])

    def test_empty_close_response_records_closure(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory);s.queries=0;s.common={};s.image='image';s.provider='provider'
            class Prepared:
                provider_read_ceiling=0;provider_submission_ceiling=0;args=[];stdin=None
            s.operator={'prepare':lambda *a,**k:Prepared()};s.call=lambda *a,**k:b''
            self.assertTrue(s.command('close')['closed'])

    def test_uncertain_cleanup_keeps_independent_watchdog(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory);s.started_watcher=True;s.watcher='own-watcher'
            (s.folder/'prepare-started.json').write_text('{}')
            s.command=lambda *a,**k:(_ for _ in ()).throw(TimeoutError())
            s.call=lambda *a,**k:(_ for _ in ()).throw(AssertionError('must not stop watchdog'))
            s.cleanup()

    def test_finish_uses_runtime_readonly_proof_and_preserves_acceptance(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory)
            def sql(query,*,runtime=False):
                self.assertTrue(runtime);self.assertIn('native_wallet_ownership_proofs',query);return 't'
            s.sql=sql
            value=s.finish();self.assertEqual(value['accounts'],2)
            self.assertFalse(value['signing_authorized'])
            self.assertTrue((s.folder/'accepted.json').exists())

    def test_no_acceptance_when_proof_missing(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory);s.sql=lambda *a,**k:'f'
            with self.assertRaises(ValueError):s.finish()
            self.assertFalse((s.folder/'accepted.json').exists())


if __name__=='__main__':unittest.main(verbosity=2)
