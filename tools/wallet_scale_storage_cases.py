"""Additive scale fixture for the retained disposable PostgreSQL harness."""

CASES = r'''
        before78 = snapshot()
        sql('BEGIN;'+migrations[77].read_text(encoding='utf-8')+'COMMIT;')
        after78 = snapshot()
        assert all(after78.get(table)==data for table,data in before78.items())
        fact('migration78_preserves_every_earlier_journal_row')
        sql((ROOT/'infra/rsg02/staging-runtime-tables.sql').read_text(encoding='utf-8'))
        sql((ROOT/'infra/rsg02/wallet-scale-grants.sql').read_text(encoding='utf-8'))

        def identifier(): return str(uuid.uuid4())
        def insert_row(table, fields):
            return 'INSERT INTO '+table+'('+','.join(fields)+') VALUES('+','.join(q(x) for x in fields.values())+');'
        def scale_tenant(capacity, provider_cap=None):
            tenant, actor, limit = [identifier() for _ in range(3)]
            sql(insert_row('organizations',{'id':tenant,'name':'Scale fixture '+tenant})
                +insert_row('iam_users',{'id':actor,'email':actor+'@fixture.invalid','display_name':'Scale fixture','password_hash':'placeholder','email_verified':'true','mfa_cipher':'\x01'})
                +insert_row('iam_memberships',{'organization_id':tenant,'user_id':actor,'role':'developer','active':'true'})
                +'INSERT INTO native_wallet_scale_limits VALUES('+q(limit)+','+q(tenant)+",clock_timestamp()-interval '1 minute',clock_timestamp()+interval '4 hours',"+str(capacity)+','+str(provider_cap or capacity)+');')
            return tenant,actor,limit
        budget = identifier()
        budget_sql = 'INSERT INTO native_wallet_scale_provider_budgets VALUES('+q(budget)+",clock_timestamp()-interval '1 minute',clock_timestamp()+interval '4 hours',1707);"
        denied_role('runtime_cannot_grant_provider_budget',runtime,budget_sql)
        denied_role('provisioner_cannot_grant_provider_budget',provisioner,budget_sql)
        sql(budget_sql)
        denied('provider_budget_windows_cannot_overlap',budget_sql.replace(budget,identifier()))
        tenant = scale_tenant(104)
        _, legacy_unrelated = enrollment(organization=tenant[0],creator=tenant[1],method='passkey')
        as_role(runtime,legacy_unrelated)
        extra_tenant = scale_tenant(3,2)
        rival_tenant = scale_tenant(3)
        fourth_tenant = scale_tenant(5)
        def batch_for(subject):
            organization, actor, _ = subject
            batch = identifier()
            return batch,insert_row('native_wallet_scale_batches',{'id':batch,'organization_id':organization,'actor_id':actor,'idempotency_hash':h('idem'+batch),'request_sha256':h('request'+batch)})
        def make_job(subject, batch, kind='customer_owned', key=None, credential_seconds=899):
            organization, _, limit = subject
            job_id = identifier()
            values = dict(id=job_id,organization_id=organization,batch_id=batch,ownership_kind=kind,
                customer_reference='scale_'+job_id.replace('-',''),public_key=key or public_key(),challenge=h('challenge'+job_id),
                limit_id=limit,provider_budget_id=budget)
            statement = 'INSERT INTO native_wallet_scale_jobs('+','.join(values)+',expires_at,credential_expires_at) SELECT '+','.join(q(x) for x in values.values())+",LEAST(l.expires_at,b.expires_at),clock_timestamp()+interval '"+str(credential_seconds)+" seconds' FROM native_wallet_scale_limits l CROSS JOIN native_wallet_scale_provider_budgets b WHERE l.id="+q(limit)+' AND b.id='+q(budget)+';'
            return values,statement

        batch, batch_sql = batch_for(tenant)
        bulk = [make_job(tenant,batch,'business_owned' if i%2==0 else 'customer_owned') for i in range(100)]
        began = time.perf_counter()
        as_role(runtime,'BEGIN;'+batch_sql+''.join(s for _,s in bulk)+'COMMIT;')
        bulk_seconds = time.perf_counter()-began
        assert text('SELECT count(*) FROM native_wallet_scale_jobs WHERE batch_id='+q(batch)+';')=='100'
        facts.append({'check':'100_wallet_reservations_with_both_holder_types','status':'PASS','elapsed_seconds':round(bulk_seconds,4),'provider_creations':0})
        denied_role('runtime_cannot_cross_tenant_actor',runtime,batch_for(tenant)[1].replace(tenant[1],extra_tenant[1]))
        ex_batch, ex_insert = batch_for(extra_tenant)
        ex_job, ex_job_sql = make_job(extra_tenant,ex_batch)
        as_role(runtime,ex_insert+ex_job_sql)
        denied_role('tenant_limit_binding_cannot_cross_tenants',runtime,make_job(extra_tenant,ex_batch)[1].replace(extra_tenant[2],tenant[2]))
        duplicate = make_job(tenant,batch)[1].replace(tenant[0],extra_tenant[0])
        denied_role('batch_binding_cannot_cross_tenants',runtime,duplicate)
        denied_role('runtime_cannot_change_admitted_job',runtime,'UPDATE native_wallet_scale_jobs SET challenge='+q(h('tamper'))+' WHERE id='+q(ex_job['id'])+';')
        denied('owner_cannot_truncate_the_scaled_job_journal','TRUNCATE native_wallet_scale_jobs CASCADE;')
        same_pending_key, loop = make_job(extra_tenant,ex_batch,key=bulk[0][0]['public_key'])
        as_role(runtime,loop)
        denied_role('tenant_provider_budget_enforced',runtime,make_job(extra_tenant,ex_batch)[1])

        first, first_sql = bulk[0]
        legacy_same_reference = enrollment(organization=tenant[0],creator=tenant[1],method='passkey',customer_reference=first['customer_reference'])[1]
        denied_role('legacy_enrollment_cannot_take_reserved_wallet_reference',runtime,legacy_same_reference)
        def proof_sent(job, subject, purpose='AZUMS_WALLET_PROVISIONING_V1'):
            organization, actor, _ = subject
            raw = json.dumps({
                'purpose':purpose,'organization_id':organization,'job_id':job['id'],
                'customer_reference':job['customer_reference'],'ownership_kind':job['ownership_kind'],
                'public_key':job['public_key'],'challenge':job['challenge']}, separators=(',',':'))
            compressed = ('03' if job['public_key'][-1] in '13579bdf' else '02')+job['public_key'][2:66]
            fields = dict(id=job['id'],organization_id=organization,created_by=actor,environment='staging',
                customer_reference=job['customer_reference'],idempotency_hash=h(job['id']+'idem'),request_sha256=h(job['id']+'request'),
                challenge=job['challenge'],expected_origin='https://fixture.invalid',state='awaiting_credential',authorization_method='browser_key',
                browser_provisioning_method='scaled_browser',browser_public_key=job['public_key'])
            native_insert = insert_row('native_wallet_enrollments',fields).replace(') VALUES(', ',expires_at) SELECT ').removesuffix(');')+',credential_expires_at FROM native_wallet_scale_jobs WHERE id='+q(job['id'])+';'
            native_fill = 'UPDATE native_wallet_enrollments SET state=\'awaiting_manual_approval\',credential_id='+q(compressed)+',attestation_sha256='+q(h(raw))+",attestation_cipher=decode('01','hex') WHERE id="+q(job['id'])+';'
            registration = insert_row('native_browser_wallet_registrations',dict(organization_id=organization,enrollment_id=job['id'],created_by=actor,
                public_key=job['public_key'],public_key_sha256=h(job['public_key']),registration_document=raw,registration_sha256=h(raw),proof_sha256=h(job['id']+'proof')))
            return {'compressed':compressed,'registration_sha256':h(raw)}, native_insert+native_fill+registration, native_insert
        holder, materialize, bare = proof_sent(first,tenant)
        denied_role('scaled_enrollment_cannot_commit_without_verified_holder_proof',runtime,bare)
        denied_role('scaled_proof_purpose_cannot_be_substituted',runtime,'BEGIN;'+proof_sent(first,tenant,'mismatch')[1]+'COMMIT;')
        as_role(runtime,'BEGIN;'+materialize+'COMMIT;')
        denied_role('accepted_holder_key_cannot_move_to_other_tenant',runtime,'BEGIN;'+proof_sent(same_pending_key,extra_tenant)[1]+'COMMIT;')

        second, _ = bulk[1];second_holder, second_proof, _=proof_sent(second,tenant)
        as_role(runtime,'BEGIN;'+second_proof+'COMMIT;')
        parent, service, approval = [identifier() for _ in range(3)]
        expiry=(datetime.now(timezone.utc)+timedelta(minutes=10)).isoformat()
        def dispatch_scaled(job, holder_info, cap=1, **changes):
            parameters={'subOrganizationName':'Azums browser '+job['id'],'rootQuorumThreshold':1,
             'rootUsers':[{'userName':'Customer wallet owner','apiKeys':[{'apiKeyName':'Customer browser key','publicKey':holder_info['compressed'],'curveType':'API_KEY_CURVE_P256'}],'authenticators':[],'oauthProviders':[]}],
             'disableEmailRecovery':True,'disableEmailAuth':True,'disableSmsAuth':True,'disableOtpEmailAuth':True,
             'wallet':{'walletName':'Customer wallets','accounts':[
              {'curve':'CURVE_ED25519','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/501'/0'/0'",'addressFormat':'ADDRESS_FORMAT_SOLANA'},
              {'curve':'CURVE_SECP256K1','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/60'/0'/0/0",'addressFormat':'ADDRESS_FORMAT_ETHEREUM'}]}}
            request=json.dumps(dict(type='ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',organizationId=parent,timestampMs=str(int(time.time()*1000)),parameters=parameters),separators=(',',':'))
            columns=dict(job_id=job['id'],organization_id=job['organization_id'],parent_id=parent,service_user_id=service,
                approval_id=approval,approval_sha256=h(approval),limit_id=job['limit_id'],provider_budget_id=job['provider_budget_id'],
                expires_at=expiry,maximum_creations=cap,request_document=request,request_sha256=h(request),
                public_key_sha256=h(job['public_key']),registration_sha256=holder_info['registration_sha256'])
            columns.update(changes)
            return columns,insert_row('native_wallet_scale_dispatches',columns)
        base, ready=dispatch_scaled(first,holder)
        denied_role('runtime_cannot_reserve_external_wallet_dispatch',runtime,ready)
        denied_role('dispatch_with_changed_provider_body_is_rejected',provisioner,dispatch_scaled(first,holder,request_document='{}',request_sha256=h('{}'))[1])
        sql('UPDATE iam_users SET mfa_cipher=NULL WHERE id='+q(tenant[1])+';')
        denied_role('scale_dispatch_rechecks_original_actor_mfa',provisioner,ready)
        sql("UPDATE iam_users SET mfa_cipher=decode('01','hex') WHERE id="+q(tenant[1])+";UPDATE iam_memberships SET role='auditor' WHERE organization_id="+q(tenant[0])+';')
        denied_role('scale_dispatch_blocks_original_actor_role_downgrade',provisioner,ready)
        sql("UPDATE iam_memberships SET role='developer' WHERE organization_id="+q(tenant[0])+';')
        as_role(provisioner,ready)
        denied_role('retry_cannot_create_another_external_wallet',provisioner,ready)
        denied_role('same_provider_approval_cannot_exceed_live_one_use_cap',provisioner,dispatch_scaled(second,second_holder)[1])
        denied_role('legacy_dispatch_cannot_reuse_scaled_provider_approval',provisioner,dispatch(c,approval_id=approval)[1])
        assert text('SELECT count(*) FROM native_wallet_scale_dispatches d LEFT JOIN native_wallet_scale_resolutions r USING(job_id) WHERE r.job_id IS NULL;')=='1'
        fact('one_original_dispatch_survives_without_false_connected_status')

        aid, child, wallet, root_key, sol_account, evm_account=[identifier() for _ in range(6)]
        sol_address='2'+'1'*42
        raw_evm='0x'+'Aa'*20
        proof={k:base[k] for k in ['job_id','organization_id','parent_id','service_user_id','approval_id','approval_sha256','limit_id','provider_budget_id','request_sha256','public_key_sha256','registration_sha256']}
        proof.update(owner_id=tenant[1],provider_activity=aid,provider_child=child,provider_wallet=wallet,customer_root=root_key,
          customer_exclusive_root_verified=True,platform_signing_authority_absent=True,completed_provider_creation_verified=True,
          provider_activity_sha256=h(aid),provider_identity=dict(provider_suborganization=child,provider_wallet=wallet,customer_root=root_key,
          credential_id=holder['compressed'],public_key_compressed=holder['compressed'],credential_mode='browser_p256',
          customer_exclusive_root_verified=True,recovery_overrides_absent=True,
          accounts=[dict(network='solana_devnet',provider_account_id=sol_account,address=sol_address),dict(network='base_sepolia',provider_account_id=evm_account,address=raw_evm)]))
        def resolved(value):
            raw=json.dumps(value,separators=(',',':'))
            return insert_row('native_wallet_scale_resolutions',dict(job_id=first['id'],organization_id=tenant[0],provider_activity=aid,
              provider_child=child,provider_wallet=wallet,customer_root=root_key,evidence_document=raw,evidence_sha256=h(raw)))
        attach='UPDATE native_wallet_enrollments SET state=\'connected\',provider_suborganization='+q(child)+',provider_wallet='+q(wallet)+',provider_customer_root='+q(root_key)+',provider_activity='+q(aid)+' WHERE id='+q(first['id'])+';'
        def account(network,provider_account,address):
            return insert_row('native_wallet_accounts',dict(id=identifier(),organization_id=tenant[0],enrollment_id=first['id'],environment='staging',network=network,provider_account_id=provider_account,address=address))
        sol=account('solana_devnet',sol_account,sol_address)
        evm=account('base_sepolia',evm_account,raw_evm.lower())
        denied_role('runtime_cannot_write_provider_resolution',runtime,resolved(proof))
        denied_role('scaled_resolution_without_both_accounts_is_rolled_back',provisioner,'BEGIN;'+resolved(proof)+sol+attach+'COMMIT;')
        denied_role('scaled_account_cannot_substitute_provider_address',provisioner,'BEGIN;'+resolved(proof)+account('base_sepolia',evm_account,'0x'+'3'*40)+'COMMIT;')
        invalid=dict(proof,platform_signing_authority_absent=False)
        denied_role('scaled_resolution_requires_absent_platform_signing',provisioner,'BEGIN;'+resolved(invalid)+sol+evm+attach+'COMMIT;')
        as_role(provisioner,'BEGIN;'+resolved(proof)+sol+evm+attach+'COMMIT;')
        assert text('SELECT count(*) FROM native_wallet_accounts a JOIN native_wallet_polling p ON p.wallet_id=a.id WHERE a.enrollment_id='+q(first['id'])+';')=='2'
        assert text('SELECT state FROM native_wallet_enrollments WHERE id='+q(first['id'])+';')=='connected'
        fact('original_verified_result_commits_two_canonical_accounts_and_polling')
        denied_role('runtime_cannot_read_internal_scale_provider_evidence',runtime,'SELECT evidence_document FROM native_wallet_scale_resolutions;')
        denied_role('provisioner_cannot_rewrite_an_accepted_result',provisioner,'UPDATE native_wallet_scale_resolutions SET provider_wallet='+q(identifier())+';')
        denied_role('historical_operator_cannot_write_scaled_creation',operator,ready)
        assert text("SELECT count(*) FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.prosecdef AND p.proname LIKE 'native_wallet_scale%';")=='0'
        fact('wallet_scale_adds_no_security_definer_or_signing_authority')

        first_row = ' WHERE organization_id='+q(tenant[0])+' AND id='+q(first['id'])
        second_row = ' WHERE organization_id='+q(tenant[0])+' AND id='+q(second['id'])
        quarantine = ("UPDATE native_wallet_enrollments SET state='quarantined',last_code='customer_control_changed',"
                      "updated_at=clock_timestamp()"+first_row+" AND state='connected';")
        blocked = as_role(runtime,'\n\\set VERBOSITY verbose\n'+quarantine,False)
        assert blocked.returncode!=0 and b'42501' in blocked.stderr and b'native_wallet_scale_resolutions' in blocked.stderr
        fact('schema78_reproduces_restricted_runtime_quarantine_permission_denial')
        before79 = snapshot()
        repair = migrations[78]
        assert repair.name=='0079_scaled_wallet_quarantine.sql'
        sql('BEGIN;'+repair.read_text(encoding='utf-8')+'COMMIT;')
        assert snapshot()==before79
        sql("INSERT INTO _sqlx_migrations VALUES(79,true,decode("+q(hashlib.sha384(repair.read_bytes()).hexdigest())+",'hex'));")
        fact('migration79_preserves_all_preexisting_rows')
        assert text("SELECT NOT prosecdef FROM pg_proc WHERE oid='native_wallet_scale_enrollment_guard'::regproc;")=='t'
        denied_role('quarantine_runtime_still_cannot_read_provider_identity',runtime,
                    'SELECT provider_child,provider_wallet,customer_root,provider_activity FROM native_wallet_scale_resolutions;')

        no_proof = attach.replace(q(first['id']),q(second['id']))
        rejected = as_role(provisioner,no_proof,False)
        assert rejected.returncode!=0 and b'verified scaled wallet resolution required' in rejected.stderr
        fact('migration79_provisioner_still_cannot_connect_without_original_resolution')
        denied_role('pending_wallet_cannot_acquire_a_provider_identity',runtime,
                    'UPDATE native_wallet_enrollments SET provider_wallet='+q(wallet)+second_row+';')
        denied_role('pending_wallet_cannot_be_quarantined',runtime,
                    "UPDATE native_wallet_enrollments SET state='quarantined'"+second_row+';')

        retained = snapshot()
        identity = ("SELECT to_jsonb(e)-ARRAY['state','last_code','updated_at'] FROM native_wallet_enrollments e"+first_row+';')
        retained_identity = text(identity)
        as_role(runtime,quarantine)
        assert text("SELECT state||'|'||last_code FROM native_wallet_enrollments"+first_row+';')=='quarantined|customer_control_changed'
        assert text(identity)==retained_identity
        after_quarantine = snapshot()
        assert {k:v for k,v in after_quarantine.items() if k!='native_wallet_enrollments'}=={k:v for k,v in retained.items() if k!='native_wallet_enrollments'}
        fact('migration79_runtime_quarantines_and_preserves_provider_evidence_accounts_and_polling')
        denied_role('quarantined_wallet_cannot_reconnect',provisioner,
                    "UPDATE native_wallet_enrollments SET state='connected'"+first_row+';')
        denied_role('quarantined_wallet_provider_identity_is_immutable',runtime,
                    'UPDATE native_wallet_enrollments SET provider_wallet='+q(identifier())+first_row+';')

        def solana_fixture_address(job_id):
            alphabet='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
            raw=hashlib.sha256(job_id.encode()).digest()
            leading=len(raw)-len(raw.lstrip(b'\x00'))
            value=int.from_bytes(raw,'big');encoded=[]
            while value:
                value,digit=divmod(value,58);encoded.append(alphabet[digit])
            return '1'*leading+''.join(reversed(encoded))

        def cohort_resolution(job, subject, keys, original):
            organization, actor, _=subject
            activity, child_id, wallet_id, root_id, sol_id, evm_id=[identifier() for _ in range(6)]
            wallets=[dict(network='solana_devnet',provider_account_id=sol_id,address=solana_fixture_address(job['id'])),
                     dict(network='base_sepolia',provider_account_id=evm_id,address='0x'+h(job['id'])[:40])]
            evidence={k:original[k] for k in ['job_id','organization_id','parent_id','service_user_id','approval_id','approval_sha256','limit_id','provider_budget_id','request_sha256','registration_sha256','public_key_sha256']}
            evidence.update(owner_id=actor,provider_activity=activity,provider_child=child_id,provider_wallet=wallet_id,customer_root=root_id,
             customer_exclusive_root_verified=True,platform_signing_authority_absent=True,completed_provider_creation_verified=True,
             provider_activity_sha256=h(activity),provider_identity=dict(provider_suborganization=child_id,provider_wallet=wallet_id,
             customer_root=root_id,credential_id=keys['compressed'],public_key_compressed=keys['compressed'],credential_mode='browser_p256',
             customer_exclusive_root_verified=True,recovery_overrides_absent=True,accounts=wallets))
            document=json.dumps(evidence,separators=(',',':'))
            recorded=insert_row('native_wallet_scale_resolutions',dict(job_id=job['id'],organization_id=organization,provider_activity=activity,
                provider_child=child_id,provider_wallet=wallet_id,customer_root=root_id,evidence_document=document,evidence_sha256=h(document)))
            accounts=''.join(insert_row('native_wallet_accounts',dict(id=identifier(),organization_id=organization,
                enrollment_id=job['id'],environment='staging',**account)) for account in wallets)
            connected='UPDATE native_wallet_enrollments SET state=\'connected\',provider_suborganization='+q(child_id)+',provider_wallet='+q(wallet_id)+',provider_customer_root='+q(root_id)+',provider_activity='+q(activity)+' WHERE id='+q(job['id'])+';'
            return recorded+accounts+connected

        for count in (100,500,1000):
            subject=scale_tenant(count)
            cohort_batch,cohort_insert=batch_for(subject)
            prepared=[make_job(subject,cohort_batch,'business_owned' if i%2==0 else 'customer_owned') for i in range(count)]
            elapsed={}
            began=time.perf_counter()
            as_role(runtime,'BEGIN;'+cohort_insert+''.join(statement for _,statement in prepared)+'COMMIT;')
            elapsed['admission_seconds']=time.perf_counter()-began
            for offset in range(0,count,100):
                chunk=[job for job,_ in prepared[offset:offset+100]]
                proofs=[proof_sent(job,subject) for job in chunk]
                began=time.perf_counter()
                as_role(runtime,'BEGIN;'+''.join(statement for _,statement,_ in proofs)+'COMMIT;')
                elapsed['holder_materialization_seconds']=elapsed.get('holder_materialization_seconds',0)+time.perf_counter()-began
                dispatches=[]
                for group in range(0,len(chunk),20):
                    synthetic_approval=identifier()
                    dispatches.extend(dispatch_scaled(job,keys,cap=20,approval_id=synthetic_approval,approval_sha256=h(synthetic_approval))
                        for job,(keys,_,_) in zip(chunk[group:group+20],proofs[group:group+20]))
                began=time.perf_counter()
                as_role(provisioner,'BEGIN;'+''.join(statement for _,statement in dispatches)+'COMMIT;')
                elapsed['dispatch_journal_seconds']=elapsed.get('dispatch_journal_seconds',0)+time.perf_counter()-began
                resolutions=[cohort_resolution(job,subject,keys,original)for job,(keys,_,_),(original,_) in zip(chunk,proofs,dispatches)]
                began=time.perf_counter()
                as_role(provisioner,'BEGIN;'+''.join(resolutions)+'COMMIT;')
                elapsed['resolution_journal_seconds']=elapsed.get('resolution_journal_seconds',0)+time.perf_counter()-began
            scoped=q(subject[0]);target=q(cohort_batch)
            result=json.loads(text('SELECT json_build_object(\'jobs\',(SELECT count(*) FROM native_wallet_scale_jobs WHERE batch_id='+target+'), '
                '\'dispatches\',(SELECT count(*) FROM native_wallet_scale_dispatches WHERE organization_id='+scoped+'), '
                '\'resolved\',(SELECT count(*) FROM native_wallet_scale_resolutions WHERE organization_id='+scoped+'), '
                '\'connected\',(SELECT count(*) FROM native_wallet_enrollments WHERE organization_id='+scoped+' AND state=\'connected\'), '
                '\'accounts\',(SELECT count(*) FROM native_wallet_accounts WHERE organization_id='+scoped+'), '
                '\'polling\',(SELECT count(*) FROM native_wallet_polling WHERE organization_id='+scoped+'));'))
            assert result=={'jobs':count,'dispatches':count,'resolved':count,'connected':count,'accounts':2*count,'polling':2*count}
            facts.append({'check':'wallet_scale_complete_storage_cohort','status':'PASS','counts':result,
                'elapsed_seconds':{phase:round(duration,4) for phase,duration in elapsed.items()},'provider_creations':0})
            denied_role('completed_accounts_single_wallet_capacity_'+str(count),runtime,make_job(subject,cohort_batch)[1])

        rival_batch,rival_insert=batch_for(rival_tenant)
        other_batch,other_insert=batch_for(fourth_tenant)
        as_role(runtime,rival_insert+other_insert)
        contested=[make_job(subject, batch_id)[1]
            for subject,batch_id in [(rival_tenant,rival_batch)]*3+[(fourth_tenant,other_batch)]*5]
        with ThreadPoolExecutor(max_workers=4) as workers:
            outcomes=list(workers.map(lambda s:as_role(runtime,'BEGIN;'+s+'SELECT pg_sleep(0.02);COMMIT;',False),contested))
        assert sum(result.returncode==0 for result in outcomes)==5
        assert text('SELECT count(*) FROM native_wallet_scale_jobs WHERE provider_budget_id='+q(budget)+';')=='1707'
        fact('global_budget_is_atomic_across_two_tenants_and_eight_contenders')
'''
