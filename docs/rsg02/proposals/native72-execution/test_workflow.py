"""Offline coordinator tests. They do not establish provider acceptance."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import workflow


class Tests(unittest.TestCase):
    def test_uncertainty_is_durable_before_submission_ipc(self):
        with tempfile.TemporaryDirectory() as directory:
            folder=Path(directory);state={'creation_submitted':False,'ownership_verified':False}
            with patch.object(workflow,'CASE',folder),patch.object(workflow,'STATE',state),patch.object(workflow,'save_new',side_effect=TimeoutError()):
                with self.assertRaises(TimeoutError):workflow.queue_relay_once()
            durable=json.loads((folder/'workflow-state.json').read_text())
            self.assertIsNone(durable['creation_submitted']);self.assertEqual(durable['submission_state'],'possibly_submitted')
            self.assertFalse(durable['ownership_verified'])

    def test_inbox_queues_once_and_never_retries_a_timeout(self):
        with tempfile.TemporaryDirectory() as directory:
            folder=Path(directory)
            with patch.object(workflow,'wait_file',side_effect=TimeoutError()):
                with self.assertRaises(TimeoutError):workflow.inbox(folder,'capture')
            files=list(folder.glob('*.command.json'));self.assertEqual(len(files),1)
            self.assertEqual(json.loads(files[0].read_text()),{'action':'capture'})

    def test_inbox_rejects_held_result(self):
        with tempfile.TemporaryDirectory() as directory:
            with patch.object(workflow,'wait_file',return_value={'status':'held'}):
                with self.assertRaises(ValueError):workflow.inbox(Path(directory),'status')

    def test_operator_queues_only_original_activity_and_rejects_hold(self):
        with tempfile.TemporaryDirectory() as directory:
            folder=Path(directory)
            with patch.object(workflow,'CASE',folder),patch.object(workflow,'wait_file',return_value={'status':'held'}):
                with self.assertRaises(ValueError):workflow.operator('reconcile',activity_id='same-original-activity')
            files=list(folder.glob('*.command.json'));self.assertEqual(len(files),1)
            self.assertEqual(json.loads(files[0].read_text()),{'action':'reconcile','activity_id':'same-original-activity'})

    def test_progress_keeps_creation_and_ownership_separate(self):
        with tempfile.TemporaryDirectory() as directory:
            state={'creation_submitted':False,'ownership_verified':False}
            with patch.object(workflow,'CASE',Path(directory)),patch.object(workflow,'STATE',state):
                workflow.progress('VERIFYING_ACTUAL_PROVIDER_RESULT',creation_submitted=True)
                value=json.loads((Path(directory)/'workflow-state.json').read_text())
                self.assertTrue(value['creation_submitted']);self.assertFalse(value['ownership_verified'])


if __name__=='__main__':unittest.main(verbosity=2)
