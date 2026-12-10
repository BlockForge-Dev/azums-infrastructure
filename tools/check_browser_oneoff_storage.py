"""Extend the retained migration75 SQL proof with isolated migration76 checks.

Uses the same disposable PostgreSQL runner; no provider/VPS/account operations.
Synthetic SQL rows prove guards and privileges, not native device authorization.
"""
from pathlib import Path
import hashlib

BASE = Path(__file__).with_name('check_browser_wallet_key_storage.py')
source = BASE.read_text(encoding='utf-8')
source = source.replace("len(migrations)==75", "len(migrations)==76")
source = source.replace("deadline=time.monotonic()+300", "deadline=time.monotonic()+900")
source = source.replace("PGCONNECT_TIMEOUT='2'", "PGCONNECT_TIMEOUT='10'")
source = source.replace("'stop','-m','fast','-w','-t','15'", "'stop','-m','fast','-w','-t','60'")
source = source.replace("timeout=20,env=native_env", "timeout=65,env=native_env")
source = source.replace("                cleanup=stop.returncode", "                (folder/'postgres-stop.stdout').write_bytes(stop.stdout);(folder/'postgres-stop.stderr').write_bytes(stop.stderr)\n                cleanup=stop.returncode")
source = source.replace("        record={'status':status", "        if status=='PASS_ISOLATED_BROWSER_ONEOFF_SQL' and cleanup!=0:status='FAIL_ONEOFF_FIXTURE_CLEANUP'\n        record={'status':status")
source = source.replace("browser-key-storage-", "browser-oneoff-storage-")
source = source.replace("ARRAY['authorization_method','browser_public_key']", "ARRAY['authorization_method','browser_public_key','browser_provisioning_method']")
marker = "        status='PASS_ISOLATED_BROWSER_KEY_SQL'"
assert source.count(marker) == 1
addition = r'''
        before76=snapshot();old_guard=text("SELECT pg_get_functiondef('native_enrollment_guard'::regproc);")
        sql('BEGIN;'+migrations[75].read_text(encoding='utf-8')+'COMMIT;')
        after76=snapshot();assert all(after76.get(t)==v for t,v in before76.items())
        assert old_guard==text("SELECT pg_get_functiondef('native_enrollment_guard'::regproc);")
        fact('migration76_preserves_all_original_rows_and_original_guard_function')
        assert text("SELECT count(*) FROM native_wallet_enrollments WHERE browser_provisioning_method<>'platform_approval';")=='0'
        fact('all_historical_enrollments_keep_original_platform_or_passkey_guard')
        denied('historical_provisioning_method_is_immutable',"UPDATE native_wallet_enrollments SET browser_provisioning_method='manual_oneoff' WHERE id="+q(ident)+";")
        # A new synthetic workspace must not reuse any original history/customer.
        org,owner=str(uuid.uuid4()),str(uuid.uuid4())
        sql("INSERT INTO organizations(id,name) VALUES("+q(org)+",'ONEOFF SQL FIXTURE');INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES("+q(owner)+",'oneoff-fixture@example.invalid','SQL fixture owner','unusable-hash',true,decode('01','hex'));INSERT INTO iam_memberships(organization_id,user_id,role) VALUES("+q(org)+","+q(owner)+",'owner');")
        sql("CREATE ROLE azums_staging_runtime NOLOGIN;CREATE ROLE azums_staging_wallet_operator NOLOGIN;GRANT USAGE ON SCHEMA public TO azums_staging_runtime,azums_staging_wallet_operator;GRANT SELECT,INSERT,UPDATE ON native_wallet_enrollments TO azums_staging_runtime;GRANT SELECT,INSERT ON native_browser_wallet_registrations TO azums_staging_runtime;GRANT SELECT ON organizations,iam_memberships TO azums_staging_wallet_operator;GRANT SELECT(id,email_verified,mfa_cipher) ON iam_users TO azums_staging_wallet_operator;GRANT SELECT ON native_wallet_enrollments,native_wallet_accounts,turnkey_oneoff_watchdog_ticks TO azums_staging_wallet_operator;GRANT INSERT ON turnkey_oneoff_watchdog_ticks TO azums_staging_wallet_operator;")
        sql((ROOT/'infra/rsg02/browser-oneoff-grants.sql').read_text(encoding='utf-8'))
        def as_role(role,statement,check=True):return sql('SET ROLE '+role+';'+statement,check)
        def denied_role(label,role,statement):
            result=as_role(role,statement,False);assert result.returncode!=0,label
            (folder/(label+'.stderr')).write_bytes(result.stderr);fact(label)
        runtime='azums_staging_runtime';operator='azums_staging_wallet_operator'
        for table in ['native_browser_oneoff_scopes','native_browser_oneoff_replies','native_browser_oneoff_resolutions']:
            assert text("SELECT has_table_privilege('"+runtime+"',"+q(table)+",'SELECT') AND NOT(has_table_privilege('"+runtime+"',"+q(table)+",'INSERT') OR has_table_privilege('"+runtime+"',"+q(table)+",'UPDATE') OR has_table_privilege('"+runtime+"',"+q(table)+",'DELETE') OR has_table_privilege('"+runtime+"',"+q(table)+",'TRUNCATE'));")=='t'
        fact('ordinary_runtime_can_only_read_new_operator_sidecars')
        def manual_registration():
            key=public_key();eid,statement=enrollment(key,browser_provisioning_method='manual_oneoff');sql(statement)
            reg,insert=registration(eid,key)
            compressed=('03' if key[-1] in '13579bdf' else '02')+key[2:66]
            update="UPDATE native_wallet_enrollments SET credential_id="+q(compressed)+",attestation_sha256="+q(reg['registration_sha256'])+",attestation_cipher=decode('01','hex'),state='awaiting_manual_approval' WHERE id="+q(eid)+";"
            as_role(runtime,update+insert)
            assert text("SELECT state||'|'||dispatch_attempts::text||'|'||(approval_id IS NULL)::text FROM native_wallet_enrollments WHERE id="+q(eid)+";")=='awaiting_manual_approval|0|true'
            return eid,key,reg
        first,first_key,first_reg=manual_registration();second,second_key,second_reg=manual_registration()
        fact('customer_registration_commits_without_provider_settings_or_creation_approval')
        assert text('SELECT count(*) FROM native_provisioning_approvals;')=='2' # preserved pre76 fixture approvals only
        def scope(eid,key,reg,**overrides):
            sid=str(uuid.uuid4());epoch=int(time.time());compressed=('03' if key[-1] in '13579bdf' else '02')+key[2:66]
            intent={'subOrganizationName':'Azums browser '+eid,'rootQuorumThreshold':1,'rootUsers':[{'userName':'Customer wallet owner','apiKeys':[{'apiKeyName':'Customer browser key','publicKey':compressed,'curveType':'API_KEY_CURVE_P256'}],'authenticators':[],'oauthProviders':[]}],'disableEmailRecovery':True,'disableEmailAuth':True,'disableSmsAuth':True,'disableOtpEmailAuth':True,'wallet':{'walletName':'Customer wallets','accounts':[{'curve':'CURVE_ED25519','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/501'/0'/0'",'addressFormat':'ADDRESS_FORMAT_SOLANA'},{'curve':'CURVE_SECP256K1','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/60'/0'/0/0",'addressFormat':'ADDRESS_FORMAT_ETHEREUM'}]}}
            compact=lambda x:json.dumps(x,sort_keys=True,separators=(',',':'))
            original=compact({'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','organizationId':'60d45888-5f74-48f4-bfcf-104c6ff09050','timestampMs':str(epoch*1000),'parameters':intent})
            clearance=compact({'provider_parent':'60d45888-5f74-48f4-bfcf-104c6ff09050','observed_epoch':epoch,'all_original_cases_reconciled':True,'complete_activity_inventory':True,'complete_child_inventory':True,'before_child_ids':[]})
            values={'id':sid,'organization_id':org,'enrollment_id':eid,'owner_id':owner,'provider_parent':'60d45888-5f74-48f4-bfcf-104c6ff09050','provider_root':'97c7d707-69c2-4a17-9bca-0e9b5cf67f2e','public_key_sha256':h(key),'registration_sha256':reg['registration_sha256'],'root_credential_sha256':h('fixture native root'),'founder_decision_sha256':h('fixture decision'),'reviewed_policy_sha256':h('fixture policy'),'transport_evidence_sha256':h('fixture transport'),'request_document':original,'request_sha256':h(original),'intent_document':compact(intent),'intent_sha256':h(compact(intent)),'before_child_ids':'[]','clearance_document':clearance,'clearance_sha256':h(clearance),'issued_epoch':epoch,'expires_epoch':epoch+600};values.update(overrides)
            return values,"INSERT INTO native_browser_oneoff_scopes("+','.join(values)+") VALUES("+','.join(q(v) for v in values.values())+");"
        for label,changes in [('oneoff_wrong_owner',{'owner_id':other_owner}),('oneoff_wrong_public_digest',{'public_key_sha256':h('wrong')}),('oneoff_wrong_registration',{'registration_sha256':h('wrong')}),('oneoff_wrong_parent',{'provider_parent':str(uuid.uuid4())}),('oneoff_stale_decision',{'issued_epoch':int(time.time())-120}),('oneoff_missing_clearance',{'clearance_document':'{}','clearance_sha256':h('{}')})]:
            _,statement=scope(first,first_key,first_reg,**changes);denied_role(label,operator,statement)
        unused,statement=scope(first,first_key,first_reg);denied_role('runtime_cannot_prepare_browser_scope',runtime,statement);as_role(operator,statement)
        denied_role('scope_context_is_immutable',operator,"UPDATE native_browser_oneoff_scopes SET request_document='{}' WHERE id="+q(unused['id'])+";")
        as_role(operator,"UPDATE native_browser_oneoff_scopes SET state='expired',closed_at=clock_timestamp() WHERE id="+q(unused['id'])+";")
        denied_role('unused_scope_cannot_reopen',operator,"UPDATE native_browser_oneoff_scopes SET state='prepared',closed_at=NULL WHERE id="+q(unused['id'])+";")
        fact('unused_preparation_closes_append_only_without_consuming_creation')
        # Two genuinely concurrent preparations can see the same empty snapshot;
        # a partial unique index still admits at most one provider dispatch.
        a,insert_a=scope(first,first_key,first_reg);b,insert_b=scope(second,second_key,second_reg)
        from concurrent.futures import ThreadPoolExecutor
        with ThreadPoolExecutor(max_workers=2) as workers:
            prepared=list(workers.map(lambda statement:as_role(operator,'BEGIN;'+statement+'SELECT pg_sleep(0.2);COMMIT;',False),[insert_a,insert_b]))
        accepted=[v for v,r in zip([a,b],prepared) if r.returncode==0]
        assert accepted,'one bounded preparation should be accepted'
        fact('concurrent_preparations_remain_bounded_and_frozen')
        for v in accepted:
            denied_role('reply_before_dispatch_'+v['id'],operator,"INSERT INTO native_browser_oneoff_replies(scope_id,http_status,response_sha256) VALUES("+q(v['id'])+",200,"+q(h('fixture reply'))+");")
        claim=lambda v:"UPDATE native_browser_oneoff_scopes SET state='submitting',dispatch_attempts=1,dispatch_started_at=clock_timestamp() WHERE id="+q(v['id'])+" AND state='prepared' AND dispatch_attempts=0 RETURNING id;"
        denied_role('runtime_cannot_dispatch_browser_scope',runtime,claim(accepted[0]))
        as_role(operator,"INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES("+q(str(uuid.uuid4()))+");")
        with ThreadPoolExecutor(max_workers=2) as workers:
            claims=list(workers.map(lambda v:as_role(operator,claim(v),False),accepted))
        for pos,result in enumerate(claims):(folder/('claim-'+str(pos)+'.stderr')).write_bytes(result.stderr)
        winners=[v for v,r in zip(accepted,claims) if r.returncode==0 and v['id'].encode() in r.stdout]
        assert len(winners)==1 and text('SELECT sum(dispatch_attempts) FROM native_browser_oneoff_scopes;')=='1'
        winner=winners[0];fact('one_durable_dispatch_survives_concurrent_preparations_and_claims')
        result=as_role(operator,claim(winner));assert winner['id'].encode() not in result.stdout
        fact('repeated_dispatch_claim_does_not_retry')
        denied_role('dispatch_counter_cannot_reset',operator,"UPDATE native_browser_oneoff_scopes SET dispatch_attempts=0 WHERE id="+q(winner['id'])+";")
        as_role(operator,"UPDATE native_browser_oneoff_scopes SET state='unknown',closed_at=clock_timestamp() WHERE id="+q(winner['id'])+";")
        _,statement=scope(first,first_key,first_reg);denied_role('unknown_outcome_blocks_replacement_creation',operator,statement)
        denied_role('no_false_connection_without_provider_resolution',operator,"UPDATE native_wallet_enrollments SET state='connected',provider_suborganization="+q(str(uuid.uuid4()))+",provider_wallet="+q(str(uuid.uuid4()))+",provider_customer_root="+q(str(uuid.uuid4()))+",provider_activity="+q(str(uuid.uuid4()))+" WHERE id="+q(winner['enrollment_id'])+";")
        activity,child,pwallet,root_user=[str(uuid.uuid4()) for _ in range(4)]
        evidence={'scope_id':winner['id'],'enrollment_id':winner['enrollment_id'],'request_sha256':winner['request_sha256'],'public_key_sha256':winner['public_key_sha256'],'provider_child':child,'provider_wallet':pwallet,'customer_root':root_user,'provider_activity':activity,'customer_exclusive_root_verified':True,'native_parent_approval_verified':True,'exactly_one_child_added':True,'old_case_clearance_retained':True}
        def resolution(doc):
            encoded=json.dumps(doc,sort_keys=True,separators=(',',':'))
            return "INSERT INTO native_browser_oneoff_resolutions(scope_id,organization_id,enrollment_id,provider_parent,provider_activity,provider_child,provider_wallet,customer_root,evidence_document,evidence_sha256) VALUES("+','.join(q(v) for v in [winner['id'],org,winner['enrollment_id'],winner['provider_parent'],activity,child,pwallet,root_user,encoded,h(encoded)])+");"
        for field in ['native_parent_approval_verified','customer_exclusive_root_verified','exactly_one_child_added','old_case_clearance_retained']:
            bad=dict(evidence);bad.pop(field);denied_role('resolution_missing_'+field,operator,resolution(bad))
        denied_role('runtime_cannot_accept_provider_resolution',runtime,resolution(evidence))
        as_role(operator,resolution(evidence))
        as_role(operator,"UPDATE native_wallet_enrollments SET state='connected',provider_suborganization="+q(child)+",provider_wallet="+q(pwallet)+",provider_customer_root="+q(root_user)+",provider_activity="+q(activity)+" WHERE id="+q(winner['enrollment_id'])+";UPDATE native_browser_oneoff_scopes SET state='completed' WHERE id="+q(winner['id'])+";")
        fact('only_exact_retained_resolution_connects_original_browser_enrollment')
        denied_role('connected_browser_key_cannot_be_replaced',runtime,"UPDATE native_wallet_enrollments SET browser_public_key="+q(public_key())+" WHERE id="+q(winner['enrollment_id'])+";")
        denied_role('resolution_history_cannot_be_rewritten',operator,"UPDATE native_browser_oneoff_resolutions SET evidence_document='{}';")
        assert text("SELECT count(*) FROM information_schema.columns WHERE table_name IN('native_browser_oneoff_scopes','native_browser_oneoff_replies','native_browser_oneoff_resolutions') AND column_name IN('stamp','private_key','signature','envelope','password');")=='0'
        fact('no_private_key_or_raw_native_authorization_storage')
        status='PASS_ISOLATED_BROWSER_ONEOFF_SQL'
'''
source = source.replace(marker, addition)
source = source.replace("'migration_sha256':hashlib.sha256((ROOT/'migrations/0075_browser_customer_wallet_keys.sql').read_bytes()).hexdigest()", "'migration_sha256':hashlib.sha256((ROOT/'migrations/0076_browser_wallet_oneoff_creation.sql').read_bytes()).hexdigest(),'base_tool_sha256':" + repr(hashlib.sha256(BASE.read_bytes()).hexdigest()) + ", 'oneoff_tool_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest()")
exec(compile(source, str(BASE), 'exec'), {'__name__':'__main__','__file__':str(Path(__file__).resolve())})
