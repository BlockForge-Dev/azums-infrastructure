"""Additional synthetic SQL cases; executed inside the isolated old harness."""

EXTRA = r'''
        OW='e285f262-5e19-464c-a2d4-526b01feec1c';OD='fc85b43d-2f09-41c6-81a1-3f32c36a43ca'
        NW='f304f991-ba19-400b-85e6-334f6a06808c';ND='2f9b4852-0156-4c24-b3a0-b773225341e8';REVIEW='49c1060f-197f-4b65-8f83-f47453be49a1'
        fixture_db=clone('unused_native')
        seed,seed_w=authorization(fixture_db)
        seed_d=re.search(r"VALUES\('([0-9a-f-]{36})'",seed)[1]
        sql('SET ROLE azums_staging_wallet_operator;'+seed.replace(seed_d,OD).replace(seed_w,OW),fixture_db)
        old_now=int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',fixture_db))-4000
        historical_evidence={'attempt_id':G,'intent_sha256':INTENT,'original_request_upper_bound_ms':(epoch-15300)*1000,
          'observed_epoch':old_now,'provider_epoch':old_now,'complete_activity_inventory':True,'complete_child_inventory':True,
          'includes_parent_inception_activity':True,'all_activity_states_checked':True,'dispatcher_source_sha256':DISPATCHER,
          'matching_activity_count':0,'credential_binding_count':0,'before_child_ids':BEFORE,'after_child_ids':BEFORE}
        historical_doc=json.dumps(historical_evidence,sort_keys=True,separators=(',',':'))
        historical_body=json.dumps({'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','organizationId':PARENT,'timestampMs':str(old_now*1000),'parameters':plan['parameters']},sort_keys=True,separators=(',',':'),ensure_ascii=False)
        # Restore historical synthetic rows ONLY; every acceptance operation below
        # runs with the immutable triggers enabled and restricted roles.
        sql(f"BEGIN;ALTER TABLE turnkey_device_request_dispositions DISABLE TRIGGER USER;ALTER TABLE turnkey_native_device_windows DISABLE TRIGGER USER;UPDATE turnkey_device_request_dispositions SET observed_epoch={old_now},provider_epoch={old_now},issued_epoch={old_now},expires_epoch={old_now+899},created_at=to_timestamp({old_now}),evidence_document={lit(historical_doc)},evidence_sha256='{h(historical_doc)}' WHERE id='{OD}';UPDATE turnkey_native_device_windows SET issued_epoch={old_now},expires_epoch={old_now+899},request_document={lit(historical_body)},request_sha256='{h(historical_body)}',state='expired',closed_at=to_timestamp({old_now+2}),closure_sha256='{h(historical_body)}',created_at=to_timestamp({old_now}) WHERE id='{OW}';ALTER TABLE turnkey_device_request_dispositions ENABLE TRIGGER USER;ALTER TABLE turnkey_native_device_windows ENABLE TRIGGER USER;COMMIT;",fixture_db)
        assert text("SELECT count(*) FROM pg_trigger WHERE NOT tgisinternal AND tgenabled<>'O';",fixture_db)=='0'
        old_fingerprint=text(f"SELECT encode(sha256(convert_to(jsonb_build_object('w',(SELECT to_jsonb(w) FROM turnkey_native_device_windows w WHERE id='{OW}'),'d',(SELECT to_jsonb(d) FROM turnkey_device_request_dispositions d WHERE id='{OD}'))::text,'UTF8')),'hex');",fixture_db)

        def extra_clone(label):
            nonlocal_db='unused_'+label+'_'+uuid.uuid4().hex[:8]
            sql('CREATE DATABASE '+nonlocal_db+' TEMPLATE '+fixture_db+';')
            return nonlocal_db
        def review_sql(db):
            tick=int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',db))
            return f"INSERT INTO turnkey_native_unused_preparation_reviews(id,attempt_id,previous_window_id,replacement_window_id,replacement_disposition_id,founder_decision_sha256,reviewed_policy_sha256,issued_epoch,expires_epoch) VALUES('{REVIEW}','{G}','{OW}','{NW}','{ND}',repeat('9',64),repeat('a',64),{tick},{tick+900});"
        def replacement_sql(db):
            statement,new_w=authorization(db)
            new_d=re.search(r"VALUES\('([0-9a-f-]{36})'",statement)[1]
            result=statement.replace(new_d,ND).replace(new_w,NW).replace("repeat('5',64)","repeat('9',64)").replace("repeat('6',64)","repeat('a',64)")
            bound=text(f"SELECT expires_epoch FROM turnkey_native_unused_preparation_reviews WHERE id='{REVIEW}';",db)
            if bound:
                now=int(re.search(r'"timestampMs":"([0-9]{13})"',result)[1])//1000
                result=result.replace(','+str(now+900)+');',','+bound+');')
            return result
        for label,old_value,new_value in [
          ('old_decision',"repeat('9',64)","repeat('5',64)"),
          ('old_policy',"repeat('a',64)","repeat('6',64)"),
          ('other_window',NW,str(uuid.uuid4())),
          ('other_case',G,str(uuid.uuid4()))]:
            target=extra_clone(label)
            denied('unused_review_rejects_'+label,'SET ROLE azums_staging_wallet_operator;'+review_sql(target).replace(old_value,new_value),target)
        target=extra_clone('runtime')
        denied('runtime_cannot_admit_unused_replacement','SET ROLE azums_staging_runtime;'+review_sql(target),target)
        target=extra_clone('no_review')
        denied('replacement_disposition_requires_its_exact_review','SET ROLE azums_staging_wallet_operator;'+replacement_sql(target),target)

        target=extra_clone('consumed')
        t=int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',target))
        sql(f"BEGIN;ALTER TABLE turnkey_native_device_windows DISABLE TRIGGER USER;UPDATE turnkey_native_device_windows SET state='unknown',dispatch_attempts=1,reserved_at=to_timestamp({old_now+1}) WHERE id='{OW}';ALTER TABLE turnkey_native_device_windows ENABLE TRIGGER USER;COMMIT;",target)
        denied('any_previous_native_reservation_blocks_replacement','SET ROLE azums_staging_wallet_operator;'+review_sql(target),target)
        target=extra_clone('reply')
        sql(f"BEGIN;ALTER TABLE turnkey_native_provider_replies DISABLE TRIGGER USER;INSERT INTO turnkey_native_provider_replies(window_id,http_status,response_sha256) VALUES('{OW}',500,repeat('1',64));ALTER TABLE turnkey_native_provider_replies ENABLE TRIGGER USER;COMMIT;",target)
        denied('even_a_conflicting_reply_blocks_unused_replacement','SET ROLE azums_staging_wallet_operator;'+review_sql(target),target)

        target=extra_clone('recent')
        t=int(text('SELECT floor(extract(epoch FROM clock_timestamp()));',target))
        sql(f"BEGIN;ALTER TABLE turnkey_native_device_windows DISABLE TRIGGER USER;UPDATE turnkey_native_device_windows SET issued_epoch={t-1000},expires_epoch={t-101} WHERE id='{OW}';ALTER TABLE turnkey_native_device_windows ENABLE TRIGGER USER;COMMIT;",target)
        sql('SET ROLE azums_staging_wallet_operator;'+review_sql(target),target)
        denied('fresh_provider_evidence_must_clear_the_unused_body_time_bound','SET ROLE azums_staging_wallet_operator;'+replacement_sql(target),target)
        target=extra_clone('wrong_root')
        sql('SET ROLE azums_staging_wallet_operator;'+review_sql(target),target)
        denied('replacement_cannot_substitute_root_credential','SET ROLE azums_staging_wallet_operator;'+replacement_sql(target).replace("repeat('7',64)","repeat('0',64)"),target)

        target=extra_clone('race_review')
        a=review_sql(target)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            outcomes=list(pool.map(lambda _:sql('SET ROLE azums_staging_wallet_operator;'+a,target,False),range(2)))
        (folder/'replacement-window-race-diagnostics.json').write_text(json.dumps([{'exit_code':v.returncode,'stderr':v.stderr.decode(errors='replace')[:4000]} for v in outcomes],indent=2))
        assert sum(v.returncode==0 for v in outcomes)==1
        fact('competing_unused_reviews_have_one_durable_winner')
        a=replacement_sql(target)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            outcomes=list(pool.map(lambda _:sql('SET ROLE azums_staging_wallet_operator;'+a,target,False),range(2)))
        assert sum(v.returncode==0 for v in outcomes)==1
        fact('competing_unused_replacement_windows_have_one_durable_winner')
        assert text(f"SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id='{G}';",target)=='2'
        assert text(f"SELECT count(*) FROM turnkey_device_request_dispositions WHERE attempt_id='{G}';",target)=='2'
        assert retained(target)==initial
        actual=text(f"SELECT encode(sha256(convert_to(jsonb_build_object('w',(SELECT to_jsonb(w) FROM turnkey_native_device_windows w WHERE id='{OW}'),'d',(SELECT to_jsonb(d) FROM turnkey_device_request_dispositions d WHERE id='{OD}'))::text,'UTF8')),'hex');",target)
        assert actual==old_fingerprint
        fact('replacement_preserves_every_original_scope_counter_date_and_registration')
        denied('unused_review_is_append_only',f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_unused_preparation_reviews SET expires_epoch=expires_epoch+1 WHERE id='{REVIEW}';",target)
        q,_=authorization(target)
        denied('third_disposition_is_not_admitted','SET ROLE azums_staging_wallet_operator;'+q,target)
        assert text("SELECT count(*) FROM pg_indexes WHERE indexname='turnkey_native_one_consumed_attempt' AND indexdef LIKE '%UNIQUE%' AND indexdef LIKE '%dispatch_attempts = 1%';",target)=='1'
        fact('one_global_native_reservation_index_covers_original_and_replacement')
        denied('closed_preparation_cannot_be_reset',f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_native_device_windows SET state='prepared',closed_at=NULL,closure_sha256=NULL WHERE id='{OW}';",target)
        assert text("SELECT has_table_privilege('azums_staging_runtime','turnkey_native_unused_preparation_reviews','INSERT');",target)=='f'
        assert text("SELECT has_table_privilege('azums_staging_wallet_operator','turnkey_native_unused_preparation_reviews','UPDATE');",target)=='f'
        fact('unused_review_adds_no_runtime_or_history_mutation_authority')
'''
