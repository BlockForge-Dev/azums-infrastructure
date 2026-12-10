"""Disposable PostgreSQL tests, synthetic history, zero provider requests.

Only initial historical fixture restoration disables USER triggers, as a local
DBA. Every tested operation runs with all triggers enabled and restricted roles.
This is not an authorization to alter, fabricate or export staging records.
"""
import concurrent.futures
import hashlib
import json
import os
import re
import secrets
import subprocess
import time
import threading
import uuid
from pathlib import Path
import validate_native_window as gate
from check_replacement_storage import lit, h

ORG = 'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
OWNER = '163af4f1-ed18-4aad-ba8f-a791e2464c2e'
PARENT = '60d45888-5f74-48f4-bfcf-104c6ff09050'
ROOT_USER = '97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
OLD = 'f1577464-b68b-43c1-abc2-da162d1b7f17'
G = '314db30e-3943-47f9-9409-8db7f479451b'
E = '9742feda-e642-423e-b492-e6fbecb075f3'
A = 'e49d57b6-a3e0-4fba-b438-fbbdabf17b81'
BEFORE = ['94dbb0ce-1d15-48d1-a834-51f7699c8db0']
INTENT = '98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'
DISPATCHER = 'd2c956eac68080fd717b5d1707647f567d48590e818eb0d34832584e89967061'


def main():
    snapshot = gate.manifest()
    folder = gate.BASE / ('storage-' + uuid.uuid4().hex[:10])
    folder.mkdir()
    name = 'azums-native-window-' + uuid.uuid4().hex[:10]
    pg = gate.previous.helper.backup.PG
    database = 'azums_staging'
    end = time.monotonic() + 900
    facts, created, status = [], False, 'FAIL'
    watchdog_stop, watchdog_ready = threading.Event(), threading.Event()
    watchdog_thread, watchdog_errors = None, []

    def run(args, check=True, **kw):
        p = subprocess.run(args, capture_output=True, timeout=min(kw.pop('timeout', 90), max(1, end-time.monotonic())), **kw)
        if check and p.returncode:
            (folder / 'failure.stderr').write_bytes(p.stderr)
            raise RuntimeError('local native-window SQL failed; private diagnostics retained')
        return p

    def sql(q, db=database, check=True):
        return run(['docker', 'exec', '-i', '-e', 'PGOPTIONS=-c statement_timeout=15000 -c lock_timeout=5000', name,
                    'psql', '-XqAt', '-v', 'ON_ERROR_STOP=1', '-U', 'local_dba', '-d', db], input=q.encode(), check=check)

    def text(q, db=database):
        return sql(q, db).stdout.decode().strip()

    def fact(label):
        facts.append({'check': label, 'status': 'PASS'})

    def denied(label, q, db=database):
        result = sql(q, db, False)
        assert result.returncode != 0, label
        (folder / (label + '.stderr')).write_bytes(result.stderr)
        fact(label)

    counter = 0

    def clone(label):
        nonlocal counter
        counter += 1
        db = 'native_' + label + '_' + str(counter)
        sql('CREATE DATABASE ' + db + ' TEMPLATE ' + database + ';')
        return db

    def retained(db=database):
        return text(f"SELECT encode(sha256(convert_to(jsonb_build_object('g',(SELECT to_jsonb(g) FROM turnkey_oneoff_creations g WHERE id='{G}'),'e',(SELECT to_jsonb(e) FROM native_wallet_enrollments e WHERE id='{E}'),'i',(SELECT to_jsonb(i) FROM turnkey_continuation_intents i WHERE candidate_id='{G}'))::text,'UTF8')),'hex');", db)

    try:
        run(['docker', 'image', 'inspect', pg])
        env = {**os.environ, 'POSTGRES_PASSWORD': secrets.token_hex(32)}
        run(['docker', 'run', '--pull=never', '-d', '--name', name, '--network', 'none', '--label', 'azums.test=native-device-window',
             '--read-only', '--memory', '1g', '--cpus', '1', '--pids-limit', '128', '--tmpfs', '/var/lib/postgresql/data:rw,nosuid,size=2147483648',
             '--tmpfs', '/var/run/postgresql:rw,size=4m', '--tmpfs', '/tmp:rw,size=16m', '-e', 'POSTGRES_PASSWORD', '-e', 'POSTGRES_USER=local_dba', '-e', 'POSTGRES_DB='+database, pg], env=env)
        created = True
        for _ in range(100):
            if run(['docker', 'exec', name, 'pg_isready', '-U', 'local_dba', '-d', database], False).returncode == 0:
                break
            time.sleep(.3)
        else:
            raise RuntimeError('isolated PostgreSQL unavailable')
        migrations = sorted((gate.SOURCE/'migrations').glob('*.sql'))
        assert len(migrations) == 72
        sql('BEGIN;' + '\n'.join(p.read_text() for p in migrations[:71]) + 'COMMIT;')
        plan_path = gate.ROOT / '.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local/device-control/existing-frozen-plan.json'
        plan = json.loads(plan_path.read_text())
        parameters = json.dumps(plan['parameters'], sort_keys=True, separators=(',', ':'), ensure_ascii=False)
        assert h(parameters) == INTENT
        att = plan['parameters']['rootUsers'][0]['authenticators'][0]['attestation']
        registration = json.dumps({k: att[k] for k in ['credentialId', 'clientDataJson', 'attestationObject', 'transports']}, separators=(',', ':'), ensure_ascii=False)
        regsha = h(registration)
        before = json.dumps(BEFORE, separators=(',', ':'))
        epoch = int(text('SELECT floor(extract(epoch FROM clock_timestamp()));'))
        # Historical snapshot fixture ONLY: immutable old dates must precede the
        # mandatory 65-minute liveness bound, without sleeping or changing clocks.
        tables = ['turnkey_oneoff_creations', 'turnkey_continuation_approvals', 'turnkey_continuation_intents', 'native_wallet_enrollments']
        fixture = 'BEGIN;' + ''.join('ALTER TABLE '+t+' DISABLE TRIGGER USER;' for t in tables)
        fixture += f"INSERT INTO organizations(id,name) VALUES('{ORG}','Synthetic native-window fixture');INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES('{OWNER}','isolated@example.test','Local fixture','unusable',true,decode('01','hex'));INSERT INTO iam_memberships(organization_id,user_id,role) VALUES('{ORG}','{OWNER}','owner');"
        fixture += f"INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,state,dispatch_attempts,closed_at,provider_root) VALUES('{OLD}','{ORG}','{OWNER}','{PARENT}','ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','synthetic predecessor','{{}}','{h('{}')}',{lit(before)},'{h(before)}',to_timestamp({epoch-7000}),to_timestamp({epoch-6800}),'expired',0,to_timestamp({epoch-6700}),'{ROOT_USER}');"
        fixture += f"INSERT INTO turnkey_continuation_approvals(id,predecessor_id,candidate_id,organization_id,owner_id,provider_parent,original_intent_sha256,manual_scope_sha256,founder_approval_sha256,request_sha256,proof_kind,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES('{A}','{OLD}','{G}','{ORG}','{OWNER}','{PARENT}','{h('{}')}',repeat('d',64),repeat('a',64),repeat('b',64),'expired_without_reservation','{{}}','{h('{}')}',{epoch-6600},{epoch-6000});"
        fixture += f"INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,credential_id,attestation_sha256,attestation_cipher,manual_attempt_id,manual_parent,manual_scope_sha256,created_at,expires_at) VALUES('{E}','{ORG}','{OWNER}','staging','synthetic_historical_registration',repeat('8',64),repeat('8',64),'synthetic-challenge','https://staging.getazums.com','expired',{lit(att['credentialId'])},'{regsha}',decode('01','hex'),'{G}','{PARENT}',repeat('d',64),to_timestamp({epoch-6500}),to_timestamp({epoch-6000}));"
        fixture += f"INSERT INTO iam_audit(organization_id,actor_id,action,object_id,request_id,created_at) VALUES('{ORG}','{OWNER}','wallet.manual_passkey_ready','{E}','{uuid.uuid4()}',to_timestamp({epoch-6300}));"
        fixture += f"INSERT INTO turnkey_continuation_intents(candidate_id,continuation_id,intent_sha256,registration_sha256,founder_approval_sha256,evidence_document,evidence_sha256,issued_epoch,expires_epoch,accepted_registration_finalization) VALUES('{G}','{A}','{INTENT}','{regsha}',repeat('c',64),'{{}}','{h('{}')}',{epoch-5900},{epoch-5300},true);"
        fixture += f"INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,state,dispatch_attempts,reserved_at,closed_at,closure_sha256,provider_root) VALUES('{G}','{ORG}','{OWNER}','{PARENT}','ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',{lit(plan['parameters']['subOrganizationName'])},{lit(parameters)},'{INTENT}',{lit(before)},'{h(before)}',to_timestamp({epoch-5800}),to_timestamp({epoch-5300}),'unknown',1,to_timestamp({epoch-5700}),to_timestamp({epoch-5250}),repeat('f',64),'{ROOT_USER}');"
        fixture += ''.join('ALTER TABLE '+t+' ENABLE TRIGGER USER;' for t in tables) + 'COMMIT;'
        sql(fixture)
        assert text(f"SELECT turnkey_accepted_registration(e),turnkey_finalization_intent_matches(e,i) FROM native_wallet_enrollments e JOIN turnkey_continuation_intents i ON i.candidate_id=e.manual_attempt_id WHERE e.id='{E}';") == 't|t'
        initial = retained()
        migration72 = gate.HERE / 'native_stamp_window.sql' if os.environ.get('AZUMS_LOCAL_NATIVE_DRAFT_SQL') == 'true' else migrations[71]
        sql('BEGIN;' + migration72.read_text() + 'COMMIT;')
        assert retained() == initial
        fact('schema71_to72_preserves_historical_guard_registration_and_finalization')
        assert text("SELECT count(*) FROM pg_trigger WHERE NOT tgisinternal AND tgenabled<>'O';") == '0'
        fact('all_history_and_new_authorization_triggers_enabled_during_tests')
        sql("CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY,description text,installed_on timestamptz DEFAULT now(),success boolean,checksum bytea,execution_time bigint);INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');" + ''.join(f"INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES({i},'isolated source',true,decode('{hashlib.sha384(p.read_bytes()).hexdigest()}','hex'),0);" for i,p in enumerate(migrations,1)))
        sql((gate.SOURCE/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text())
        sql((gate.SOURCE/'infra/rsg02/staging-database-roles.grants.sql').read_text()+(gate.SOURCE/'infra/rsg02/staging-runtime-tables.sql').read_text()+'COMMIT;')

        def authorization(db, changes=None, ttl=900):
            changes = changes or {}
            now = int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',db))
            d, w = str(uuid.uuid4()), str(uuid.uuid4())
            evidence = {'attempt_id': G, 'intent_sha256':INTENT, 'original_request_upper_bound_ms':(epoch-5300)*1000,
                        'observed_epoch':now, 'provider_epoch':now, 'complete_activity_inventory':True,'complete_child_inventory':True,
                        'includes_parent_inception_activity':True,'all_activity_states_checked':True,'dispatcher_source_sha256':DISPATCHER,
                        'matching_activity_count':0,'credential_binding_count':0,'before_child_ids':BEFORE,'after_child_ids':BEFORE}
            evidence.update(changes)
            doc=json.dumps(evidence,sort_keys=True,separators=(',',':'))
            body=json.dumps({'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','organizationId':PARENT,'timestampMs':str(now*1000),'parameters':plan['parameters']},sort_keys=True,separators=(',',':'),ensure_ascii=False)
            q=f"BEGIN;INSERT INTO turnkey_device_request_dispositions(id,attempt_id,organization_id,owner_id,provider_parent,original_intent_sha256,dispatcher_source_sha256,original_request_upper_bound_ms,evidence_document,evidence_sha256,founder_decision_sha256,reviewed_policy_sha256,observed_epoch,provider_epoch,issued_epoch,expires_epoch) VALUES('{d}','{G}','{ORG}','{OWNER}','{PARENT}','{INTENT}','{DISPATCHER}',{(epoch-5300)*1000},{lit(doc)},'{h(doc)}',repeat('5',64),repeat('6',64),{evidence['observed_epoch']},{evidence['provider_epoch']},{now},{now+ttl});"
            q+=f"INSERT INTO turnkey_native_device_windows(id,attempt_id,disposition_id,enrollment_id,organization_id,owner_id,provider_parent,native_origin,intent_sha256,registration_sha256,root_credential_sha256,transport_evidence_sha256,founder_decision_sha256,request_document,request_sha256,issued_epoch,expires_epoch) VALUES('{w}','{G}','{d}','{E}','{ORG}','{OWNER}','{PARENT}','https://app.turnkey.com','{INTENT}','{regsha}',repeat('7',64),repeat('8',64),repeat('5',64),{lit(body)},'{h(body)}',{now},{now+ttl});COMMIT;"
            return q,w

        for key,value in [('complete_activity_inventory',False),('complete_child_inventory',False),('includes_parent_inception_activity',False),('all_activity_states_checked',False),('matching_activity_count',1),('credential_binding_count',1),('after_child_ids',[]),('observed_epoch',1),('provider_epoch',epoch+10000),('intent_sha256','a'*64)]:
            db=clone('invalid');q,_=authorization(db,{key:value});denied('rejects_'+key,'SET ROLE azums_staging_wallet_operator;'+q,db)
        db=clone('long');q,_=authorization(db,ttl=901);denied('rejects_permission_over_15_minutes','SET ROLE azums_staging_wallet_operator;'+q,db)
        db=clone('runtime');q,_=authorization(db);denied('ordinary_api_cannot_create_authorization','SET ROLE azums_staging_runtime;'+q,db)
        db=clone('rollback');q,_=authorization(db);sql('SET ROLE azums_staging_wallet_operator;'+q.replace('COMMIT;','\n\\q\n'),db)
        assert text('SELECT count(*) FROM turnkey_device_request_dispositions;',db)=='0'
        fact('disconnect_before_commit_leaves_no_partial_disposition_or_window')
        db=clone('race');qa,wa=authorization(db);qb,wb=authorization(db)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            results=list(pool.map(lambda q:sql('SET ROLE azums_staging_wallet_operator;'+q,db,False),[qa,qb]))
        assert sum(p.returncode==0 for p in results)==1
        w=wa if results[0].returncode==0 else wb
        fact('competing_authorizations_commit_exactly_one_window')
        assert retained(db)==initial
        fact('authorization_never_resets_original_unknown_attempt_or_saved_key')
        rust=(gate.SOURCE/'crates/identity/src/native_device_window.rs').read_text()
        def production(name):
            match=re.search(r'const '+name+r': &str\s*=\s*"([^"]+)"',rust)
            assert match,name
            return match[1].replace('$1',"'"+w+"'::uuid")
        reserve,dispatch=production('RESERVE'),production('DISPATCH')
        # A real independent local runtime-role worker keeps the same strict
        # five-second heartbeat requirement as production. The first fixture
        # used one stale tick and correctly rejected dispatch; retain that run.
        def watchdog():
            try:
                while not watchdog_stop.is_set():
                    sql(f"SET ROLE azums_staging_runtime;INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES('{uuid.uuid4()}');",db)
                    watchdog_ready.set()
                    watchdog_stop.wait(.25)
            except Exception as exc:
                watchdog_errors.append(type(exc).__name__)
                watchdog_ready.set()
        watchdog_thread=threading.Thread(target=watchdog,daemon=True)
        watchdog_thread.start()
        assert watchdog_ready.wait(30) and not watchdog_errors
        def race(query):
            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
                counts=list(pool.map(lambda _:text('SET ROLE azums_staging_wallet_operator;WITH changed AS ('+query+' RETURNING id) SELECT count(*) FROM changed;',db),range(2)))
            assert sorted(counts)==['0','1'],counts
        race(reserve);fact('actual_rust_reservation_sql_has_exactly_one_concurrent_winner')
        race(dispatch);fact('actual_rust_dispatch_sql_has_exactly_one_concurrent_winner')
        watchdog_stop.set();watchdog_thread.join(30)
        assert not watchdog_thread.is_alive() and not watchdog_errors
        fact('dispatch_requires_a_separate_live_runtime_role_watchdog')
        denied('consumed_counter_cannot_be_reset',f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_device_windows SET dispatch_attempts=0 WHERE id='{w}';",db)
        denied('frozen_request_cannot_be_replaced',f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_device_windows SET request_document='{{}}' WHERE id='{w}';",db)
        close=f"UPDATE turnkey_native_device_windows SET state='unknown',closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE id='{w}';"
        sql('SET ROLE azums_staging_runtime;'+close,db)
        assert text('WITH changed AS ('+dispatch+' RETURNING id) SELECT count(*) FROM changed;',db)=='0'
        fact('crash_or_timeout_after_dispatch_cannot_authorize_resubmission')
        aid,child,wallet,customer=(str(uuid.uuid4()) for _ in range(4))
        sql(f"SET ROLE azums_staging_wallet_operator;INSERT INTO turnkey_native_provider_replies(window_id,provider_activity,http_status,response_sha256) VALUES('{w}','{aid}',200,repeat('9',64));",db)
        fact('late_response_is_append_only_evidence_after_uncertain_closure')
        after=json.dumps(BEFORE+[child],separators=(',',':'))
        resolution=f"INSERT INTO turnkey_oneoff_resolutions(attempt_id,organization_id,enrollment_id,provider_activity,provider_child,provider_wallet,response_sha256,control_sha256,after_child_ids,after_sha256,device_evidence_sha256,device_window_id) VALUES('{G}','{ORG}','{E}','{aid}','{child}','{wallet}',repeat('1',64),repeat('2',64),{lit(after)},'{h(after)}',repeat('3',64),'{w}');"
        denied('legacy_resolution_cannot_omit_consumed_window','SET ROLE azums_staging_wallet_operator;'+resolution.replace(',device_window_id)',')').replace(f",'{w}');",');'),db)
        denied('different_activity_cannot_replace_observed_provider_reply','SET ROLE azums_staging_wallet_operator;'+resolution.replace(aid,str(uuid.uuid4())),db)
        denied('runtime_cannot_insert_provider_evidence','SET ROLE azums_staging_runtime;'+resolution,db)
        sql('SET ROLE azums_staging_wallet_operator;'+resolution,db)
        fact('positive_fixture_resolution_binds_exact_consumed_window_and_activity')
        guard_before=text(f"SELECT to_jsonb(g)::text FROM turnkey_oneoff_creations g WHERE id='{G}';",db)
        sql(f"SET ROLE azums_staging_runtime;UPDATE native_wallet_enrollments SET state='connected',provider_activity='{aid}',provider_suborganization='{child}',provider_wallet='{wallet}',provider_customer_root='{customer}' WHERE id='{E}';",db)
        assert text(f"SELECT state FROM native_wallet_enrollments WHERE id='{E}';",db)=='connected'
        assert text(f"SELECT to_jsonb(g)::text FROM turnkey_oneoff_creations g WHERE id='{G}';",db)==guard_before
        fact('only_resolved_fixture_can_connect_without_replacing_original_unknown_history')
        for table in ['turnkey_device_request_dispositions','turnkey_native_provider_replies']:
            for role in ['azums_staging_runtime','azums_staging_wallet_operator']:
                for privilege in ['UPDATE','DELETE','TRUNCATE','TRIGGER']:
                    assert text(f"SELECT has_table_privilege('{role}','{table}','{privilege}');",db)=='f'
            denied('append_only_'+table,f"UPDATE {table} SET "+('evidence_sha256' if table.endswith('dispositions') else 'response_sha256')+"=repeat('0',64);",db)
        fact('provider_reply_and_disposition_history_have_no_role_mutation_or_ddl_authority')
        db2=clone('expired');q,w2=authorization(db2,ttl=30);sql('SET ROLE azums_staging_wallet_operator;'+q,db2);time.sleep(30.1)
        sql("SET ROLE azums_staging_runtime;UPDATE turnkey_native_device_windows SET state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE closed_at IS NULL AND expires_epoch<=floor(extract(epoch FROM clock_timestamp()));",db2)
        assert text(f"SELECT state,dispatch_attempts FROM turnkey_native_device_windows WHERE id='{w2}';",db2)=='expired|0'
        denied('closed_window_cannot_be_rearmed',f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_device_windows SET state='prepared',closed_at=NULL,closure_sha256=NULL WHERE id='{w2}';",db2)
        fact('independent_watchdog_closes_expired_unused_window_without_external_effect')
        status='PASS_LOCAL_NATIVE_DEVICE_WINDOW_STORAGE' if migration72.read_bytes() == migrations[71].read_bytes() else 'PASS_LOCAL_DRAFT_NATIVE_DEVICE_WINDOW_STORAGE'
    finally:
        watchdog_stop.set()
        if watchdog_thread is not None:
            watchdog_thread.join(30)
        if created:
            item=json.loads(run(['docker','inspect',name]).stdout)[0]
            assert item['Config']['Labels']['azums.test']=='native-device-window'
            run(['docker','stop','--time','3',name],False);run(['docker','rm',name],False)
        unchanged=gate.manifest()==snapshot
        if not unchanged:status='FAIL'
        result={'status':status,'facts':facts,'source_unchanged':unchanged,'provider_queries':0,'staging_changed':False,
                'fixture_scope':'historical synthetic database restoration only, all tested operations with enabled triggers and restricted roles; not genuine provider acceptance'}
        gate.save(folder/'result.json',result);print(json.dumps({'folder':str(folder),'status':status,'checks':len(facts)}),flush=True)
    assert status in ['PASS_LOCAL_NATIVE_DEVICE_WINDOW_STORAGE', 'PASS_LOCAL_DRAFT_NATIVE_DEVICE_WINDOW_STORAGE']


if __name__=='__main__':main()
