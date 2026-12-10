"""Offline enrollment safety checks; no provider, SSH, Docker or browser use."""
import copy,contextlib,io,json,pathlib,sys,tempfile,time,unittest
from unittest.mock import patch
import enrollment_clientfix_spec as spec
import enrollment_clientfix_run as runner
assert runner.HERE.name=='enrollment69_clientfix_v2','isolated corrected runner required'

def base():
    return {'services':{'api':{'image':spec.IMAGE,'user':'10001:10001','read_only':True,
        'labels':{'com.azums.source-sha256':spec.SOURCE},
        'environment':{'AZUMS_ENV':'staging','AZUMS_BROWSER_ORIGIN':'https://staging.getazums.com','AZUMS_NATIVE_WALLETS_ENABLED':'false','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED':'false','AZUMS_PAYSTACK_ENABLED':'false'},
        'volumes':[{'source':'/private/'+k,'target':'/run/secrets/'+k,'read_only':True} for k in ('database_url','identity_key','sandbox_token')],
        'networks':['azums-staging_backend','azums-staging_provider-egress','azums_hosted_ingress']}}}

def closure():return {'status':'PASS_ENROLLMENT_SCOPE_REMOVED','candidate_id':spec.UNUSED,'scope_removed':True,'workers_paused':True,'provider_requests':0,'new_creation_authorized':False,'observed_epoch':1000,'receipt_sha256':'a'*64}

class SpecTests(unittest.TestCase):
    def test_change_retains_keys_networks_and_closed_dispatch(self):
        old=base();result=spec.prepare(old,'/opt/azums/rsg02/staging-wallet-activation/enrollment_'+spec.CANDIDATE+'/manual-scope.json')
        self.assertEqual(old,base());s=result['services']['api'];self.assertEqual(s['networks'],old['services']['api']['networks'])
        self.assertEqual(s['volumes'][:3],old['services']['api']['volumes'])
        self.assertEqual(s['environment']['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED'],'false')
        self.assertEqual(s['environment']['AZUMS_PAYSTACK_ENABLED'],'false');self.assertEqual(len(s['volumes']),4)
    def test_wrong_image_user_and_flags_are_rejected(self):
        path='/opt/azums/rsg02/staging-wallet-activation/enrollment_'+spec.CANDIDATE+'/manual-scope.json'
        for field,value in [('image','wrong'),('user','0'),('read_only',False)]:
            with self.subTest(field=field):
                b=base();b['services']['api'][field]=value
                with self.assertRaises(AssertionError):spec.prepare(b,path)
        for key in ('AZUMS_NATIVE_WALLETS_ENABLED','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED','AZUMS_PAYSTACK_ENABLED'):
            b=base();b['services']['api']['environment'][key]='true'
            with self.assertRaises(AssertionError):spec.prepare(b,path)
    def test_foreign_scope_path_rejected(self):
        for p in ['/tmp/manual-scope.json','/opt/azums/rsg02/staging-wallet-activation/enrollment_'+spec.UNUSED+'/manual-scope.json']:
            with self.assertRaises(AssertionError):spec.prepare(base(),p)
    def test_stale_or_uncertain_closure_rejected(self):
        for key,value in [('observed_epoch',939),('observed_epoch',1001),('provider_requests',1),('new_creation_authorized',True),('scope_removed',False),('candidate_id',spec.OLD)]:
            with self.subTest(key=key,value=value):
                c=closure();c[key]=value
                with self.assertRaises(AssertionError):spec.replacement(spec.scope(1000,1890),c,'b'*64)
    def test_replacement_exact_and_bounded(self):
        v=spec.replacement(spec.scope(1000,1890),closure(),'b'*64)
        self.assertEqual(v['prior_approval_id'],spec.PRIOR);self.assertEqual(v['approval']['candidate_id'],spec.CANDIDATE)
        for end in (1000,1600,1901):
            with self.assertRaises(AssertionError):spec.scope(1000,end)

class RunnerTests(unittest.TestCase):
    def test_runtime_client_uses_exact_file_owner_without_extra_capabilities(self):
        ns={'__name__':'offline_only'};exec(compile(runner.remote_program(),'offline_prepared','exec'),ns)
        calls=[];expected={'current_user':'azums_staging_runtime','session_user':'azums_staging_runtime','schema_version':69,'superuser':False,'operator_writes':False,'observed_epoch':1000}
        ns['inspect']=lambda name:{'Image':'pinned-local-postgres'}
        def read(args,*a,**kw):calls.append(args);return json.dumps(expected).encode()
        ns['run']=read
        self.assertEqual(ns['runtime_metadata'](base()['services']['api'],'azums-staging_backend'),expected)
        args=calls[0];self.assertEqual(args[args.index('--user')+1],'10001:10001')
        self.assertEqual(args[args.index('--cap-drop')+1],'ALL')
        self.assertEqual(args[args.index('--network')+1],'azums-staging_backend')
        self.assertIn('type=bind,source=/private/database_url,target=/run/secrets/database_url,readonly',args)
        self.assertNotIn('operator_database_url',' '.join(args))
    def test_prior_preflight_failure_must_be_closed_and_never_dispatched(self):
        ns={'__name__':'offline_only'};exec(compile(runner.remote_program(),'offline_prepared','exec'),ns)
        calls=[];ns['sql']=lambda q:calls.append(q)
        with tempfile.TemporaryDirectory() as tmp:
            ns['BASE']=pathlib.Path(tmp)
            with self.assertRaises(FileNotFoundError):ns['verify_unused']()
            folder=pathlib.Path(tmp)/'enrollment_9402a069-8dda-4b91-991a-a3f910ab6ee0';folder.mkdir()
            (folder/'closed.json').write_text(json.dumps({'status':'PASS_ENROLLMENT_SCOPE_REMOVED'}))
            (folder/'authorization.json').write_text('{}')
            with self.assertRaises(AssertionError):ns['verify_unused']()
        self.assertEqual(calls,[])
    def test_two_way_handoff_over_real_local_pipes(self):
        # A local stub consumes the script without executing it; no network access.
        script="import sys,json;sys.stdin.buffer.readline();h=json.loads(sys.stdin.buffer.readline());print(json.dumps({'status':'NEED_FRESH_BROWSER_PROOF'}),flush=True);p=json.loads(sys.stdin.buffer.readline());assert p=={'offline_proof':True};print(json.dumps({'status':'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN','offline_only':True}),flush=True)"
        with tempfile.TemporaryDirectory() as tmp,patch.object(runner,'RUN',pathlib.Path(tmp)/'run'),patch.object(runner,'browser_proof',return_value={'offline_proof':True}) as proof,patch.object(runner.rollout.gate.approved.f.controller,'ssh_args',return_value=[sys.executable,'-c',script]),contextlib.redirect_stdout(io.StringIO()):
            runner.execute('open',{'approval_reference':'offline-pipe-test','request_sha256':'b'*64})
            self.assertEqual(proof.call_count,2)
            self.assertTrue(json.loads((runner.RUN/'open-result.json').read_text())['offline_only'])
            self.assertEqual(len(list(runner.RUN.glob('ssh-*-reserved.json'))),1)
    def test_remote_hold_survives_transport_result_handling(self):
        script="import sys,json;sys.stdin.buffer.readline();sys.stdin.buffer.readline();print(json.dumps({'status':'HELD_NO_RETRY','phase':'provider_response_uncertain'}),flush=True);sys.exit(1)"
        with tempfile.TemporaryDirectory() as tmp,patch.object(runner,'RUN',pathlib.Path(tmp)/'run'),patch.object(runner,'browser_proof',return_value={'offline_proof':True}),patch.object(runner.rollout.gate.approved.f.controller,'ssh_args',return_value=[sys.executable,'-c',script]),contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(AssertionError):runner.execute('open',{'approval_reference':'offline-held-test','request_sha256':'b'*64})
            result=json.loads((runner.RUN/'open-result.json').read_text())
            self.assertEqual(result['status'],'HELD_NO_RETRY');self.assertEqual(result['remote_observation']['phase'],'provider_response_uncertain')
            self.assertEqual(len(list(runner.RUN.glob('ssh-*-reserved.json'))),1)
    def test_default_inert_without_approval(self):
        with patch.object(runner,'verify',side_effect=AssertionError('must not read approval')),contextlib.redirect_stdout(io.StringIO()) as out:runner.main()
        self.assertFalse(json.loads(out.getvalue())['wallet_creation_authorized'])
    def test_missing_approval_holds(self):
        with tempfile.TemporaryDirectory() as tmp,patch.object(runner,'AUTH',pathlib.Path(tmp)/'missing'):
            with self.assertRaises(FileNotFoundError):runner.verify()
    def test_uncertain_operator_dispatch_is_not_repeated(self):
        ns={'__name__':'offline_only'};exec(compile(runner.remote_program(),'offline_prepared','exec'),ns)
        dispatch=[]
        def uncertain(args,*a,**kw):dispatch.append(args);raise TimeoutError('simulated uncertain provider observation')
        ns['run']=uncertain
        with self.assertRaises(TimeoutError):ns['operator']({},pathlib.Path('/unused'),[],{},['continuation-replace-preparation','/public/request'])
        self.assertEqual(len(dispatch),1)
        self.assertNotIn('submit',dispatch[0]);self.assertNotIn('reserve',dispatch[0])
        self.assertIsNotNone(ns['private_operator'])
    def test_database_and_identity_sources_cannot_change_during_enrollment(self):
        ns={'__name__':'offline_only'};exec(compile(runner.remote_program(),'offline_prepared','exec'),ns)
        b=base();s=b['services']['api']
        current={'Image':spec.IMAGE,'State':{'Running':True},'Mounts':[{'Source':m['source'],'Destination':m['target'],'RW':False} for m in s['volumes']],
            'Config':{'Env':[k+'='+v for k,v in s['environment'].items()]}}
        ns['boundary'](b,current)
        current['Mounts'][0]['Source']='/wrong/database'
        with self.assertRaises(AssertionError):ns['boundary'](b,current)
        current['Mounts'][0]['Source']=s['volumes'][0]['source'];current['Config']['Env'].append('AZUMS_PAYSTACK_ENABLED=true')
        with self.assertRaises(AssertionError):ns['boundary'](b,current)
    def test_reservation_expiry_cap_and_no_duplicate_action(self):
        with tempfile.TemporaryDirectory() as tmp,patch.object(runner,'RUN',pathlib.Path(tmp)):
            folder=pathlib.Path(tmp);(folder/'execution.json').write_text(json.dumps({'deadline_epoch':int(time.time())+60}))
            runner.reserve('open',{'approval_reference':'offline-test'})
            with self.assertRaises(FileExistsError):runner.reserve('open',{'approval_reference':'offline-test'})
            # The failed duplicate consumes its reserved slot rather than resetting it.
            runner.reserve('close',{'approval_reference':'offline-test'})
            with self.assertRaises(AssertionError):runner.reserve('freeze',{'approval_reference':'offline-test'})
        with tempfile.TemporaryDirectory() as tmp,patch.object(runner,'RUN',pathlib.Path(tmp)):
            (pathlib.Path(tmp)/'execution.json').write_text(json.dumps({'deadline_epoch':int(time.time())-1}))
            with self.assertRaises(AssertionError):runner.reserve('open',{'approval_reference':'offline-test'})

class PreflightDispatchTests(unittest.TestCase):
    def exercise(self,mode):
        ns={'__name__':'offline_only'};exec(compile(runner.remote_program(),'offline_prepared','exec'),ns)
        calls=[];now=int(time.time());b=base()
        current={'Config':{'Labels':{'com.docker.compose.project':'azums-staging','com.docker.compose.service':'api'}},'State':{'Running':True},'NetworkSettings':{'Networks':{'azums-staging_backend':{'NetworkID':'internal-id'}}}}
        pg=copy.deepcopy(current);pg['Config']['Labels']['com.docker.compose.service']='postgres'
        network={'Name':'azums-staging_backend','Internal':True,'Scope':'local','Id':'internal-id','Labels':{'com.docker.compose.project':'azums-staging'}}
        browser={'owner_id':spec.OWNER,'organization_id':spec.ORG,'founder_authenticated':True,'mfa_verified':True,'workspace_member':True,'browser_pid':123,'observed_epoch':now}
        foreground={'foreground_matches_controlled_chrome':True,'controlled_browser_pid':123,'observed_epoch':now}
        runtime={'current_user':'azums_staging_runtime','session_user':'azums_staging_runtime','schema_version':69,'superuser':False,'operator_writes':False,'observed_epoch':now}
        if mode=='foreign':browser['owner_id']='foreign'
        if mode=='stale':foreground['observed_epoch']=now-30
        if mode=='role':runtime['operator_writes']=True
        if mode=='network':network['Internal']=False
        ns['paused']=lambda:calls.append('paused');ns['ready']=lambda *a:current
        ns['verify_unused']=lambda:calls.append('unused');ns['save']=lambda name,value:calls.append(name)
        def mark(name):ns['phase']=name;calls.append(name)
        ns['mark']=mark
        ns['inspect']=lambda name:pg if 'postgres' in name else {'State':{'Running':True},'Mounts':[1,2,3]}
        ns['run']=lambda *a,**kw:json.dumps([network]).encode();ns['sql']=lambda q:'t' if 'EXISTS' in q else 'a'*64
        ns['runtime_metadata']=lambda *a:runtime;ns['fresh_browser_handoff']=lambda:{'browser':browser,'foreground':foreground}
        def watchdog(*a):
            calls.append('watchdog');ns['watcher']='offline-owned-watchdog';return now+900
        ns['start_watchdog']=watchdog
        with tempfile.TemporaryDirectory() as tmp:
            root=pathlib.Path(tmp);ns['BASE']=root;release=root/spec.ROLLOUT;release.mkdir()
            (release/'completed.json').write_text(json.dumps({'status':'PASS_APPROVED_SCHEMA69_API_UPGRADE'}));(release/'api69.compose.json').write_text(json.dumps(b))
            # Path shaping is checked separately; this test exercises dispatch ordering.
            ns['prepare']=lambda old,path:old
            header={'action':'open','candidate_id':spec.CANDIDATE,'rollout_operation':release.name,'foundation_operation':'foundation_continuation_9d4e66ebd0cd','founder_approval_sha256':'b'*64}
            ns['sys']=type('Input',(),{'stdin':type('Stream',(),{'buffer':io.BytesIO(json.dumps(header).encode()+b'\n')})()})()
            with self.assertRaises(ValueError):ns['main']()
        self.assertNotIn('replacement_observation_dispatched_once',calls);self.assertNotIn('manual_api_replacement_once',calls)
        return calls
    def test_foreign_customer_cannot_consume_replacement(self):self.exercise('foreign')
    def test_stale_focus_cannot_consume_replacement(self):self.exercise('stale')
    def test_runtime_operator_access_cannot_consume_replacement(self):self.exercise('role')
    def test_bad_network_stops_before_watchdog(self):self.assertNotIn('watchdog',self.exercise('network'))

if __name__=='__main__':unittest.main()
