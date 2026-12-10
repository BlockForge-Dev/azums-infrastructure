"""Offline failures/transport/authority checks. No real wallet acceptance."""
import copy
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import rollout
import remote
import workflow
import importlib.util
_spec=importlib.util.spec_from_file_location('unused_native_service_spec',rollout.HERE/'service_spec.py')
service_spec=importlib.util.module_from_spec(_spec);_spec.loader.exec_module(service_spec)
import test_native_window_service_spec as fixtures


class Controls(unittest.TestCase):
    def test_service_changes_only_image_and_source(self):
        spec=fixtures.original();api=spec['services']['api'];api['image']=rollout.OLD_IMAGE;api['labels']['com.azums.source-sha256']=rollout.OLD_SOURCE
        before=copy.deepcopy(spec);after=service_spec.prepare(spec,fixtures.IMAGE,rollout.SOURCE)
        after['services']['api']['image']=rollout.OLD_IMAGE;after['services']['api']['labels']['com.azums.source-sha256']=rollout.OLD_SOURCE
        self.assertEqual(after,before);self.assertEqual(spec,before)

    def test_service_rejects_unexpected_baseline_and_authority(self):
        for mutation in ['old_image','operator','writable_secret','payments','new_ports']:
            spec=fixtures.original();api=spec['services']['api'];api['image']=rollout.OLD_IMAGE;api['labels']['com.azums.source-sha256']=rollout.OLD_SOURCE
            if mutation=='old_image':api['image']='sha256:'+'f'*64
            elif mutation=='operator':api['environment']['AZUMS_NATIVE_STAMP_WINDOW_ENABLED']='true'
            elif mutation=='writable_secret':api['volumes'][0]['read_only']=False
            elif mutation=='payments':api['environment']['AZUMS_PAYSTACK_ENABLED']='true'
            else:api['ports']=['8080:8080']
            with self.assertRaises(ValueError):service_spec.prepare(spec,fixtures.IMAGE,rollout.SOURCE)

    def test_transported_service_has_same_validation_and_no_local_import(self):
        namespace={};exec(rollout.service_source(),namespace)
        spec=fixtures.original();spec['services']['api']['image']=rollout.OLD_IMAGE;spec['services']['api']['labels']['com.azums.source-sha256']=rollout.OLD_SOURCE
        self.assertEqual(namespace['prepare'](spec,fixtures.IMAGE,rollout.SOURCE),service_spec.prepare(spec,fixtures.IMAGE,rollout.SOURCE))

    def test_rollout_retains_old_window_and_complete_column_projection(self):
        text=rollout.remote_source()
        self.assertIn("'72|72|0'",text);self.assertIn('version<=72',text)
        self.assertIn("previous/'api72.compose.json'",text);self.assertIn("str(folder/'api73.compose.json')",text)
        self.assertIn("'PASS_APPROVED_SCHEMA72_API_UPGRADE'",text)
        self.assertIn("'e285f262-5e19-464c-a2d4-526b01feec1c' AND state='expired'",text)
        self.assertNotIn("to_jsonb(x)-'device_window_id'",text)
        self.assertIn("current['sequences_sha256']==before['sequences_sha256']",text)

    def test_rollout_has_no_provider_or_financial_activation(self):
        text=rollout.remote_source()
        for forbidden in ['provider-oneoff','CREATE_SUB_ORGANIZATION','api.turnkey.com','native-window-submit']:
            self.assertNotIn(forbidden,text)
        self.assertIn("for service in ('web','presentation')",text)
        self.assertIn("'workers_paused':True",text)

    def test_rollout_keeps_finite_encrypted_backup_and_session_claims(self):
        text=rollout.controller_source()
        for required in ['assert slot <= 3','datetime.timedelta(seconds=1800)','backup.dpapi(key, True)','archive, key, seconds=300)','reserved_once_no_retry']:
            self.assertIn(required,text)
        self.assertNotIn('standing direction',text)
        self.assertIn("proof['migrations_before'] == 72 and proof['migrations_after'] == 73",text)

    def test_old_or_policy_only_decision_cannot_run(self):
        with patch.object(rollout.prior.previous.subprocess,'run',side_effect=AssertionError('No process allowed')):
            for status in ['APPROVED_FULL_ONE_UNFUNDED_WALLET_SEQUENCE','FOUNDER_APPROVED_POLICY_AND_METHOD_ONLY','APPROVED_EXACT_NATIVE72_STAGING_ROLLOUT']:
                with self.assertRaises(ValueError):rollout.validate_decision({'status':status})

    def test_append_review_is_claimed_before_sql_and_not_retried(self):
        with tempfile.TemporaryDirectory() as directory:
            session=object.__new__(remote.Session);session.folder=Path(directory);session.foundation=Path('/opt/azums/reviewed');session.pg='test-image'
            approval={'founder_decision_sha256':'a'*64,'reviewed_policy_sha256':'b'*64,'issued_epoch':10000,'expires_epoch':10900}
            def call(args,seconds,input):
                self.assertTrue((session.folder/'replacement-review-started.json').exists())
                self.assertIn(b'INSERT INTO turnkey_native_unused_preparation_reviews',input)
                self.assertIn('--user',args);self.assertNotIn('azums_staging',args)
                self.assertNotIn('default_transaction_read_only=on',' '.join(args))
                raise TimeoutError('Synthetic lost commit response')
            session.call=call
            with self.assertRaises(TimeoutError):session.append_review(approval)
            with self.assertRaises(ValueError):session.append_review(approval)
            self.assertFalse((session.folder/'replacement-review-result.json').exists())

    def test_review_rejects_unbounded_expiry_or_injectable_digests_before_sql(self):
        with tempfile.TemporaryDirectory() as directory:
            session=object.__new__(remote.Session);session.folder=Path(directory)
            for approval in [dict(founder_decision_sha256="';DELETE",reviewed_policy_sha256='b'*64,issued_epoch=10000,expires_epoch=10900),
                             dict(founder_decision_sha256='a'*64,reviewed_policy_sha256='b'*64,issued_epoch=10000,expires_epoch=10901)]:
                with self.assertRaises(ValueError):session.append_review(approval)
            self.assertEqual(list(session.folder.iterdir()),[])


if __name__=='__main__':unittest.main(verbosity=2)
