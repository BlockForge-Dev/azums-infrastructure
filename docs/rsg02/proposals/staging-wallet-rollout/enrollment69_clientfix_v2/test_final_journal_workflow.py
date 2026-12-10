"""Replay real orchestration/file writes with isolated simulated dependencies.

This is not provider, customer-device, financial or hosted acceptance.
"""
import copy,hashlib,io,json,os,pathlib,tempfile,time,types,unittest
import final_clock_control as final
from test_bound_enrollment import base

class JournalWorkflow(unittest.TestCase):
    def test_successful_open_export_cleanup_with_exclusive_real_files(self):
        ns={'__name__':'isolated_simulated_dependencies'};exec(compile(final.remote_source(),'isolated_workflow','exec'),ns)
        writes=[];operators=[];now=int(time.time())
        config=base();common=config['services']['api'];candidate=ns['CANDIDATE']
        network={'Name':'azums-staging_backend','Internal':True,'Scope':'local','Id':'backend-id','Labels':{'com.docker.compose.project':'azums-staging'}}
        def container(service):return {'Image':ns['IMAGE'],'State':{'Running':True},'Config':{'Labels':{'com.docker.compose.project':'azums-staging','com.docker.compose.service':service}},'NetworkSettings':{'Networks':{'azums-staging_backend':{'NetworkID':'backend-id'}}}}
        api=container('api');pg=container('postgres')
        watcher={'Image':ns['IMAGE'],'State':{'Running':True},'Config':{'Labels':{'azums.test':'rsg02-enrollment69-watchdog'}},'Mounts':[1,2,3]}
        def inspect(name):
            if 'postgres' in name:return pg
            if name.endswith('-api-1'):return api
            if 'watchdog' in name:return watcher
            if name.endswith(('-web-1','-presentation-1')):return {'Image':ns['UI'],'State':{'Running':True}}
            return {'State':{'Running':False}}
        def sql(q):
            if 'json_agg(id)' in q:return json.dumps(['00000000-0000-0000-0000-000000000041'])
            if "state||'|'" in q:return 'unknown|1|true'
            if 'encode(sha256' in q:return 'a'*64
            if 'EXISTS' in q or 'turnkey_unused_preparation' in q:return 't'
            if '_sqlx_migrations' in q:return '69'
            if 'count(*)' in q:return '0'
            raise AssertionError('unhandled simulated query')
        def run(args,*a,**kw):
            writes.append(args)
            if args[:3]==['docker','network','inspect']:return json.dumps([network]).encode()
            return b''
        ns.update(inspect=inspect,sql=sql,run=run)
        ns['os']=types.SimpleNamespace(fsync=os.fsync,umask=lambda *a:0,chown=lambda *a:None,chmod=lambda *a:None)
        ns['subprocess']=types.SimpleNamespace(run=lambda *a,**kw:types.SimpleNamespace(returncode=0,stdout=json.dumps([watcher]).encode()))
        ns['ready']=lambda spec,manual=False:api
        ns['runtime_metadata']=lambda *a:{'current_user':'azums_staging_runtime','session_user':'azums_staging_runtime','schema_version':69,'superuser':False,'operator_writes':False,'observed_epoch':int(time.time())}
        def watchdog(*a):ns['watcher']='isolated-watchdog';return int(time.time())+900
        ns['start_watchdog']=watchdog
        def proof():
            epoch=int(time.time());local=epoch-7
            original={'nonce':'b'*64,'candidate_id':candidate,'local_verified_epoch':local,
                'browser':{'owner_id':ns['OWNER'],'organization_id':ns['ORG'],'founder_authenticated':True,'mfa_verified':True,'workspace_member':True,'browser_pid':123,'observed_epoch':local},
                'foreground':{'foreground_matches_controlled_chrome':True,'controlled_browser_pid':123,'observed_epoch':local}}
            result=ns['bind_proof'](original,nonce='b'*64,issued_epoch=epoch,issued_monotonic=0,now_monotonic=1)
            ns['save']('clock-domain-proof.json',{'original_local_proof':original,'bound':result});return result
        ns['fresh_browser_handoff']=proof
        with tempfile.TemporaryDirectory() as tmp:
            root=pathlib.Path(tmp);ns['BASE']=root
            for relative in ('enrollment_9402a069-8dda-4b91-991a-a3f910ab6ee0','enrollment_'+candidate,'enrollment_'+candidate+'/clock-domain-resume'):
                p=root/relative;p.mkdir(parents=True,exist_ok=True);(p/'closed.json').write_text(json.dumps({'status':'PASS_ENROLLMENT_SCOPE_REMOVED'}))
            old_closed=(root/('enrollment_'+candidate)/'closed.json').read_bytes()
            release=root/ns['ROLLOUT'];release.mkdir();(release/'completed.json').write_text(json.dumps({'status':'PASS_APPROVED_SCHEMA69_API_UPGRADE'}));(release/'api69.compose.json').write_text(json.dumps(config))
            foundation=root/'foundation_continuation_9d4e66ebd0cd';foundation.mkdir()
            old={'api':{'Config':{'Env':['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE=/run/secrets/dummy']},'Mounts':[{'Destination':'/run/secrets/dummy','Source':'/isolated/dummy','RW':False}]}}
            (foundation/'containers-before.private.json').write_text(json.dumps(old))
            actual_prepare=ns['prepare']
            def prepare(original,path):
                relative=pathlib.Path(path).relative_to(root).as_posix()
                return actual_prepare(original,'/opt/azums/rsg02/staging-wallet-activation/'+relative)
            ns['prepare']=prepare
            def operator(common,foundation,mounts,environment,command):
                operators.append(command)
                if command[0]=='continuation-replace-preparation':
                    self.assertEqual(environment['AZUMS_UNUSED_PREPARATION_REPLACEMENT_ENABLED'],'true')
                    return {'status':'unused_preparation_replaced_not_armed','candidate_id':candidate}
                self.assertEqual(command[0],'export-intent')
                plan={'id':candidate,'organization_id':ns['ORG'],'owner_id':ns['OWNER'],'provider_parent':ns['PARENT'],'parameters':{'isolated_test_only':True}}
                (ns['folder']/'public-intent/frozen-plan.json').write_text(json.dumps(plan))
                digest=hashlib.sha256(json.dumps(plan['parameters'],sort_keys=True,separators=(',',':')).encode()).hexdigest()
                return {'intent_sha256':digest}
            ns['operator']=operator
            def action(action):
                h={'action':action,'candidate_id':candidate,'founder_approval_sha256':'c'*64,'rollout_operation':ns['ROLLOUT'],'foundation_operation':foundation.name}
                ns['sys']=types.SimpleNamespace(stdin=types.SimpleNamespace(buffer=io.BytesIO(json.dumps(h).encode()+b'\n')))
                return ns['main']()
            opened=action('open');self.assertEqual(opened['status'],'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN')
            scope=json.loads((ns['folder']/'manual-scope.json').read_text());self.assertEqual(scope['attempt_id'],candidate)
            frozen=action('freeze');self.assertEqual(frozen['status'],'PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED')
            closed=action('close');self.assertEqual(closed['status'],'PASS_ENROLLMENT_SCOPE_REMOVED')
            self.assertEqual([op[0] for op in operators],['continuation-replace-preparation','export-intent'])
            self.assertEqual((root/('enrollment_'+candidate)/'closed.json').read_bytes(),old_closed)
            self.assertTrue((ns['folder']/'preflight-observations.json').exists())
            with self.assertRaises(AssertionError):action('open')
    def test_every_literal_journal_name_has_one_writer_per_main_path(self):
        # This specifically guards the duplicated exclusive-write regression.
        source=final.remote_source()
        self.assertEqual(source.count("save('preflight-observations.json'"),1)

if __name__=='__main__':unittest.main()
