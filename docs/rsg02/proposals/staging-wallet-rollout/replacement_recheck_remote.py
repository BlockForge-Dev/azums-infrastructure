"""One read-only staging metadata inventory; no secret-file reads or writes."""
import datetime,json,subprocess

def run(args):
    value=subprocess.run(args,capture_output=True,timeout=15)
    if value.returncode:raise RuntimeError('bounded metadata read failed')
    return value.stdout

def inspect(service):
    obj=json.loads(run(['docker','inspect','azums-staging-'+service+'-1']))[0]
    labels=obj['Config'].get('Labels',{})
    assert labels.get('com.docker.compose.project')=='azums-staging'
    assert labels.get('com.docker.compose.service')==service
    mounts=[entry['Destination'] for entry in obj.get('Mounts',[])]
    env=dict(entry.split('=',1) for entry in obj['Config'].get('Env',[]) if '=' in entry)
    return {'image':obj['Image'],'running':obj['State']['Running'],
        'has_manual_scope':any('manual-wallet-scope' in path for path in mounts),
        'has_privileged_mount':any(any(word in path for word in ('operator','migrator','turnkey','alchemy','paystack')) for path in mounts),
        'financial_dispatch_enabled':env.get('AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED')=='true',
        'paystack_enabled':env.get('AZUMS_PAYSTACK_ENABLED')=='true'}

def read(statement):
    assert statement.lstrip().startswith('SELECT ')
    raw=run(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=5000 -c lock_timeout=2000',
        'azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',statement])
    return json.loads(raw)

def main():
    services={name:inspect(name) for name in ('api','web','presentation','postgres','payment-worker','native-observer','mailer')}
    metadata=read("SELECT json_build_object('migrations',(SELECT count(*) FROM _sqlx_migrations WHERE success),'latest_migration',(SELECT max(version) FROM _sqlx_migrations),'original_guard',(SELECT json_build_object('state',state,'reservations',dispatch_attempts,'closed',closed_at IS NOT NULL) FROM turnkey_oneoff_creations WHERE id='f1577464-b68b-43c1-abc2-da162d1b7f17'),'prior_approval',(SELECT json_build_object('id',id,'expires_epoch',expires_epoch,'expired',expires_epoch<=floor(extract(epoch FROM clock_timestamp()))) FROM turnkey_continuation_approvals WHERE id='9b09c17c-2917-4a42-9f94-0e66b80e374a'),'prior_candidate_enrollments',(SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id='ca25da64-0a28-4d4c-91d6-fcd2b32d3670'),'prior_candidate_guards',(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='ca25da64-0a28-4d4c-91d6-fcd2b32d3670'),'founder_wallets',(SELECT count(*) FROM native_wallet_accounts WHERE organization_id='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'),'replacement_table_present',to_regclass('public.turnkey_preparation_abandonments') IS NOT NULL,'runtime_can_insert_continuations',has_table_privilege('azums_staging_runtime','public.turnkey_continuation_approvals','INSERT'),'operator_can_insert_continuations',has_table_privilege('azums_staging_wallet_operator','public.turnkey_continuation_approvals','INSERT'),'security_definer_count',(SELECT count(*) FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.prosecdef));")
    api=services['api']
    authority=read("SELECT json_build_object('runtime_safe',(SELECT NOT (rolsuper OR rolcreatedb OR rolcreaterole OR rolreplication OR rolbypassrls OR rolinherit) FROM pg_roles WHERE rolname='azums_staging_runtime'),'operator_safe',(SELECT NOT (rolsuper OR rolcreatedb OR rolcreaterole OR rolreplication OR rolbypassrls OR rolinherit) FROM pg_roles WHERE rolname='azums_staging_wallet_operator'),'original_review_count',(SELECT count(*) FROM turnkey_original_case_dispositions WHERE id='bdbcf0a1-c82d-41e8-a764-21cd4643a273' AND attempt_id='f1577464-b68b-43c1-abc2-da162d1b7f17' AND disposition='bounded_original_request_not_accepted'));")
    expected=(api['image']=='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'
        and api['running'] and not api['has_manual_scope'] and not api['has_privileged_mount']
        and not api['financial_dispatch_enabled'] and not api['paystack_enabled']
        and metadata['migrations']==metadata['latest_migration']==68
        and metadata['original_guard']=={'state':'unknown','reservations':1,'closed':True}
        and metadata['prior_approval'] is not None and metadata['prior_approval']['expired']
        and metadata['prior_candidate_enrollments']==metadata['prior_candidate_guards']==metadata['founder_wallets']==0
        and not metadata['replacement_table_present'] and not metadata['runtime_can_insert_continuations']
        and metadata['operator_can_insert_continuations'] and metadata['security_definer_count']==0
        and all(not services[name]['running'] for name in ('payment-worker','native-observer','mailer'))
        and all(services[name]['running'] for name in ('web','presentation','postgres'))
        and all(services[name]['image']=='sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0' for name in ('web','presentation'))
        and authority=={'runtime_safe':True,'operator_safe':True,'original_review_count':1})
    print(json.dumps({'status':'PASS_READONLY_BASELINE' if expected else 'HOLD_UNEXPECTED_STAGING_STATE',
        'observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'services':services,'metadata':metadata,'authority':authority,
        'provider_requests':0,'database_writes':0,'service_changes':0,'secret_values_returned':False}),flush=True)

if __name__=='__main__':main()
