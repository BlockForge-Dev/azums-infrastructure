"""Additional synthetic bounded-session SQL acceptance, never hosted."""
EXTRA=r'''
        session_fixture='session_fixture_'+uuid.uuid4().hex[:8]
        sql('CREATE DATABASE '+session_fixture+' TEMPLATE '+target+';')
        sql("SET ROLE azums_staging_runtime;UPDATE turnkey_native_device_windows SET state='expired',closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE id='f304f991-ba19-400b-85e6-334f6a06808c' AND state='prepared' AND dispatch_attempts=0;",session_fixture)
        assert text("SELECT count(*) FROM turnkey_native_device_windows WHERE state='expired' AND dispatch_attempts=0 AND closed_at IS NOT NULL;",session_fixture)=='2'
        historical=text("SELECT encode(sha256(convert_to(jsonb_agg(to_jsonb(w) ORDER BY id)::text,'UTF8')),'hex') FROM turnkey_native_device_windows w;",session_fixture)
        SID='6416ea67-ff13-48ab-891a-5c67a8607c7e'
        def session_clone(label):
            name='setup_'+label+'_'+uuid.uuid4().hex[:8];sql('CREATE DATABASE '+name+' TEMPLATE '+session_fixture+';');return name
        def session_sql(db,maximum=2,ttl=1800):
            stamp=int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',db))
            return f"INSERT INTO turnkey_native_setup_sessions(id,attempt_id,founder_decision_sha256,reviewed_policy_sha256,maximum_preparations,issued_epoch,expires_epoch) VALUES('{SID}','{G}',repeat('b',64),repeat('c',64),{maximum},{stamp},{stamp+ttl});"
        def admit(db,ordinal=1):
            stamp=int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',db));p,w,d=map(str,[uuid.uuid4(),uuid.uuid4(),uuid.uuid4()])
            expiry=min(stamp+900,int(text(f"SELECT expires_epoch FROM turnkey_native_setup_sessions WHERE id='{SID}';",db)))
            q=f"INSERT INTO turnkey_native_setup_preparations(id,session_id,ordinal,window_id,disposition_id,issued_epoch,expires_epoch) VALUES('{p}','{SID}',{ordinal},'{w}','{d}',{stamp},{expiry});"
            return q,{'p':p,'w':w,'d':d,'expiry':expiry}
        def authorize_setup(db,mapping):
            statement,w=authorization(db);d=re.search(r"VALUES\('([0-9a-f-]{36})'",statement)[1]
            statement=statement.replace(d,mapping['d']).replace(w,mapping['w']).replace("repeat('5',64)","repeat('b',64)").replace("repeat('6',64)","repeat('c',64)")
            issued=int(re.search(r'"timestampMs":"([0-9]{13})"',statement)[1])//1000
            return statement.replace(','+str(issued+900)+');',','+str(mapping['expiry'])+');')
        for label,old_value,new_value in [('old_decision',"repeat('b',64)","repeat('9',64)"),('old_policy',"repeat('c',64)","repeat('a',64)"),('other_guard',G,str(uuid.uuid4()))]:
            db=session_clone(label);denied('setup_session_rejects_'+label,'SET ROLE azums_staging_wallet_operator;'+session_sql(db).replace(old_value,new_value),db)
        db=session_clone('long');denied('setup_session_is_at_most_30_minutes','SET ROLE azums_staging_wallet_operator;'+session_sql(db,ttl=1801),db)
        db=session_clone('quota');denied('setup_session_cannot_authorize_more_than_three_preparations','SET ROLE azums_staging_wallet_operator;'+session_sql(db,maximum=4),db)
        db=session_clone('runtime');denied('runtime_cannot_admit_setup_session','SET ROLE azums_staging_runtime;'+session_sql(db),db)
        db=session_clone('claimed')
        sql("BEGIN;ALTER TABLE turnkey_native_device_windows DISABLE TRIGGER USER;UPDATE turnkey_native_device_windows SET state='unknown',dispatch_attempts=1,reserved_at=clock_timestamp() WHERE id='f304f991-ba19-400b-85e6-334f6a06808c';ALTER TABLE turnkey_native_device_windows ENABLE TRIGGER USER;COMMIT;",db)
        denied('a_previously_reserved_window_blocks_session_activation','SET ROLE azums_staging_wallet_operator;'+session_sql(db),db)
        db=session_clone('race')
        query='SET ROLE azums_staging_wallet_operator;'+session_sql(db)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            results=list(pool.map(lambda _:sql(query,db,False),range(2)))
        assert sum(x.returncode==0 for x in results)==1;fact('competing_setup_sessions_have_one_durable_winner')
        first_q,first=admit(db);second_q,second=admit(db)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            results=list(pool.map(lambda q:sql('SET ROLE azums_staging_wallet_operator;'+q,db,False),[first_q,second_q]))
        assert sum(x.returncode==0 for x in results)==1;fact('competing_preparation_ordinals_have_one_winner')
        first=first if results[0].returncode==0 else second
        denied('runtime_cannot_issue_setup_preparation','SET ROLE azums_staging_runtime;'+admit(db,2)[0],db)
        denied('unresolved_preparation_cannot_be_replaced_early','SET ROLE azums_staging_wallet_operator;'+admit(db,2)[0],db)
        sql('SET ROLE azums_staging_wallet_operator;'+authorize_setup(db,first),db)
        assert text(f"SELECT setup_session_id FROM turnkey_native_device_windows WHERE id='{first['w']}';",db)==SID
        assert text(f"SELECT setup_session_id FROM turnkey_device_request_dispositions WHERE id='{first['d']}';",db)==SID
        fact('ordinary_rust_insert_shape_receives_only_its_reviewed_session_binding')
        denied('an_open_unused_window_cannot_be_replaced','SET ROLE azums_staging_wallet_operator;'+admit(db,2)[0],db)
        sql(f"SET ROLE azums_staging_runtime;UPDATE turnkey_native_device_windows SET state='expired',closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE id='{first['w']}';",db)
        next_q,second=admit(db,2);sql('SET ROLE azums_staging_wallet_operator;'+next_q,db)
        sql('SET ROLE azums_staging_wallet_operator;'+authorize_setup(db,second),db)
        fact('conclusively_closed_zero_dispatch_preparation_can_use_next_bounded_slot')
        denied('session_preparation_quota_is_not_extendable','SET ROLE azums_staging_wallet_operator;'+admit(db,3)[0],db)
        before=text(f"SELECT encode(sha256(convert_to(jsonb_agg(to_jsonb(w) ORDER BY id)::text,'UTF8')),'hex') FROM turnkey_native_device_windows w WHERE id IN('e285f262-5e19-464c-a2d4-526b01feec1c','f304f991-ba19-400b-85e6-334f6a06808c');",db)
        assert before==historical and retained(db)==initial;fact('every_pre_session_row_counter_date_registration_and_unknown_guard_is_preserved')
        denied('setup_session_history_is_append_only',f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_setup_sessions SET expires_epoch=expires_epoch+1 WHERE id='{SID}';",db)
        denied('setup_preparation_history_is_append_only',f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_setup_preparations SET expires_epoch=expires_epoch+1 WHERE id='{second['p']}';",db)
        reserve2=reserve.replace(w,second['w'])
        # Retain the original production reservation expression; only bind its
        # fixture window parameter. Two claimers can never create two attempts.
        sql(f"INSERT INTO turnkey_oneoff_watchdog_ticks(id,observed_at) VALUES('{uuid.uuid4()}',clock_timestamp());",db)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            claims=list(pool.map(lambda _:sql('SET ROLE azums_staging_wallet_operator;'+reserve2+' RETURNING id;',db,False),range(2)))
        assert sum(bool(x.stdout.strip()) for x in claims)==1;fact('one_global_financial_reservation_wins_under_concurrent_setup_claims')
        sql(f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_device_windows SET state='unknown',closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE id='{second['w']}';",db)
        denied('a_consumed_or_uncertain_result_cannot_admit_another_preparation','SET ROLE azums_staging_wallet_operator;'+admit(db,3)[0],db)
        claim_db=session_clone('claim_with_quota_remaining')
        sql('SET ROLE azums_staging_wallet_operator;'+session_sql(claim_db,maximum=3),claim_db)
        claim_q,claim_map=admit(claim_db);sql('SET ROLE azums_staging_wallet_operator;'+claim_q,claim_db)
        sql('SET ROLE azums_staging_wallet_operator;'+authorize_setup(claim_db,claim_map),claim_db)
        sql(f"INSERT INTO turnkey_oneoff_watchdog_ticks(id,observed_at) VALUES('{uuid.uuid4()}',clock_timestamp());",claim_db)
        claim_reserve=reserve.replace(w,claim_map['w'])
        sql('SET ROLE azums_staging_wallet_operator;'+claim_reserve,claim_db)
        sql(f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_device_windows SET state='unknown',closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE id='{claim_map['w']}';",claim_db)
        denied('consumed_claim_blocks_retry_even_with_two_preparation_slots_remaining','SET ROLE azums_staging_wallet_operator;'+admit(claim_db,2)[0],claim_db)
        assert text("SELECT count(*) FROM pg_indexes WHERE indexname='turnkey_native_one_consumed_attempt' AND indexdef LIKE '%UNIQUE%';",db)=='1'
        fact('the_original_global_one_consumed_attempt_index_remains_in_force')
'''
