"""Offline framing/transport boundary checks; no live connection."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import local


class Tests(unittest.TestCase):
    def test_keepalive_retains_pinned_transport_and_destination(self):
        original=['ssh','-o','StrictHostKeyChecking=yes','-o','ForwardAgent=no','-i','private-path','reviewed-destination']
        with patch.object(local.rollout.previous.release.helper.controller,'ssh_args',return_value=original):
            prepared=local.private_ssh_args()
        self.assertEqual(prepared[-1],original[-1])
        self.assertEqual(prepared[:-5],original[:-1])
        self.assertIn('ServerAliveInterval=15',prepared);self.assertIn('ServerAliveCountMax=2',prepared)
        self.assertNotIn('StrictHostKeyChecking=no',prepared)
        self.assertNotIn('ConnectionAttempts=2',prepared)

    def prior(self,folder):
        (folder/'session-result.json').write_text(json.dumps({'exit_code':255}))
        (folder/'preflight-result.json').write_text(json.dumps({'status':'complete','result':{'window_started':False,'provider_reads':0}}))

    def test_disconnected_unarmed_preflight_retains_original_evidence(self):
        with tempfile.TemporaryDirectory() as directory:
            folder=Path(directory);self.prior(folder)
            before={p.name:p.read_bytes() for p in folder.iterdir()}
            local.validate_unarmed_previous(folder)
            self.assertEqual(before,{p.name:p.read_bytes() for p in folder.iterdir()})

    def test_preparation_or_queued_command_prevents_local_continuation(self):
        for name in ['prepare-result.json','active-review.json','relay-once.json','creation-capsule.json','1.command.json','2.processing']:
            with tempfile.TemporaryDirectory() as directory:
                folder=Path(directory);self.prior(folder);(folder/name).write_text('{}')
                with self.assertRaises(AssertionError):local.validate_unarmed_previous(folder)


if __name__=='__main__':unittest.main(verbosity=2)
