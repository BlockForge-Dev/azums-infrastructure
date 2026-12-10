"""Disposable SQL correctness tests. Synthetic data; no provider/hosted acceptance."""
import concurrent.futures,hashlib,json,os,secrets,subprocess,time,uuid
import validate_registration_reopen as gate
from check_replacement_storage import ORG,OWNER,PARENT,OLD,DEVICE,lit,h

PRIOR='966e19b6-b420-4176-8bb7-eec2c8409635';CANDIDATE='17ef648e-f797-4556-b96f-25e988862b78';ENROLLMENT='c0337663-6346-4a2d-8739-2fe73091302d'
FIRST='9b09c17c-2917-4a42-9f94-0e66b80e374a';UNUSED='ca25da64-0a28-4d4c-91d6-fcd2b32d3670'

def main():
    source_hashes=gate.manifest();source_sha=gate.helper.fingerprint(source_hashes)
    folder=gate.BASE/('storage-'+uuid.uuid4().hex[:10]);folder.mkdir();gate.helper.backup.protect_private(folder)
    name='azums-registration-reopen-'+uuid.uuid4().hex[:10];pg=gate.helper.backup.PG;database='azums_staging';created=False;facts=[];status='FAIL';end=time.monotonic()+900
    def run(args,check=True,**kw):
        p=subprocess.run(args,capture_output=True,timeout=min(kw.pop('timeout',60),max(1,end-time.monotonic())),**kw)
        if check and p.returncode:(folder/'failure.stderr').write_bytes(p.stderr);raise RuntimeError('local registration storage test failed; diagnostics retained privately')
        return p
    def sql(q,db=database,check=True):return run(['docker','exec','-i','-e','PGOPTIONS=-c statement_timeout=15000 -c lock_timeout=5000',name,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U','local_dba','-d',db],input=q.encode(),check=check)
    def text(q,db=database):return sql(q,db).stdout.decode().strip()
    def fact(label):facts.append({'check':label,'status':'PASS'})
    counter=0
    def clone(label):
        nonlocal counter;counter+=1;db='reopen_'+label+'_'+str(counter);sql('CREATE DATABASE '+db+' TEMPLATE '+database+';');return db
    def evidence(db):
        epoch=int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',db))
        return {'predecessor_id':OLD,'provider_parent':PARENT,'original_intent_sha256':h('{}'),'observed_epoch':epoch,'complete_activity_inventory':True,'complete_child_inventory':True,'credential_lookup_empty':True,'before_sha256':h('[]'),'after_sha256':h('[]'),'matching_creation_count':0,'original_dispatch_not_reserved':True,'activity_id':None,'activity_status':'not_submitted','activity_has_no_result':True}
    def approval(db,aid,cid,founder,scope,ttl):
        p=json.dumps(evidence(db),sort_keys=True,separators=(',',':'))
        return f"INSERT INTO turnkey_continuation_approvals(id,predecessor_id,candidate_id,organization_id,owner_id,provider_parent,original_intent_sha256,manual_scope_sha256,founder_approval_sha256,request_sha256,proof_kind,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES('{aid}','{OLD}','{cid}','{ORG}','{OWNER}','{PARENT}','{h('{}')}','{scope}','{founder}',repeat('d',64),'expired_without_reservation',{lit(p)},'{h(p)}',floor(extract(epoch FROM clock_timestamp())),floor(extract(epoch FROM clock_timestamp()))+{ttl});"
    def closure(db,candidate):return {'status':'PASS_ENROLLMENT_SCOPE_REMOVED','candidate_id':candidate,'scope_removed':True,'workers_paused':True,'provider_requests':0,'new_creation_authorized':False,'observed_epoch':int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',db)),'receipt_sha256':'1'*64}
    def request(db,aid,cid,changes=None):
        p=closure(db,CANDIDATE);p.update(changes or {});document=json.dumps(p,sort_keys=True,separators=(',',':'))
        return f"INSERT INTO turnkey_registration_reopens(id,prior_approval_id,prior_candidate_id,prior_enrollment_id,organization_id,replacement_approval_id,replacement_candidate_id,founder_approval_sha256,prior_approval_sha256,prior_enrollment_sha256,original_guard_sha256,closure_document,closure_sha256) SELECT '{uuid.uuid4()}','{PRIOR}','{CANDIDATE}','{ENROLLMENT}','{ORG}','{aid}','{cid}',repeat('f',64),encode(sha256(convert_to(to_jsonb(a)::text,'UTF8')),'hex'),encode(sha256(convert_to(to_jsonb(e)::text,'UTF8')),'hex'),encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex'),{lit(document)},'{h(document)}' FROM turnkey_continuation_approvals a JOIN native_wallet_enrollments e ON e.id='{ENROLLMENT}' JOIN turnkey_oneoff_creations g ON g.id=a.predecessor_id WHERE a.id='{PRIOR}';"
    def transaction(db,changes=None):
        aid,cid=str(uuid.uuid4()),str(uuid.uuid4())
        return 'BEGIN;'+request(db,aid,cid,changes)+approval(db,aid,cid,'f'*64,'d'*64,300)+'COMMIT;'
    def snapshot(db):return text(f"SELECT encode(sha256(convert_to(jsonb_build_object('guard',(SELECT to_jsonb(g) FROM turnkey_oneoff_creations g WHERE id='{OLD}'),'approval',(SELECT to_jsonb(a) FROM turnkey_continuation_approvals a WHERE id='{PRIOR}'),'enrollment',(SELECT to_jsonb(e) FROM native_wallet_enrollments e WHERE id='{ENROLLMENT}'))::text,'UTF8')),'hex');",db)
    def denied(label,q,db):
        assert sql(q,db,False).returncode!=0,label;fact(label)
    try:
        run(['docker','image','inspect',pg]);env={**os.environ,'POSTGRES_PASSWORD':secrets.token_hex(32)}
        run(['docker','run','--pull=never','-d','--name',name,'--network','none','--label','azums.test=unsigned-registration-reopen','--read-only','--memory','1g','--cpus','1','--pids-limit','128','--tmpfs','/var/lib/postgresql/data:rw,nosuid,size=2147483648','--tmpfs','/var/run/postgresql:rw,size=4m','--tmpfs','/tmp:rw,size=16m','-e','POSTGRES_PASSWORD','-e','POSTGRES_USER=local_dba','-e','POSTGRES_DB='+database,pg],env=env);created=True
        for _ in range(100):
            if run(['docker','exec',name,'pg_isready','-U','local_dba','-d',database],False).returncode==0:break
            time.sleep(.3)
        else:raise RuntimeError('local PostgreSQL startup failed')
        migrations=sorted((gate.SOURCE/'migrations').glob('*.sql'));assert len(migrations)==70
        sql('BEGIN;'+'\n'.join(p.read_text() for p in migrations[:68])+'COMMIT;')
        sql(f"INSERT INTO organizations(id,name) VALUES('{ORG}','Isolated reopen QA'); INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES('{OWNER}','isolated@example.test','Local fixture','unusable',true,decode('01','hex'));INSERT INTO iam_memberships(organization_id,user_id,role) VALUES('{ORG}','{OWNER}','owner'); INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,state,dispatch_attempts,closed_at,provider_root) VALUES('{OLD}','{ORG}','{OWNER}','{PARENT}','ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','Isolated original','{{}}','{h('{}')}','[]','{h('[]')}',clock_timestamp()-interval '22 minutes',clock_timestamp()-interval '20 minutes','expired',0,clock_timestamp(),'{DEVICE}');")
        sql(approval(database,FIRST,UNUSED,'a'*64,'b'*64,2));time.sleep(2.1)
        sql('BEGIN;'+migrations[68].read_text()+'COMMIT;')
        p=json.dumps(closure(database,UNUSED),sort_keys=True,separators=(',',':'))
        abandon=f"INSERT INTO turnkey_preparation_abandonments(id,prior_approval_id,prior_candidate_id,organization_id,replacement_approval_id,replacement_candidate_id,founder_approval_sha256,prior_approval_sha256,original_guard_sha256,closure_document,closure_sha256) SELECT '{uuid.uuid4()}','{FIRST}','{UNUSED}','{ORG}','{PRIOR}','{CANDIDATE}',repeat('c',64),encode(sha256(convert_to(to_jsonb(a)::text,'UTF8')),'hex'),encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex'),{lit(p)},'{h(p)}' FROM turnkey_continuation_approvals a JOIN turnkey_oneoff_creations g ON g.id=a.predecessor_id WHERE a.id='{FIRST}';"
        sql('BEGIN;'+abandon+approval(database,PRIOR,CANDIDATE,'c'*64,'c'*64,2)+'COMMIT;')
        sql(f"INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,manual_attempt_id,manual_parent,manual_scope_sha256,expires_at) VALUES('{ENROLLMENT}','{ORG}','{OWNER}','staging','unsigned_previous',repeat('e',64),repeat('e',64),'isolated-expired-challenge','https://staging.getazums.com','expired','{CANDIDATE}','{PARENT}',repeat('c',64),clock_timestamp()-interval '1 minute');")
        time.sleep(2.1);before=snapshot(database);sql('BEGIN;'+migrations[69].read_text()+'COMMIT;')
        assert snapshot(database)==before;fact('migration_preserves_original_guard_approval_and_expired_enrollment')
        assert text(f"SELECT turnkey_unsigned_registration_expired(a,e) FROM turnkey_continuation_approvals a JOIN native_wallet_enrollments e ON e.id='{ENROLLMENT}' WHERE a.id='{PRIOR}';")=='t';fact('exact_expired_unsigned_registration_is_eligible')
        db=clone('race');old=snapshot(db)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:results=list(pool.map(lambda q:sql(q,db,False),[transaction(db),transaction(db)]))
        assert sum(p.returncode==0 for p in results)==1;assert text('SELECT count(*) FROM turnkey_registration_reopens;',db)=='1';assert snapshot(db)==old
        fact('two_competing_reopens_commit_exactly_one_without_old_row_mutation')
        denied('second_restart_or_chain_is_forbidden',transaction(db),db)
        assert text(f"SELECT turnkey_preparation_candidate_usable('{CANDIDATE}');",db)=='f';fact('old_candidate_is_retired_after_restart')
        denied('retired_enrollment_cannot_be_modified',f"UPDATE native_wallet_enrollments SET last_code='late' WHERE id='{ENROLLMENT}';",db)
        for table in ('turnkey_registration_reopens','turnkey_continuation_approvals'):
            denied('retained_'+table+'_update','UPDATE '+table+' SET founder_approval_sha256=repeat(\'0\',64);',db)
            denied('retained_'+table+'_delete','DELETE FROM '+table+';',db)
        for key,value in [('scope_removed',False),('workers_paused',False),('provider_requests',1),('new_creation_authorized',True),('candidate_id',UNUSED),('observed_epoch',1)]:
            db2=clone('bad');denied('invalid_closure_'+key,transaction(db2,{key:value}),db2)
        for changes in [{'credential_id':'accepted'},{'attestation_sha256':'a'*64},{'dispatch_attempts':1},{'state':'awaiting_manual_approval'},{'provider_suborganization':str(uuid.uuid4())},{'manual_parent':str(uuid.uuid4())},{'created_by':str(uuid.uuid4())}]:
            altered=json.dumps(changes)
            result=text(f"SELECT turnkey_unsigned_registration_expired(a,jsonb_populate_record(NULL::native_wallet_enrollments,to_jsonb(e)||{lit(altered)}::jsonb)) FROM turnkey_continuation_approvals a JOIN native_wallet_enrollments e ON e.id='{ENROLLMENT}' WHERE a.id='{PRIOR}';")
            assert result=='f';fact('unsigned_context_rejects_'+next(iter(changes)))
        db=clone('missing');aid,cid=str(uuid.uuid4()),str(uuid.uuid4());denied('restart_without_matching_approval_rolls_back','BEGIN;'+request(db,aid,cid)+'COMMIT;',db)
        assert text('SELECT count(*) FROM turnkey_registration_reopens;',db)=='0';fact('failed_deferred_commit_leaves_no_restart')
        db=clone('crash');aid,cid=str(uuid.uuid4()),str(uuid.uuid4());sql('BEGIN;'+request(db,aid,cid)+'\n\\q\n',db)
        assert text('SELECT count(*) FROM turnkey_registration_reopens;',db)=='0' and snapshot(db)==before;fact('disconnect_before_commit_rolls_back_restart_and_preserves_history')
        journal="CREATE TABLE public._sqlx_migrations(version bigint PRIMARY KEY,description text NOT NULL,installed_on timestamptz NOT NULL DEFAULT now(),success boolean NOT NULL,checksum bytea NOT NULL,execution_time bigint NOT NULL);"
        sql(journal+"INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');"+''.join(f"INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES({i},'isolated source',true,decode('{hashlib.sha384(p.read_bytes()).hexdigest()}','hex'),0);" for i,p in enumerate(migrations,1)))
        sql((gate.SOURCE/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text())
        sql((gate.SOURCE/'infra/rsg02/staging-database-roles.grants.sql').read_text()+(gate.SOURCE/'infra/rsg02/staging-runtime-tables.sql').read_text()+'COMMIT;')
        tx=transaction(database);denied('ordinary_runtime_cannot_authorize_registration_restart','SET ROLE azums_staging_runtime;'+tx,database)
        sql('SET ROLE azums_staging_wallet_operator;'+tx)
        assert snapshot(database)==before;fact('restricted_operator_can_commit_exact_restart_without_history_changes')
        for role in ('azums_staging_runtime','azums_staging_wallet_operator'):
            for privilege in ('UPDATE','DELETE','TRUNCATE','TRIGGER'):
                assert text(f"SELECT has_table_privilege('{role}','turnkey_registration_reopens','{privilege}');")=='f'
        fact('runtime_and_operator_have_no_restart_mutation_or_trigger_authority');status='PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_STORAGE'
    finally:
        if created:
            item=json.loads(run(['docker','inspect',name]).stdout)[0];assert item['Config']['Labels']['azums.test']=='unsigned-registration-reopen'
            run(['docker','stop','--time','3',name],False);run(['docker','rm',name],False)
        unchanged=gate.manifest()==source_hashes
        if not unchanged:status='FAIL'
        result={'status':status,'facts':facts,'source_sha256':source_sha,'source_unchanged':unchanged,
                'migration70_sha256':source_hashes['migrations/0070_unsigned_registration_reopen.sql'],
                'provider_queries':0,'staging_changed':False,'test_data':'synthetic isolated PostgreSQL, not provider acceptance'}
        gate.helper.controller.save(folder/'result.json',result);print(json.dumps({**result,'folder':str(folder)}),flush=True)
    assert status=='PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_STORAGE'

if __name__=='__main__':main()
