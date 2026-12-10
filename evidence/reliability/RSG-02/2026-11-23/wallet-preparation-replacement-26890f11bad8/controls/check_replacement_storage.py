"""Fault/concurrency checks against disposable network-disabled PostgreSQL."""
import concurrent.futures, hashlib, json, os, secrets, subprocess, time, uuid
import enrollment_run as approved

ROOT=approved.ROOT; BASE=approved.BASE/'preparation-replacement-local'; SOURCE=BASE/'source'
ORG='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';OWNER='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
PARENT='60d45888-5f74-48f4-bfcf-104c6ff09050';PRIOR='9b09c17c-2917-4a42-9f94-0e66b80e374a'
CANDIDATE='ca25da64-0a28-4d4c-91d6-fcd2b32d3670';OLD='f1577464-b68b-43c1-abc2-da162d1b7f17'
DEVICE='97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
def h(text):return hashlib.sha256(text.encode()).hexdigest()
def lit(text):return "'"+text.replace("'","''")+"'"

def main():
    folder=BASE/('storage-'+uuid.uuid4().hex[:10]);folder.mkdir();approved.f.backup.protect_private(folder)
    name='azums-prep-replacement-'+uuid.uuid4().hex[:10];database='azums_staging'
    pg=approved.f.backup.PG;facts=[];created=False;status='FAIL';end=time.monotonic()+900
    def run(args,check=True,**kwargs):
        result=subprocess.run(args,capture_output=True,timeout=min(kwargs.pop('timeout',90),max(1,end-time.monotonic())),**kwargs)
        if check and result.returncode:
            (folder/'failure.stderr').write_bytes(result.stderr)
            raise RuntimeError('isolated storage check failed; safe diagnostics retained locally')
        return result
    def sql(query,db=database,check=True):
        return run(['docker','exec','-i','-e','PGOPTIONS=-c statement_timeout=15000 -c lock_timeout=5000',name,
            'psql','-XqAt','-v','ON_ERROR_STOP=1','-U','local_dba','-d',db],input=query.encode(),check=check)
    def fact(label):facts.append({'check':label,'status':'PASS'})
    def denied(label,query,db):
        result=sql(query,db,False)
        if result.returncode==0:raise AssertionError('unsafe operation accepted: '+label)
        fact(label)
    clone_count=0
    def clone(label):
        nonlocal clone_count
        clone_count+=1
        db='prep_'+label+'_'+str(clone_count);sql('CREATE DATABASE '+db+' TEMPLATE '+database+';');return db
    def proof(db):
        epoch=int(sql('SELECT floor(extract(epoch FROM clock_timestamp()));',db).stdout)
        return {'predecessor_id':OLD,'provider_parent':PARENT,'original_intent_sha256':h('{}'),
          'observed_epoch':epoch,'complete_activity_inventory':True,'complete_child_inventory':True,
          'credential_lookup_empty':True,'before_sha256':h('[]'),'after_sha256':h('[]'),
          'matching_creation_count':0,'original_dispatch_not_reserved':True,'activity_id':None,
          'activity_status':'not_submitted','activity_has_no_result':True}
    def approval(db,aid,cid,ttl=300,founder='e'*64,scope='c'*64,proof_changes=None):
        evidence=proof(db);evidence.update(proof_changes or {})
        p=json.dumps(evidence,sort_keys=True,separators=(',',':'))
        return f"INSERT INTO turnkey_continuation_approvals(id,predecessor_id,candidate_id,organization_id,owner_id,provider_parent,original_intent_sha256,manual_scope_sha256,founder_approval_sha256,request_sha256,proof_kind,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES('{aid}','{OLD}','{cid}','{ORG}','{OWNER}','{PARENT}','{h('{}')}','{scope}','{founder}',repeat('d',64),'expired_without_reservation',{lit(p)},'{h(p)}',floor(extract(epoch FROM clock_timestamp())),floor(extract(epoch FROM clock_timestamp()))+{ttl});"
    def abandonment(db,aid,cid,**changes):
        p={'status':'PASS_ENROLLMENT_SCOPE_REMOVED','candidate_id':CANDIDATE,'scope_removed':True,
           'workers_paused':True,'provider_requests':0,'new_creation_authorized':False,
           'observed_epoch':int(sql('SELECT floor(extract(epoch FROM clock_timestamp()));',db).stdout),
           'receipt_sha256':'1'*64};p.update(changes)
        document=json.dumps(p,sort_keys=True,separators=(',',':'))
        return f"INSERT INTO turnkey_preparation_abandonments(id,prior_approval_id,prior_candidate_id,organization_id,replacement_approval_id,replacement_candidate_id,founder_approval_sha256,prior_approval_sha256,original_guard_sha256,closure_document,closure_sha256) SELECT '{uuid.uuid4()}','{PRIOR}','{CANDIDATE}','{ORG}','{aid}','{cid}',repeat('e',64),encode(sha256(convert_to(to_jsonb(a)::text,'UTF8')),'hex'),encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex'),{lit(document)},'{h(document)}' FROM turnkey_continuation_approvals a JOIN turnkey_oneoff_creations g ON g.id=a.predecessor_id WHERE a.id='{PRIOR}';"
    def snapshot(db):
        return sql(f"SELECT encode(sha256(convert_to(jsonb_build_object('guard',(SELECT to_jsonb(g) FROM turnkey_oneoff_creations g WHERE id='{OLD}'),'approval',(SELECT to_jsonb(a) FROM turnkey_continuation_approvals a WHERE id='{PRIOR}'))::text,'UTF8')),'hex');",db).stdout.strip()
    def transaction(db,proof_changes=None,**changes):
        aid,cid=str(uuid.uuid4()),str(uuid.uuid4())
        return 'BEGIN;'+abandonment(db,aid,cid,**changes)+approval(db,aid,cid,proof_changes=proof_changes)+'COMMIT;'
    try:
        run(['docker','image','inspect',pg])
        env={**os.environ,'POSTGRES_PASSWORD':secrets.token_hex(32)}
        run(['docker','run','--pull=never','-d','--name',name,'--network','none','--label','azums.test=preparation-replacement',
            '--memory','1g','--cpus','1','--pids-limit','128','--read-only','--tmpfs','/var/lib/postgresql/data:rw,nosuid,size=2147483648',
            '--tmpfs','/var/run/postgresql:rw,size=4m','--tmpfs','/tmp:rw,size=16m','-e','POSTGRES_PASSWORD','-e','POSTGRES_USER=local_dba','-e','POSTGRES_DB='+database,pg],env=env);created=True
        for _ in range(100):
            ready=run(['docker','exec',name,'sh','-c','test "$(cat /proc/1/comm)" = postgres && pg_isready -U local_dba -d azums_staging'],False)
            if ready.returncode==0:break
            time.sleep(.3)
        else:raise RuntimeError('local PostgreSQL startup failed')
        migrations=sorted((SOURCE/'migrations').glob('*.sql'));assert len(migrations)==69
        sql('BEGIN;'+'\n'.join(p.read_text() for p in migrations[:68])+'COMMIT;')
        sql(f"INSERT INTO organizations(id,name) VALUES('{ORG}','Local preparation QA');INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES('{OWNER}','prep@example.test','Local QA','unusable',true,decode('01','hex'));INSERT INTO iam_memberships(organization_id,user_id,role) VALUES('{ORG}','{OWNER}','owner'); INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,state,dispatch_attempts,closed_at,provider_root) VALUES('{OLD}','{ORG}','{OWNER}','{PARENT}','ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','Local original','{{}}','{h('{}')}','[]','{h('[]')}',clock_timestamp()-interval '22 minutes',clock_timestamp()-interval '20 minutes','expired',0,clock_timestamp(),'{DEVICE}');")
        sql(approval(database,PRIOR,CANDIDATE,ttl=1,founder='a'*64,scope='b'*64))
        before=snapshot(database);sql('SELECT pg_sleep(1.2);')
        sql('BEGIN;'+migrations[-1].read_text()+'COMMIT;')
        assert snapshot(database)==before;fact('migration_preserves_original_guard_and_approval_byte_values')
        db=clone('valid');initial=snapshot(db)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as executor:
            results=list(executor.map(lambda query:sql(query,db,False),[transaction(db),transaction(db)]))
        assert sum(p.returncode==0 for p in results)==1
        assert sql('SELECT count(*) FROM turnkey_preparation_abandonments;',db).stdout.strip()==b'1'
        assert sql('SELECT count(*) FROM turnkey_continuation_approvals;',db).stdout.strip()==b'2'
        assert snapshot(db)==initial;fact('two_concurrent_distinct_replacements_admit_exactly_one_without_rewriting_history')
        denied('no_replacement_chain_or_second_replacement',transaction(db),db)
        assert sql(f"SELECT turnkey_continuation_enrollment_allowed('{PRIOR}','{CANDIDATE}','{ORG}','{OWNER}','{PARENT}',repeat('b',64)),turnkey_continuation_dispatch_allowed('{CANDIDATE}');",db).stdout.strip()==b'f|f'
        fact('abandoned_scope_is_denied_for_enrollment_and_dispatch')
        aid,cid=sql('SELECT replacement_approval_id||\'|\'||replacement_candidate_id FROM turnkey_preparation_abandonments;',db).stdout.decode().strip().split('|')
        assert sql(f"SELECT turnkey_continuation_enrollment_allowed('{aid}','{cid}','{ORG}','{OWNER}','{PARENT}',repeat('c',64));",db).stdout.strip()==b't'
        fact('new_bound_scope_is_eligible_without_arming_or_provider_creation')
        for table in ['turnkey_preparation_abandonments','turnkey_continuation_approvals']:
            denied('immutable_'+table,f'DELETE FROM {table};',db)
        for field,value in [('scope_removed',False),('workers_paused',False),('provider_requests',1),('new_creation_authorized',True),('receipt_sha256',''),('observed_epoch',1),('observed_epoch',9999999999)]:
            db=clone('bad_'+field)
            denied('invalid_closure_'+field,transaction(db,**{field:value}),db)
            assert sql('SELECT count(*) FROM turnkey_preparation_abandonments;',db).stdout.strip()==b'0'
        db=clone('rollback');aid,cid=str(uuid.uuid4()),str(uuid.uuid4())
        denied('abandonment_alone_cannot_commit',abandonment(db,aid,cid),db)
        assert sql('SELECT count(*) FROM turnkey_preparation_abandonments;',db).stdout.strip()==b'0'
        denied('replacement_without_abandonment_rejected',approval(db,aid,cid),db)
        denied('stale_provider_evidence_rolls_back_both_records',transaction(db,proof_changes={'observed_epoch':1}),db)
        for label,cut in [('disconnect_after_abandonment',1),('disconnect_after_both_inserts',2)]:
            db=clone(label);aid,cid=str(uuid.uuid4()),str(uuid.uuid4())
            sql('BEGIN;'+abandonment(db,aid,cid)+(approval(db,aid,cid) if cut==2 else ''),db)
            assert sql('SELECT count(*) FROM turnkey_preparation_abandonments;',db).stdout.strip()==b'0'
            assert sql('SELECT count(*) FROM turnkey_continuation_approvals;',db).stdout.strip()==b'1'
            fact(label+'_rolls_back_without_losing_original')
        db=clone('uncertain_effect')
        sql(f"ALTER TABLE turnkey_oneoff_creations DISABLE TRIGGER USER; INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,state,dispatch_attempts,reserved_at,closed_at,provider_root) SELECT '{CANDIDATE}',organization_id,owner_id,provider_parent,activity_type,'Uncertain injected candidate',intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,'unknown',1,armed_at,closed_at,provider_root FROM turnkey_oneoff_creations WHERE id='{OLD}'; ALTER TABLE turnkey_oneoff_creations ENABLE TRIGGER USER;",db)
        denied('unknown_reserved_candidate_blocks_all_replacement',transaction(db),db)
        # Corrupt-state fault injection is permitted ONLY inside this disposable
        # network-disabled database. Production has no trigger bypass path.
        db=clone('used');
        sql(f"ALTER TABLE native_wallet_enrollments DISABLE TRIGGER USER;INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,manual_attempt_id,manual_parent,manual_scope_sha256,expires_at) VALUES(gen_random_uuid(),'{ORG}','{OWNER}','staging','prior-used',repeat('8',64),repeat('9',64),'synthetic','https://staging.getazums.com','expired','{CANDIDATE}','{PARENT}',repeat('b',64),clock_timestamp()-interval '1 minute');ALTER TABLE native_wallet_enrollments ENABLE TRIGGER USER;",db)
        denied('any_old_enrollment_even_expired_blocks_replacement',transaction(db),db)
        db=clone('roles');
        sql("CREATE ROLE prep_runtime NOLOGIN;CREATE ROLE prep_operator NOLOGIN;GRANT USAGE ON SCHEMA public TO prep_runtime,prep_operator;GRANT SELECT ON ALL TABLES IN SCHEMA public TO prep_runtime,prep_operator;GRANT INSERT ON turnkey_preparation_abandonments TO prep_operator;",db)
        for privilege in ['INSERT','UPDATE','DELETE','TRUNCATE','TRIGGER']:
            assert sql(f"SELECT has_table_privilege('prep_runtime','turnkey_preparation_abandonments','{privilege}');",db).stdout.strip()==b'f'
        for privilege in ['UPDATE','DELETE','TRUNCATE','TRIGGER']:
            assert sql(f"SELECT has_table_privilege('prep_operator','turnkey_preparation_abandonments','{privilege}');",db).stdout.strip()==b'f'
        fact('runtime_and_operator_cannot_rewrite_or_truncate_abandonment_history')
        assert snapshot(database)==before
        # Exercise the actual reviewed role scripts, not only default grants.
        journal="CREATE TABLE public._sqlx_migrations(version bigint PRIMARY KEY,description text NOT NULL,installed_on timestamptz NOT NULL DEFAULT now(),success boolean NOT NULL,checksum bytea NOT NULL,execution_time bigint NOT NULL);"
        sql(journal+"INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');"+
            ''.join(f"INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES({i},'isolated source',true,decode('{hashlib.sha384(p.read_bytes()).hexdigest()}','hex'),0);" for i,p in enumerate(migrations,1)))
        sql((SOURCE/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text())
        sql((SOURCE/'infra/rsg02/staging-database-roles.grants.sql').read_text()+(SOURCE/'infra/rsg02/staging-runtime-tables.sql').read_text()+'COMMIT;')
        for role in ['azums_staging_runtime','azums_staging_wallet_operator']:
            for privilege in ['UPDATE','DELETE','TRUNCATE','TRIGGER']:
                assert sql(f"SELECT has_table_privilege('{role}','turnkey_preparation_abandonments','{privilege}');").stdout.strip()==b'f'
        assert sql("SELECT has_table_privilege('azums_staging_runtime','turnkey_preparation_abandonments','INSERT');").stdout.strip()==b'f'
        assert sql("SELECT has_table_privilege('azums_staging_wallet_operator','turnkey_preparation_abandonments','INSERT');").stdout.strip()==b't'
        approved_pair=transaction(database)
        denied('actual_runtime_cannot_write_abandonment_or_replacement','SET ROLE azums_staging_runtime;'+approved_pair,database)
        sql('SET ROLE azums_staging_wallet_operator;'+approved_pair)
        assert snapshot(database)==before
        fact('actual_restricted_operator_atomically_admits_one_without_runtime_authority_leak')
        status='PASS_LOCAL_PREPARATION_REPLACEMENT_STORAGE'
    finally:
        if created:
            inspected=run(['docker','inspect',name],False)
            if inspected.returncode==0:
                obj=json.loads(inspected.stdout)[0];assert obj['Config']['Labels']['azums.test']=='preparation-replacement'
                run(['docker','stop','--time','3',name],False);run(['docker','rm','-v',name],False)
        approved.f.controller.save(folder/'result.json',{'status':status,'facts':facts,'provider_requests':0,
            'network':'none','vps_used':False,'real_customer_data':False,'migration69_sha256':approved.f.sha(SOURCE/'migrations/0069_unused_preparation_replacement.sql')})
        print(json.dumps({'status':status,'folder':str(folder),'checks':len(facts)}),flush=True)

if __name__=='__main__':main()
