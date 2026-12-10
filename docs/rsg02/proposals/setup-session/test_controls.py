"""Offline integration boundaries. No provider, genuine wallet or SSH claim."""
import copy,importlib.util,json,subprocess,sys,tempfile,time,types,unittest
from pathlib import Path
from unittest.mock import patch
import release
import rollout
import local
import remote
import workflow
import test_native_window_service_spec as fixtures

_spec=importlib.util.spec_from_file_location('setup74_service_spec',release.HERE/'service_spec.py')
service=importlib.util.module_from_spec(_spec);_spec.loader.exec_module(service)

class Controls(unittest.TestCase):
    def test_partial_ipc_response_is_read_without_repeating_its_action(self):
        import ipc_read,threading
        with tempfile.TemporaryDirectory() as directory:
            path=Path(directory)/'unique-action.result.json';path.write_text('')
            def finish():
                time.sleep(.05);path.write_text('{"status":')
                time.sleep(.05);path.write_text('{"status":"complete","effect_count":1}')
            thread=threading.Thread(target=finish);thread.start()
            try:self.assertEqual(ipc_read.read_json(path),{'status':'complete','effect_count':1})
            finally:thread.join()

    def test_permanently_invalid_ipc_stays_held_without_effect_retry(self):
        import ipc_read
        with tempfile.TemporaryDirectory() as directory:
            path=Path(directory)/'unique-action.result.json';path.write_text('{"status":')
            with self.assertRaises(json.JSONDecodeError):ipc_read.read_json(path,seconds=.1)
            self.assertEqual([p.name for p in Path(directory).iterdir()],['unique-action.result.json'])

    def test_complete_acceptance_manifest_required_before_any_authority(self):
        import acceptance,hashlib
        folder=release.BASE/('acceptance-proof-'+__import__('uuid').uuid4().hex[:10]);folder.mkdir()
        log=folder/'isolated-fixture.log';log.write_text('Synthetic acceptance-validator fixture only.\n')
        record={'status':'PASS_LOCAL_BOUNDED_SETUP_EXECUTION_CONTROLS_ONLY','tests_run':53,'failures':0,'errors':0,
          'source_sha256':release.approved.f.fingerprint(release.manifest()),
          'actual_cleanup_process':{'status':'PASS_ACTUAL_PRIVATE_CASE_WATCHDOG_SUBPROCESS_AND_EXPIRY'},
          'log':log.relative_to(release.ROOT).as_posix(),'log_sha256':hashlib.sha256(log.read_bytes()).hexdigest()}
        for directory,key in [(release.HERE,'helper_hashes'),(release.OLD_HERE,'inherited_helper_hashes')]:
            record[key]={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in directory.iterdir() if p.is_file()}
        acceptance.validate(record)
        for key,value in [('tests_run',22),('errors',1),('source_sha256','0'*64),('helper_hashes',{}),('inherited_helper_hashes',{})]:
            with self.assertRaises(AssertionError):acceptance.validate({**record,key:value})
        broken=copy.deepcopy(record);broken['helper_hashes']['unmeasured-extra.py']='a'*64
        with self.assertRaises(AssertionError):acceptance.validate(broken)

    def test_actual_local_prepare_builds_only_an_unarmed_bound_card(self):
        folder=release.BASE/('native-create-local-prepare-proof-'+__import__('uuid').uuid4().hex[:10])
        original_read=local.read;original_sha=local.sha
        decision={'status':'APPROVED_EXACT_BOUNDED_WALLET_SETUP_EXECUTION','one_unfunded_creation_limit':1,'funds_authorized':False,'observed_utc':__import__('datetime').datetime.now(__import__('datetime').timezone.utc).isoformat()}
        def read(path):
            if path.name=='bounded-setup-execution-decision.json':return decision
            if path.name=='install-result.json':return {'status':'PASS_APPROVED_SCHEMA74_API_UPGRADE','result':{'image_id':'sha256:'+'f'*64}}
            if path.name=='turnkey-root-public-credentials.json':return {'organization_id':remote.PARENT,'credential_ids':['isolated-root-credential']}
            if path.name=='execution.json':return {'operation':'preparation74_'+'a'*32}
            return original_read(path)
        def sha(path):return 'a'*64 if path.name=='bounded-setup-execution-decision.json' else original_sha(path)
        with patch.object(local,'CASE',folder),patch.object(local,'read',side_effect=read),patch.object(local,'sha',side_effect=sha),patch.object(local.rollout,'validate_decision',return_value=None):
            local.prepare()
        try:
            card=json.loads((folder/'unarmed-card.json').read_text());self.assertTrue(card['activation_pending']);self.assertEqual(card['window_id'],local.W)
            config=json.loads((folder/'server-config.json').read_text());self.assertEqual(config['setup_session_id'],local.SCOPE['session_id']);self.assertEqual(config['preparation_ordinal'],1)
            self.assertTrue((folder/'install-unarmed.js').exists());self.assertFalse((folder/'active-review.json').exists());self.assertFalse((folder/'ssh-reserved.json').exists())
        finally:(folder/'temporary-creation-envelope-key.dpapi').unlink(missing_ok=True)

    def test_actual_frozen_review_activation_loads_correct_clock_module(self):
        folder=release.BASE/('native-create-review-proof-'+__import__('uuid').uuid4().hex[:10]);folder.mkdir()
        old=release.ROOT/'.local/rsg02/20261121T222247Z-5e023960/unused-native-preparation-local/native-create-f304f991-ba19-400b-85e6-334f6a06808c/active-review.json'
        original=json.loads(old.read_text());epoch=int(time.time())-1;body=json.loads(original['body']);body['timestampMs']=str(epoch*1000);raw=json.dumps(body,separators=(',',':'),sort_keys=True)
        (folder/'prepare-result.json').write_text(json.dumps({'result':{'body':raw,'request_sha256':local.hashlib.sha256(raw.encode()).hexdigest(),'issued_epoch':epoch,'expires_epoch':epoch+900}}))
        (folder/'unarmed-card.json').write_text(json.dumps({'attempt_id':remote.G,'nonce':'f'*32}))
        (folder/'server-config.json').write_text(json.dumps({'founder_decision_sha256':'a'*64,'policy_sha256':remote.POLICY,'root_credential_sha256':'b'*64,'transport_evidence_sha256':'c'*64}))
        (folder/'temporary-creation-envelope-key.dpapi').write_bytes(b'isolated-key-not-a-provider-secret')
        try:
            with patch.object(local,'CASE',folder):local.activate_review()
            value=json.loads((folder/'active-review.json').read_text());self.assertEqual(value['window_id'],local.W);self.assertEqual(value['issued_epoch'],epoch);self.assertEqual(value['expires_epoch'],epoch+900)
            self.assertTrue((folder/'clock-alignment.json').exists());self.assertEqual(subprocess.run(['node','--check',str(folder/'arm.js')],capture_output=True,timeout=10).returncode,0)
        finally:(folder/'temporary-creation-envelope-key.dpapi').unlink(missing_ok=True)

    def spec(self):
        spec=fixtures.original();spec['services']['api']['image']=rollout.OLD_IMAGE;spec['services']['api']['labels']['com.azums.source-sha256']=rollout.OLD_SOURCE;return spec

    def test_api_spec_preserves_everything_except_image_and_source(self):
        before=self.spec();snapshot=copy.deepcopy(before);after=service.prepare(before,fixtures.IMAGE,rollout.SOURCE)
        after['services']['api']['image']=rollout.OLD_IMAGE;after['services']['api']['labels']['com.azums.source-sha256']=rollout.OLD_SOURCE
        self.assertEqual(before,snapshot);self.assertEqual(after,snapshot)

    def test_transported_api_spec_executes_without_imports(self):
        ns={};exec(rollout.service_source(),ns)
        self.assertEqual(ns['prepare'](self.spec(),fixtures.IMAGE,rollout.SOURCE),service.prepare(self.spec(),fixtures.IMAGE,rollout.SOURCE))

    def test_old_or_policy_only_approval_cannot_authorize_third_window(self):
        for status in ['APPROVED_EXACT_UNUSED_NATIVE_PREPARATION_EXECUTION','APPROVED_FULL_ONE_UNFUNDED_WALLET_SEQUENCE','FOUNDER_APPROVED_POLICY_AND_METHOD_ONLY']:
            with self.assertRaises(ValueError):rollout.validate_decision({'status':status})

    def test_actual_capsule_module_is_loaded_from_exact_case_root(self):
        self.assertEqual(local.capsule.BASE,local.BASE)
        self.assertEqual(Path(local.capsule.__file__).resolve(),(release.HERE/'native_create_capsule.py').resolve())
        old=(release.OLD_HERE/'native_create_capsule.py').read_text(encoding='utf-8')
        expected=old.replace('/native-stamp-completion-local\'','/setup-session-local\'')
        self.assertEqual((release.HERE/'native_create_capsule.py').read_text(encoding='utf-8'),expected)

    def test_each_inert_cli_plan_uses_exact_new_module_before_any_action(self):
        for ordinal,transport in [(1,1),(2,1),(3,2)]:
            run=subprocess.run([sys.executable,str(release.HERE/'local.py'),'--preparation',str(ordinal),'--transport-run',str(transport),'scope'],capture_output=True,timeout=15)
            self.assertEqual(run.returncode,0,run.stderr.decode(errors='replace'))
            self.assertEqual(json.loads(run.stdout),{'status':'INERT_NO_EXTERNAL_ACTION'})

    def test_node_device_surface_parses_without_launching_chrome(self):
        self.assertEqual(subprocess.run(['node','--check',str(release.HERE/'provider.cjs')],capture_output=True,timeout=10).returncode,0)

    def test_no_submit_when_financial_reservation_is_uncertain(self):
        sent=[]
        with self.assertRaises(TimeoutError):local.reserve_then_submit(sent.append,lambda:(_ for _ in ()).throw(TimeoutError()),lambda v:None,local.W,b'isolated-input')
        self.assertEqual(sent,[{'action':'reserve'}])

    def test_no_submit_when_reservation_not_acknowledged(self):
        sent=[]
        with self.assertRaises(AssertionError):local.reserve_then_submit(sent.append,lambda:{'action':'reserve','status':'complete','result':{'reserved':False}},lambda v:None,local.W,b'isolated-input')
        self.assertEqual(sent,[{'action':'reserve'}])

    def test_reservation_precedes_the_single_submit_in_production_callback(self):
        sent=[];recorded=[];responses=iter([{'action':'reserve','status':'complete','result':{'reserved':True}}, {'action':'submit','status':'complete','result':{'window_id':local.W,'provider_submissions':1,'wallet_accepted':False}}])
        value=local.reserve_then_submit(sent.append,lambda:next(responses),recorded.append,local.W,b'isolated-input')
        self.assertEqual([v['action'] for v in sent],['reserve','submit']);self.assertEqual(len(recorded),2);self.assertFalse(value['wallet_accepted'])

    def test_invalid_framing_never_enters_reservation_callback(self):
        for window,raw in [('another-window',b'input'),(local.W,b''),(local.W,b'x'*65537)]:
            sent=[]
            with self.assertRaises(AssertionError):local.reserve_then_submit(sent.append,lambda:None,lambda v:None,window,raw)
            self.assertEqual(sent,[])

    def test_session_admission_claim_is_recorded_before_sql_and_never_retried(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory);s.foundation=Path('/opt/azums/reviewed');s.pg='isolated-image'
            s.config={'preparation_ordinal':1,'execution_expires_epoch':13000}
            approval={'issued_epoch':10000,'expires_epoch':10900,'founder_decision_sha256':'a'*64,'reviewed_policy_sha256':'b'*64}
            def call(args,seconds,input):
                self.assertTrue((s.folder/'setup-preparation-started.json').exists())
                self.assertIn(b'INSERT INTO turnkey_native_setup_sessions',input);self.assertIn(b'INSERT INTO turnkey_native_setup_preparations',input)
                self.assertTrue(input.startswith(b'BEGIN;') and input.endswith(b'COMMIT;'))
                self.assertIn('--user',args);raise TimeoutError('isolated unknown commit')
            s.call=call
            with self.assertRaises(TimeoutError):s.append_review(approval)
            with self.assertRaises(ValueError):s.append_review(approval)

    def test_later_preparation_cannot_extend_or_recreate_the_session(self):
        with tempfile.TemporaryDirectory() as directory:
            s=object.__new__(remote.Session);s.folder=Path(directory);s.foundation=Path('/opt/azums/reviewed');s.pg='isolated-image';s.config={'preparation_ordinal':2,'execution_expires_epoch':13000}
            captured=[];s.call=lambda args,seconds,input:captured.append(input)
            s.append_review({'issued_epoch':10100,'expires_epoch':11000,'founder_decision_sha256':'a'*64,'reviewed_policy_sha256':'b'*64})
            self.assertNotIn(b'INSERT INTO turnkey_native_setup_sessions',captured[0]);self.assertNotIn(b'UPDATE ',captured[0]);self.assertIn(b'INSERT INTO turnkey_native_setup_preparations',captured[0])

    def test_new_policy_rejects_wrong_source_and_plan_before_any_io(self):
        config={'source_sha256':'0'*64,'policy_sha256':remote.POLICY,'preparation_ordinal':1,'setup_session_id':remote.SETUP,'execution_expires_epoch':int(time.time())+900}
        with patch.object(remote.subprocess,'run',side_effect=AssertionError('no IO permitted')):
            with self.assertRaises(ValueError):remote.Session(config)
            for value in [0,4,'1',True]:
                with self.assertRaises(ValueError):remote.Session({**config,'preparation_ordinal':value})

    def test_still_authenticated_customer_context_is_reused(self):
        prior=release.ROOT/'.local/rsg02/20261121T222247Z-5e023960/unused-native-preparation-local/customer-workflow'
        def read(path):
            if path.name=='public-state.json':return {'phase':'customer_wallet_open'}
            return {}
        me={'founder_authenticated':True,'mfa_verified':True,'workspace_member':True,'owner_id':remote.OWNER,'organization_id':remote.ORG}
        with tempfile.TemporaryDirectory() as directory,patch.object(workflow.local,'BASE',Path(directory)),patch.object(workflow,'read',side_effect=read),patch.object(workflow.local,'read',return_value={}),patch.object(workflow,'inbox',return_value=me),patch.object(workflow,'child',side_effect=AssertionError('No new browser/profile permitted')):
            self.assertEqual(workflow.ensure_customer(),prior)

    def test_authenticated_browser_survives_an_unused_preparation_failure(self):
        me={'founder_authenticated':True,'mfa_verified':True,'workspace_member':True,'owner_id':remote.OWNER,'organization_id':remote.ORG}
        with tempfile.TemporaryDirectory() as directory:
            base=Path(directory);prior=base/'customer-workflow-1-1';prior.mkdir();(prior/'public-state.json').write_text('{}')
            def read(path):return {'phase':'customer_wallet_open'} if path.parent==prior else {'phase':'browser_closed'}
            with patch.object(workflow.local,'BASE',base),patch.object(workflow,'read',side_effect=read),patch.object(workflow.local,'read',return_value={}),patch.object(workflow,'inbox',return_value=me),patch.object(workflow,'child',side_effect=AssertionError('No new profile or repeated sign-in permitted')):
                self.assertEqual(workflow.ensure_customer(),prior)

    def test_invalid_customer_mfa_does_not_start_wallet_authority(self):
        with patch.object(workflow,'read',return_value={'phase':'customer_wallet_open'}),patch.object(workflow,'inbox',return_value={'founder_authenticated':True,'mfa_verified':False}),patch.object(workflow.time,'monotonic',side_effect=[0,1,1000]),patch.object(workflow.time,'sleep',return_value=None),patch.object(workflow,'child',side_effect=AssertionError('No operator permitted')):
            with self.assertRaises(TimeoutError):workflow.ensure_customer()

    def test_rollout_does_not_contain_provider_or_creation_commands(self):
        source=rollout.remote_source()
        for forbidden in ['api.turnkey.com','CREATE_SUB_ORGANIZATION','provider-oneoff','native-window-submit']:
            self.assertNotIn(forbidden,source)
        self.assertIn("'wallets_created':0",source);self.assertIn("'workers_paused':True",source)

    def test_original_history_and_new_columns_are_projected_explicitly(self):
        source=rollout.remote_source()
        self.assertIn("'73|73|0'",source);self.assertIn('version<=73',source)
        self.assertIn("to_jsonb(x)-'setup_session_id'",source);self.assertIn('$q$,t,t,t,t);',source)
        self.assertIn("previous/'api73.compose.json'",source);self.assertIn("folder/'api74.compose.json'",source)

if __name__=='__main__':unittest.main(verbosity=2)
