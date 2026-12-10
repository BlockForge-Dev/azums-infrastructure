"""Additive synthetic PostgreSQL77 guards, concurrency and role acceptance.

No provider/VPS/account actions. Public synthetic evidence proves database
enforcement only, never actual customer ownership or provider authorization.
Uses the retained isolated76 harness with its owned-cluster cleanup checks.
"""
from pathlib import Path
import hashlib

BASE=Path(__file__).with_name('check_browser_oneoff_storage.py')
text=BASE.read_text(encoding='utf-8')
# Obtain the already-reviewed generated76 runner without invoking its main.
text=text.replace("exec(compile(source, str(BASE), 'exec'), {'__name__':'__main__','__file__':str(Path(__file__).resolve())})",'')
namespace={'__file__':str(BASE.resolve())};exec(compile(text,str(BASE),'exec'),namespace)
source=namespace['source'].replace('len(migrations)==76','len(migrations)==77')
source=source.replace('browser-oneoff-storage-','browser-provisioner-storage-')
marker="        status='PASS_ISOLATED_BROWSER_ONEOFF_SQL'"
assert source.count(marker)==1
addition=r'''
        before77=snapshot();platform_guard=text("SELECT pg_get_functiondef('native_enrollment_guard'::regproc);")
        sql('BEGIN;'+migrations[76].read_text(encoding='utf-8')+'COMMIT;')
        after77=snapshot();assert all(after77.get(t)==v for t,v in before77.items())
        assert platform_guard==text("SELECT pg_get_functiondef('native_enrollment_guard'::regproc);")
        fact('migration77_preserves_all_old_rows_and_platform_guard')
        # This harness applies SQL directly, so supply explicit synthetic SQLx
        # metadata/environment for restricted connector checks; not a hosted journal.
        sql("CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY,success boolean NOT NULL,checksum bytea NOT NULL);INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');")
        for path in migrations:sql("INSERT INTO _sqlx_migrations VALUES("+str(int(path.name[:4]))+",true,decode("+q(hashlib.sha384(path.read_bytes()).hexdigest())+",'hex'));")
        sql((ROOT/'infra/rsg02/browser-wallet-provisioner-grants.sql').read_text(encoding='utf-8'))
        provisioner='azums_staging_wallet_provisioner'
        sql('REVOKE CONNECT ON DATABASE '+database+' FROM PUBLIC;')
        command=([str(bin_dir/'psql.exe'),'-h','127.0.0.1','-p',str(native_port)] if args.native else ['docker','exec','-i',name,'psql'])+['-XqAt','-v','ON_ERROR_STOP=1','-U',provisioner,'-d',database,'-c','SELECT current_user;']
        connected=run(command,**({'env':native_env} if args.native else {}));assert connected.stdout.decode().strip()==provisioner
        fact('actual_provisioner_login_succeeds_after_public_database_connect_revoked')
        for table in ['native_browser_provisioner_dispatches','native_browser_provisioner_resolutions']:
            assert text("SELECT has_column_privilege('"+runtime+"',"+q(table)+",'organization_id','SELECT') AND NOT(has_table_privilege('"+runtime+"',"+q(table)+",'SELECT') OR has_table_privilege('"+runtime+"',"+q(table)+",'INSERT') OR has_table_privilege('"+runtime+"',"+q(table)+",'UPDATE') OR has_table_privilege('"+runtime+"',"+q(table)+",'DELETE') OR has_table_privilege('"+runtime+"',"+q(table)+",'TRUNCATE'));")=='t'
        fact('ordinary_runtime_only_sees_dispatch_and_resolution_status_ids')
        denied_role('runtime_cannot_read_provisioner_request',runtime,'SELECT request_document FROM native_browser_provisioner_dispatches;')
        denied_role('provisioner_cannot_read_customer_password_hash',provisioner,'SELECT password_hash FROM iam_users;')
        as_role(provisioner,'SELECT id,email_verified,mfa_cipher IS NOT NULL FROM iam_users LIMIT 1;')
        fact('provisioner_has_only_needed_customer_authentication_columns')
        denied_role('operator_cannot_insert_provisioner_dispatch',operator,'INSERT INTO native_browser_provisioner_dispatches(enrollment_id) VALUES('+q(str(uuid.uuid4()))+');')
        denied_role('provisioner_cannot_mutate_native_scope',provisioner,'UPDATE native_browser_oneoff_scopes SET closed_at=clock_timestamp();')
        denied_role('provisioner_cannot_mutate_native_resolution',provisioner,'DELETE FROM native_browser_oneoff_resolutions;')
        denied_role('provisioner_cannot_mutate_iam',provisioner,'UPDATE iam_users SET email_verified=false;')
        denied_role('provisioner_cannot_mutate_billing',provisioner,'DELETE FROM commercial_access_grants;')
        assert text("SELECT NOT(r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolinherit OR r.rolreplication OR r.rolbypassrls) AND NOT EXISTS(SELECT 1 FROM pg_auth_members WHERE member=r.oid) FROM pg_roles r WHERE rolname="+q(provisioner)+";")=='t'
        fact('separate_provisioner_has_no_role_memberships_or_privileged_role_flags')
        original_org,original_owner=org,owner
        # Functions inherited from the76 runner close over main locals; change
        # those locals directly rather than presenting another account as owner.
        def customer():
            nonlocal org,owner
            org,owner=str(uuid.uuid4()),str(uuid.uuid4())
            sql("INSERT INTO organizations(id,name) VALUES("+q(org)+",'AUTOMATED SYNTHETIC FIXTURE');INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES("+q(owner)+","+q('fixture-'+owner+'@example.invalid')+",'Synthetic owner','unusable',true,decode('01','hex'));INSERT INTO iam_memberships(organization_id,user_id,role) VALUES("+q(org)+","+q(owner)+",'owner');")
            eid,key,reg=manual_registration();return {'org':org,'owner':owner,'eid':eid,'key':key,'reg':reg}
        from datetime import datetime,timezone,timedelta
        parent,service=str(uuid.uuid4()),str(uuid.uuid4())
        expiry=(datetime.now(timezone.utc)+timedelta(minutes=10)).isoformat()
        def dispatch(c,approval=None,maximum=1,**changes):
            approval=approval or str(uuid.uuid4());compressed=('03' if c['key'][-1] in '13579bdf' else '02')+c['key'][2:66]
            intent={'subOrganizationName':'Azums browser '+c['eid'],'rootQuorumThreshold':1,'rootUsers':[{'userName':'Customer wallet owner','apiKeys':[{'apiKeyName':'Customer browser key','publicKey':compressed,'curveType':'API_KEY_CURVE_P256'}],'authenticators':[],'oauthProviders':[]}],'disableEmailRecovery':True,'disableEmailAuth':True,'disableSmsAuth':True,'disableOtpEmailAuth':True,'wallet':{'walletName':'Customer wallets','accounts':[{'curve':'CURVE_ED25519','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/501'/0'/0'",'addressFormat':'ADDRESS_FORMAT_SOLANA'},{'curve':'CURVE_SECP256K1','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/60'/0'/0/0",'addressFormat':'ADDRESS_FORMAT_ETHEREUM'}]}}
            raw=json.dumps({'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','organizationId':parent,'timestampMs':str(int(time.time()*1000)),'parameters':intent},sort_keys=True,separators=(',',':'))
            v={'enrollment_id':c['eid'],'organization_id':c['org'],'owner_id':c['owner'],'parent_id':parent,'service_user_id':service,'approval_id':approval,'approval_sha256':h(approval),'maximum_creations':maximum,'request_document':raw,'request_sha256':h(raw),'public_key_sha256':h(c['key']),'registration_sha256':c['reg']['registration_sha256'],'expires_at':expiry};v.update(changes)
            return v,"INSERT INTO native_browser_provisioner_dispatches("+','.join(v)+") VALUES("+','.join(q(x) for x in v.values())+");"
        c=customer();base,statement=dispatch(c)
        for label,changes in [('wrong_owner',{'owner_id':str(uuid.uuid4())}),('wrong_key',{'public_key_sha256':h('other')}),('wrong_registration',{'registration_sha256':h('other')}),('expired',{'expires_at':'2000-01-01T00:00:00Z'}),('too_long',{'expires_at':(datetime.now(timezone.utc)+timedelta(minutes=30)).isoformat()}),('wrong_body',{'request_document':'{}','request_sha256':h('{}')})]:
            _,bad=dispatch(c,**changes);denied_role('provisioner_'+label,provisioner,bad)
        denied_role('runtime_cannot_admit_creation',runtime,statement)
        sql("UPDATE iam_users SET mfa_cipher=NULL WHERE id="+q(c['owner'])+";");denied_role('no_customer_mfa_blocks_admission',provisioner,statement);sql("UPDATE iam_users SET mfa_cipher=decode('01','hex') WHERE id="+q(c['owner'])+";")
        as_role(provisioner,statement);fact('exact_registered_customer_admitted_once_without_native_vote')
        denied_role('repeated_dispatch_never_retries',provisioner,statement)
        for action,statement2 in [('update','UPDATE native_browser_provisioner_dispatches SET expires_at=clock_timestamp();'),('delete','DELETE FROM native_browser_provisioner_dispatches;'),('truncate','TRUNCATE native_browser_provisioner_dispatches CASCADE;')]:denied('dispatch_'+action+'_is_forbidden_even_for_owner',statement2)
        # Restore current fixture closure variables for scope helper only.
        org,owner=c['org'],c['owner'];_,native=scope(c['eid'],c['key'],c['reg']);denied_role('native_path_cannot_follow_service_dispatch',operator,native)
        a=customer();b=customer();shared=str(uuid.uuid4());va,sa=dispatch(a,shared);vb,sb=dispatch(b,shared)
        with ThreadPoolExecutor(max_workers=2) as workers:out=list(workers.map(lambda s:as_role(provisioner,'BEGIN;'+s+'SELECT pg_sleep(0.25);COMMIT;',False),[sa,sb]))
        assert sum(r.returncode==0 for r in out)==1;fact('approval_count_is_atomic_across_concurrent_workspaces')
        # Same approval cannot gain a different principal/expiry/cap after first use.
        extra=customer()
        for label,change in [('principal',{'service_user_id':str(uuid.uuid4())}),('parent',{'parent_id':str(uuid.uuid4())}),('cap',{'maximum_creations':2}),('approval_hash',{'approval_sha256':h('different')})]:
            _,bad=dispatch(extra,shared,**change);denied_role('approval_binding_'+label+'_cannot_change',provisioner,bad)
        org,owner=original_org,original_owner
        old={'org':org,'owner':owner,'eid':winner['enrollment_id'],'key':first_key if winner['enrollment_id']==first else second_key,'reg':first_reg if winner['enrollment_id']==first else second_reg}
        _,bad=dispatch(old);denied_role('consumed_native_history_cannot_be_bypassed',provisioner,bad)
        # Distinct automation proof cannot pretend to be a native root vote.
        aid,child,pwallet,customer_root=[str(uuid.uuid4()) for _ in range(4)]
        proof={k:base[k] for k in ['enrollment_id','organization_id','owner_id','parent_id','service_user_id','approval_id','approval_sha256','request_sha256','public_key_sha256','registration_sha256']}
        proof.update(provider_activity=aid,provider_child=child,provider_wallet=pwallet,customer_root=customer_root,customer_exclusive_root_verified=True,platform_signing_authority_absent=True,completed_provider_creation_verified=True,old_case_clearance_retained=True)
        def automatic_resolution(value):
            raw=json.dumps(value,sort_keys=True,separators=(',',':'));v=[c['eid'],c['org'],aid,child,pwallet,customer_root,raw,h(raw)]
            return 'INSERT INTO native_browser_provisioner_resolutions(enrollment_id,organization_id,provider_activity,provider_child,provider_wallet,customer_root,evidence_document,evidence_sha256) VALUES('+','.join(q(x) for x in v)+');'
        for key in ['customer_exclusive_root_verified','platform_signing_authority_absent','completed_provider_creation_verified','old_case_clearance_retained','request_sha256']:
            bad=dict(proof);bad.pop(key);denied_role('automation_proof_requires_'+key,provisioner,automatic_resolution(bad))
        bad=dict(proof);bad['native_parent_approval_verified']=True;denied_role('automation_cannot_fabricate_native_parent_vote',provisioner,automatic_resolution(bad))
        denied_role('runtime_cannot_accept_automation_proof',runtime,automatic_resolution(proof))
        as_role(provisioner,automatic_resolution(proof))
        denied('automation_resolution_is_append_only','DELETE FROM native_browser_provisioner_resolutions;')
        as_role(provisioner,"UPDATE native_wallet_enrollments SET state='connected',provider_suborganization="+q(child)+",provider_wallet="+q(pwallet)+",provider_customer_root="+q(customer_root)+",provider_activity="+q(aid)+" WHERE id="+q(c['eid'])+";")
        wid=str(uuid.uuid4());as_role(provisioner,"INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES("+','.join(q(v) for v in [wid,c['org'],c['eid'],'staging','solana_devnet',str(uuid.uuid4()),'synthetic_'+wid])+");")
        assert text("SELECT count(*) FROM native_wallet_polling WHERE wallet_id="+q(wid)+";")=='1'
        fact('verified_automation_connects_original_enrollment_and_schedules_observation')
        assert text("SELECT has_column_privilege("+q(provisioner)+",'native_wallet_polling','organization_id','INSERT') AND has_column_privilege("+q(provisioner)+",'native_wallet_polling','wallet_id','INSERT') AND NOT has_column_privilege("+q(provisioner)+",'native_wallet_polling','lease_id','INSERT') AND NOT has_table_privilege("+q(provisioner)+",'native_wallet_polling','INSERT');")=='t'
        fact('polling_insert_grant_is_limited_to_two_existing_trigger_columns')
        denied_role('provisioner_cannot_mutate_polling_budget_or_lease',provisioner,'UPDATE native_wallet_polling SET lease_id=NULL;')
        denied_role('provisioner_cannot_replace_enrollment_identity',provisioner,"UPDATE native_wallet_enrollments SET id="+q(str(uuid.uuid4()))+" WHERE id="+q(c['eid'])+";")
        as_role(provisioner,"SELECT EXISTS(SELECT 1 FROM commercial_renewal_consents c JOIN commercial_payment_receipts r ON r.checkout_id=c.checkout_id WHERE c.organization_id="+q(c['org'])+");")
        as_role(provisioner,"SELECT EXISTS(SELECT 1 FROM commercial_access_grants g WHERE organization_id="+q(c['org'])+" AND valid_from<=now() AND valid_until>now() AND (plan_document::jsonb->'features') ? 'api_keys' AND NOT EXISTS(SELECT 1 FROM commercial_access_revocations r WHERE r.grant_id=g.id));")
        fact('existing_subscription_admission_queries_have_read_only_column_grants')
        assert text("SELECT count(*) FROM native_browser_wallet_ownership_proofs WHERE enrollment_id="+q(c['eid'])+";")=='0'
        fact('provider_creation_acceptance_does_not_invent_customer_ownership_proof')
        assert text('SELECT count(*) FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname=\'public\' AND p.prosecdef;')=='0'
        fact('no_security_definer_authority_added')
        status='PASS_ISOLATED_BROWSER_PROVISIONER_SQL'
'''
from browser_wallet_legacy_storage_cases import CASES
addition=addition.replace("        status='PASS_ISOLATED_BROWSER_PROVISIONER_SQL'",CASES+"\n        status='PASS_ISOLATED_BROWSER_PROVISIONER_SQL'")
source=source.replace(marker,addition).replace("if status=='PASS_ISOLATED_BROWSER_ONEOFF_SQL' and cleanup!=0", "if status=='PASS_ISOLATED_BROWSER_PROVISIONER_SQL' and cleanup!=0")
source=source.replace("status=='PASS_ISOLATED_BROWSER_ONEOFF_SQL'","status=='PASS_ISOLATED_BROWSER_PROVISIONER_SQL'")
source=source.replace('FAIL_ONEOFF_FIXTURE_CLEANUP','FAIL_PROVISIONER_FIXTURE_CLEANUP')
source=source.replace("'migrations/0076_browser_wallet_oneoff_creation.sql'","'migrations/0077_browser_wallet_provisioner.sql'")
source=source.replace("'oneoff_tool_sha256'","'provisioner_tool_sha256'")
source=source.replace("'provisioner_tool_sha256':","'legacy_fixture_sha256':"+repr(hashlib.sha256(Path(__file__).with_name('browser_wallet_legacy_storage_cases.py').read_bytes()).hexdigest())+",'provisioner_tool_sha256':")
_root=Path(__file__).resolve().parents[1]
_inputs={str(path):hashlib.sha256(path.read_bytes()).hexdigest() for path in [
 _root/'migrations/0077_browser_wallet_provisioner.sql',_root/'infra/rsg02/browser-wallet-provisioner-grants.sql',
 Path(__file__).resolve(),Path(__file__).with_name('browser_wallet_legacy_storage_cases.py').resolve()]}
source=source.replace("        record={'status':status","        if not all(hashlib.sha256(Path(path).read_bytes()).hexdigest()==sha for path,sha in "+repr(_inputs)+".items()):status='FAIL_PROVISIONER_SOURCE_DRIFT'\n        record={'source_inputs_sha256':"+repr(_inputs)+",'status':status")
exec(compile(source,str(Path(__file__)),'exec'),{'__name__':'__main__','__file__':str(Path(__file__).resolve())})
