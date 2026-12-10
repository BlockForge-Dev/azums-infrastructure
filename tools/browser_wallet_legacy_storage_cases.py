"""Synthetic founder-history fixture; no real identity/provider certification.

Only the isolated owner seeds historic rows with triggers temporarily disabled.
All admission checks run with every trigger enabled as the restricted service.
"""
CASES = r'''
        from email.utils import formatdate
        # Mirror the existing real operator grant required by the new
        # organization-locking cross-path fence (not new hosted authority).
        sql('GRANT UPDATE(id) ON organizations TO azums_staging_wallet_operator;')
        org='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';owner='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
        parent='60d45888-5f74-48f4-bfcf-104c6ff09050';retained='cf527726-7bf2-4e92-ae4c-5528fad429e1'
        sql("INSERT INTO organizations(id,name) VALUES("+q(org)+",'SYNTHETIC RETAINED FOUNDER');INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES("+q(owner)+",'synthetic-founder@example.invalid','Synthetic founder','unusable',true,decode('01','hex'));INSERT INTO iam_memberships(organization_id,user_id,role) VALUES("+q(org)+","+q(owner)+",'owner');")
        key=public_key();generated,statement=enrollment(key,browser_provisioning_method='manual_oneoff');sql(statement.replace(generated,retained))
        reg,insert=registration(retained,key);prepare_registration(retained,key,reg['registration_sha256'])
        as_role(runtime,insert+"UPDATE native_wallet_enrollments SET state='awaiting_manual_approval' WHERE id="+q(retained)+";")
        founder={'org':org,'owner':owner,'eid':retained,'key':key,'reg':reg}
        old_epoch=int(time.time())-7200;upper=(old_epoch+600)*1000
        reviewed=[('314db30e-3943-47f9-9409-8db7f479451b','98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'),('f1577464-b68b-43c1-abc2-da162d1b7f17','72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7')]
        # These public synthetic historical stubs are not the actual old request
        # documents. Exact original production history remains untouched.
        seeds=[]
        old_keys=[]
        for index,(old_id,old_sha) in enumerate(reviewed):
            credential='synthetic-old-public-credential-'+str(index)
            document=json.dumps({'rootUsers':[{'authenticators':[{'attestation':{'credentialId':credential}}]}]},sort_keys=True,separators=(',',':'))
            seeds.append("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,state,dispatch_attempts,reserved_at,closed_at,provider_root) VALUES("+','.join(q(v) for v in [old_id,org,owner,parent,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','Azums staging control proof '+old_id,document,old_sha,'[]',h('[]')])+',to_timestamp('+str(old_epoch)+'),to_timestamp('+str(old_epoch+600)+"),'unknown',1,to_timestamp("+str(old_epoch+1)+'),to_timestamp('+str(old_epoch+601)+"),'97c7d707-69c2-4a17-9bca-0e9b5cf67f2e');")
            old_keys.append({'attempt_id':old_id,'credential_sha256':h(credential),'missing':True})
        sql('ALTER TABLE turnkey_oneoff_creations DISABLE TRIGGER USER;'+''.join(seeds)+'ALTER TABLE turnkey_oneoff_creations ENABLE TRIGGER USER;')
        historical=text("SELECT jsonb_agg(to_jsonb(g) ORDER BY id)::text FROM turnkey_oneoff_creations g WHERE organization_id="+q(org)+";")
        epoch=int(time.time());expiry=(datetime.now(timezone.utc)+timedelta(minutes=5)).isoformat()
        cases=[[old_id,sha,upper] for old_id,sha in reviewed]
        activities=[{'id':str(uuid.uuid4()),'organizationId':parent,'type':'ACTIVITY_TYPE_CREATE_ORGANIZATION_V2','status':'ACTIVITY_STATUS_COMPLETED','createdAt':{'seconds':str(old_epoch-10)}}]
        compact=lambda v:json.dumps(v,sort_keys=True,separators=(',',':'))
        doc=compact(activities)
        clearance={'legacy_clearance_version':1,'provider_parent':parent,'observed_epoch':epoch,'provider_epoch':epoch,'provider_date_header':formatdate(epoch,usegmt=True),'complete_activity_inventory':True,'complete_child_inventory':True,'all_original_cases_reconciled':True,'before_child_ids':[],'original_cases':cases,'activities_document':doc,'activities_sha256':h(doc),'original_key_checks':old_keys,'new_browser_key_missing':True,'parent_had_no_allow_policy':True,'reusable_provider_permission_added':False}
        scope_values,scope_statement=scope(retained,key,reg,issued_epoch=epoch,expires_epoch=epoch+600,clearance_document=compact(clearance),clearance_sha256=h(compact(clearance)))
        as_role(operator,scope_statement)
        sid=scope_values['id']
        gate=lambda scope_id=sid,enrollment_id=retained,organization=org,customer=owner,provider=parent,until=expiry:"SELECT native_browser_legacy_clearance("+','.join(q(v) for v in [scope_id,enrollment_id,organization,customer,provider,until])+"::timestamptz);"
        assert text(gate())=='f';fact('legacy_scope_must_close_without_any_native_dispatch')
        as_role(operator,"UPDATE native_browser_oneoff_scopes SET state='expired',closed_at=clock_timestamp() WHERE id="+q(sid)+";")
        assert as_role(provisioner,gate()).stdout.strip()==b't';fact('fresh_exact_closed_founder_clearance_is_admissible')
        for label,gate_args in [('wrong_scope',{'scope_id':str(uuid.uuid4())}),('wrong_enrollment',{'enrollment_id':str(uuid.uuid4())}),('wrong_owner',{'customer':str(uuid.uuid4())}),('wrong_org',{'organization':str(uuid.uuid4())}),('wrong_parent',{'provider':str(uuid.uuid4())}),('beyond_original_expiry',{'until':(datetime.now(timezone.utc)+timedelta(minutes=14)).isoformat()})]:
            assert as_role(provisioner,gate(**gate_args)).stdout.strip()==b'f';fact('legacy_clearance_rejects_'+label)
        fresh={k:clearance[k] for k in ['provider_parent','observed_epoch','provider_epoch','provider_date_header','before_child_ids','original_cases','original_key_checks','complete_activity_inventory','complete_child_inventory','all_original_cases_reconciled','new_browser_key_missing','activities_document']}
        fresh.update(scope_id=sid,scope_clearance_sha256=h(compact(clearance)))
        def legacy_dispatch(proof,**changes):
            raw=compact(proof) if proof is not None else None
            return dispatch(founder,legacy_clearance_scope_id=sid,legacy_recheck_document=raw,legacy_recheck_sha256=h(raw) if raw is not None else None,**changes)
        _,bad=dispatch(founder);denied_role('legacy_history_still_blocks_without_explicit_scope',provisioner,bad)
        _,bad=legacy_dispatch(None);denied_role('legacy_scope_cannot_omit_fresh_provider_evidence',provisioner,bad)
        for label,field,value in [('stale','observed_epoch',epoch-61),('missing_clock','provider_date_header',None),('invalid_nonempty_clock','provider_date_header','not an HTTP date'),('wrong_old_tuple','original_cases',[]),('changed_children','before_child_ids',[str(uuid.uuid4())]),('old_key_found','original_key_checks',[]),('new_key_found','new_browser_key_missing',False),('incomplete_inventory','activities_document','[]'),('unknown_creation','activities_document',compact([{'id':str(uuid.uuid4()),'organizationId':parent,'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V9','status':'ACTIVITY_STATUS_COMPLETED'}]))]:
            changed=dict(fresh);changed[field]=value;_,bad=legacy_dispatch(changed)
            denied_role('legacy_fresh_recheck_rejects_'+label,provisioner,bad)
        _,bad=legacy_dispatch(fresh,maximum_creations=2);denied_role('legacy_scope_has_exactly_one_creation_budget',provisioner,bad)
        _,one=legacy_dispatch(fresh);_,two=legacy_dispatch(fresh)
        with ThreadPoolExecutor(max_workers=2) as workers:out=list(workers.map(lambda s:as_role(provisioner,'BEGIN;'+s+'SELECT pg_sleep(0.1);COMMIT;',False),[one,two]))
        assert sum(r.returncode==0 for r in out)==1;fact('legacy_clearance_allows_exactly_one_durable_concurrent_dispatch')
        assert text("SELECT count(*) FROM native_browser_provisioner_dispatches WHERE organization_id="+q(org)+";")=='1'
        assert text("SELECT state||'|'||dispatch_attempts::text FROM native_browser_oneoff_scopes WHERE id="+q(sid)+";")=='expired|0'
        assert historical==text("SELECT jsonb_agg(to_jsonb(g) ORDER BY id)::text FROM turnkey_oneoff_creations g WHERE organization_id="+q(org)+";")
        fact('legacy_acceptance_preserves_every_original_unknown_guard_and_unused_scope')
'''
