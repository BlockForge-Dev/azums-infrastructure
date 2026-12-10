"""No network: finite private operator bounds and cleanup under failure."""
import copy
import json
import subprocess
import unittest
from unittest.mock import patch
import finalization_device_remote as device


class DeviceControls(unittest.TestCase):
    def test_exact_registration_has_a_distinct_bounded_window(self):
        value = device.approval('a'*64, 'b'*64, 1000, 1900)
        self.assertEqual(value['candidate_id'], device.CANDIDATE)
        self.assertEqual(value['intent_sha256'], device.INTENT)
        self.assertTrue(value['accepted_registration_finalization'])

    def test_invalid_window_and_digest_never_mint_authorization(self):
        for issued, expires in [(0, 1), (-1, 2), (1000, 1000), (1000, 1901), (True, 1001)]:
            with self.subTest(issued=issued), self.assertRaises(AssertionError):
                device.approval('a'*64, 'b'*64, issued, expires)
        with self.assertRaises(AssertionError):
            device.approval('not-a-digest', 'b'*64, 1000, 1900)

    def test_functional_status_does_not_export_new_registration_metadata(self):
        value = {'id':device.CANDIDATE, 'intent_sha256':device.INTENT,
                 'continuation':{'accepted_registration_finalization':True, 'registration_sha256':'a'*64}}
        result = device.public_status(copy.deepcopy(value), 'a'*64)
        self.assertTrue(result['accepted_registration_matches_existing_frozen_intent'])
        self.assertNotIn('registration_sha256', result['continuation'])
        with self.assertRaises(AssertionError):
            device.public_status(copy.deepcopy(value), 'b'*64)

    def test_private_operator_rejects_every_unreviewed_command_before_io(self):
        handoff = object.__new__(device.Handoff)
        for step, command in [('prepare',['review-original','unreviewed']),
                              ('reserve',['reserve', device.CANDIDATE, 'c'*64]),
                              ('status',['status','another-case']),
                              ('reconcile',['reconcile', device.CANDIDATE, 'not-an-activity']),
                              ('create',['create'])]:
            with self.subTest(step=step), self.assertRaises(AssertionError):
                handoff.operator(step, command)

    def handoff(self):
        value = object.__new__(device.Handoff)
        value.image = 'sha256:'+'d'*64
        value.common = {'volumes':[], 'environment':{'AZUMS_ENV':'staging'}}
        return value

    def test_timed_out_operator_is_stopped_and_removed_without_retry(self):
        value = self.handoff()
        seen = []
        def call(args, **kwargs):
            seen.append(args)
            if args[:2] == ['docker','inspect']:
                return subprocess.CompletedProcess(args, 0, json.dumps([{'Image':value.image,
                    'Config':{'Labels':{'azums.test':'accepted-key-finalization71'}},
                    'State':{'Running':True}}]).encode(), b'')
            return subprocess.CompletedProcess(args, 0, b'', b'')
        value.run = lambda *a, **kw: (_ for _ in ()).throw(subprocess.TimeoutExpired('synthetic operator', 60))
        with patch.object(device.subprocess, 'run', call), self.assertRaises(subprocess.TimeoutExpired):
            value.container('synthetic-private-operator', ['azums-api','provider-oneoff','status',device.CANDIDATE])
        self.assertEqual([a[:2] for a in seen], [['docker','inspect'],['docker','stop'],['docker','rm']])

    def test_cleanup_never_stops_an_unowned_container(self):
        value = self.handoff()
        seen = []
        value.run = lambda *a, **kw: b'bounded synthetic output'
        def call(args, **kwargs):
            seen.append(args)
            return subprocess.CompletedProcess(args, 0, json.dumps([{'Image':'sha256:'+'f'*64,
                'Config':{'Labels':{'azums.test':'unrelated'}}, 'State':{'Running':True}}]).encode(), b'')
        with patch.object(device.subprocess, 'run', call), self.assertRaises(AssertionError):
            value.container('synthetic-foreign-container', ['no-operation'])
        self.assertEqual([a[:2] for a in seen], [['docker','inspect']])


if __name__ == '__main__':
    unittest.main()
