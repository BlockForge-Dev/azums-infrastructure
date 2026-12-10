"""Isolated synthetic SQL acceptance for migration75; no provider/VPS access.

The fixture supplies public metadata and a non-secret placeholder cipher only.
It does not prove ECDSA possession, provider creation or customer ownership.
Run with --execute; defaults to inert. Uses only a disposable, networkless PG.
"""
import argparse,hashlib,json,os,secrets,shutil,socket,subprocess,time,uuid
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.hazmat.primitives.serialization import Encoding,PublicFormat

ROOT=Path(__file__).resolve().parents[1]
PG='postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'

def h(value):return hashlib.sha256(value.encode()).hexdigest()
def q(value):return 'NULL' if value is None else "'"+str(value).replace("'","''")+"'"
def public_key():return ec.generate_private_key(ec.SECP256R1()).public_key().public_bytes(Encoding.X962,PublicFormat.UncompressedPoint).hex()


def main():
    parser=argparse.ArgumentParser();parser.add_argument('--execute',action='store_true');parser.add_argument('--native',action='store_true');args=parser.parse_args()
    if not args.execute:print(json.dumps({'status':'INERT_ISOLATED_BROWSER_KEY_SQL_ONLY','provider_requests':0}));return
    folder=ROOT/'.local/rsg02'/('browser-key-storage-'+uuid.uuid4().hex[:10]);folder.mkdir(parents=True)
    name='azums-browser-key-storage-'+uuid.uuid4().hex[:10];database='browser_key_fixture';admin='fixture_dba'
    facts=[];created=False;status='FAIL_ISOLATED_BROWSER_KEY_SQL';deadline=time.monotonic()+300
    native_process=None;native_log=None;native_data=folder/'postgres-data';native_port=None
    bin_dir=Path(shutil.which('postgres') or '').parent
    allowed={'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','PATH','LOCALAPPDATA','APPDATA','USERPROFILE'}
    native_env={k:v for k,v in os.environ.items() if k.upper() in allowed};native_env.update(PGCONNECT_TIMEOUT='2',PGCLIENTENCODING='UTF8')
    org,other_org,owner,other_owner=[str(uuid.uuid4()) for _ in range(4)]
    def run(command,check=True,**kw):
        result=subprocess.run(command,capture_output=True,timeout=min(60,max(1,deadline-time.monotonic())),**kw)
        if check and result.returncode:
            (folder/'failure.stderr').write_bytes(result.stderr);raise RuntimeError('Isolated SQL check failed; fixture diagnostics retained')
        return result
    def sql(statement,check=True):
        command=([str(bin_dir/'psql.exe'),'-h','127.0.0.1','-p',str(native_port)] if args.native else ['docker','exec','-i',name,'psql'])+['-XqAt','-v','ON_ERROR_STOP=1','-U',admin,'-d',database]
        return run(command,input=statement.encode(),check=check,**({'env':native_env} if args.native else {}))
    def text(statement):return sql(statement).stdout.decode().strip()
    def fact(label):facts.append({'check':label,'status':'PASS'})
    def denied(label,statement):
        result=sql(statement,False);assert result.returncode!=0,label
        (folder/(label+'.stderr')).write_bytes(result.stderr);fact(label)
    def snapshot():
        return json.loads(text("CREATE TEMP TABLE before75(name text,n bigint,h text); DO $$ DECLARE t text; BEGIN FOR t IN SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename LOOP EXECUTE format($q$INSERT INTO before75 SELECT %L,count(*),encode(sha256(convert_to(COALESCE(string_agg((CASE WHEN %L='native_wallet_enrollments' THEN to_jsonb(x)-ARRAY['authorization_method','browser_public_key'] ELSE to_jsonb(x) END)::text,E'\\n' ORDER BY (CASE WHEN %L='native_wallet_enrollments' THEN to_jsonb(x)-ARRAY['authorization_method','browser_public_key'] ELSE to_jsonb(x) END)::text COLLATE \"C\"),''),'UTF8')),'hex') FROM public.%I x$q$,t,t,t,t);END LOOP;END $$;SELECT json_object_agg(name,json_build_object('rows',n,'sha256',h)) FROM before75;"))
    def enrollment(key=None,method='browser_key',organization=None,creator=None,**overrides):
        ident=str(uuid.uuid4());values={'id':ident,'organization_id':organization or org,'created_by':creator or owner,'environment':'staging','customer_reference':'fixture_'+ident.replace('-',''),'idempotency_hash':h(ident+'i'),'request_sha256':h(ident+'r'),'challenge':h(ident+'c'),'expected_origin':'https://fixture.invalid','state':'awaiting_credential','authorization_method':method,'browser_public_key':key};values.update(overrides)
        return ident,"INSERT INTO native_wallet_enrollments("+','.join(values)+") VALUES("+','.join(q(v) for v in values.values())+");"
    def registration(ident,key,creator=None,organization=None,**overrides):
        document=json.dumps({'purpose':'AZUMS_BROWSER_KEY_REGISTRATION_V1','enrollment_id':ident,'org_id':organization or org,'user_id':creator or owner,'origin':'https://fixture.invalid','public_key':key,'challenge':h(ident)},sort_keys=True,separators=(',',':'))
        fields={'organization_id':organization or org,'enrollment_id':ident,'created_by':creator or owner,'public_key':key,'public_key_sha256':h(key),'registration_document':document,'registration_sha256':h(document),'proof_sha256':h('isolated public proof digest'+ident)};fields.update(overrides)
        return fields,"INSERT INTO native_browser_wallet_registrations("+','.join(fields)+") VALUES("+','.join(q(v) for v in fields.values())+");"
    def prepare_registration(ident,key,document_sha):
        compressed=('03' if key[-1] in '13579bdf' else '02')+key[2:66]
        sql("UPDATE native_wallet_enrollments SET credential_id="+q(compressed)+",attestation_sha256="+q(document_sha)+",attestation_cipher=decode('01','hex') WHERE id="+q(ident)+";")
    def connect(ident):
        approval,policy=[str(uuid.uuid4()) for _ in range(2)]
        sql("INSERT INTO native_provisioning_approvals(id,environment,document_sha256,provider_parent,provider_policy,issued_epoch,expires_epoch,maximum_creations) VALUES("+q(approval)+",'staging',"+q(h(approval))+","+q(str(uuid.uuid4()))+","+q(policy)+",floor(extract(epoch FROM clock_timestamp()))::bigint,floor(extract(epoch FROM clock_timestamp()))::bigint+600,1);UPDATE native_wallet_enrollments SET approval_id="+q(approval)+",state='dispatching',dispatch_attempts=1 WHERE id="+q(ident)+";UPDATE native_wallet_enrollments SET state='connected',provider_suborganization="+q(str(uuid.uuid4()))+",provider_wallet="+q(str(uuid.uuid4()))+",provider_customer_root="+q(str(uuid.uuid4()))+" WHERE id="+q(ident)+";")
        wallet=str(uuid.uuid4());sql("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES("+q(wallet)+","+q(org)+","+q(ident)+",'staging','solana_devnet',"+q(str(uuid.uuid4()))+","+q('fixture_'+wallet)+");");return wallet
    def request(ident,wallet,key,registration_sha,creator=None,expired=False):
        rid=str(uuid.uuid4());raw=json.dumps({'fixture_request':rid});dates=",created_at,expires_at" if expired else '';datevalues=",clock_timestamp()-interval '10 minutes',clock_timestamp()-interval '9 minutes'" if expired else ''
        sql("INSERT INTO native_wallet_ownership_requests(id,organization_id,enrollment_id,wallet_id,created_by,idempotency_hash,original_body,body_sha256,registration_sha256,public_key_sha256"+dates+") VALUES("+','.join(q(v) for v in [rid,org,ident,wallet,creator or owner,h(rid),raw,h(raw),registration_sha,h(key)])+datevalues+");");return rid
    def proof(rid,ident,key,**overrides):
        values={'request_id':rid,'organization_id':org,'enrollment_id':ident,'public_key_sha256':h(key),'assertion_sha256':h('isolated assertion digest'+rid)};values.update(overrides)
        return "INSERT INTO native_browser_wallet_ownership_proofs("+','.join(values)+") VALUES("+','.join(q(v) for v in values.values())+");"
    try:
        if args.native:
            assert (bin_dir/'initdb.exe').is_file() and shutil.disk_usage(ROOT).free>256*2**20
            assert native_data.resolve().is_relative_to((ROOT/'.local/rsg02').resolve()) and not native_data.exists()
            version=run([str(bin_dir/'psql.exe'),'--version']).stdout.decode();assert 'PostgreSQL) 17.' in version
            run([str(bin_dir/'initdb.exe'),'-D',str(native_data),'-U',admin,'--auth-local=trust','--auth-host=trust','--no-locale','--encoding=UTF8','--no-instructions'],env=native_env)
            with socket.socket() as address:address.bind(('127.0.0.1',0));native_port=address.getsockname()[1]
            native_log=(folder/'postgres-server.log').open('wb')
            command=[str(bin_dir/'postgres.exe'),'-D',str(native_data),'-h','127.0.0.1','-p',str(native_port),'-c','max_connections=8','-c','shared_buffers=16MB','-c','work_mem=1MB','-c','maintenance_work_mem=16MB','-c','max_wal_size=64MB','-c','min_wal_size=32MB','-c','temp_file_limit=65536']
            native_process=subprocess.Popen(command,cwd=folder,env=native_env,stdin=subprocess.DEVNULL,stdout=native_log,stderr=subprocess.STDOUT,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            for _ in range(100):
                assert native_process.poll() is None,'Owned isolated postmaster stopped during startup'
                ready=run([str(bin_dir/'pg_isready.exe'),'-h','127.0.0.1','-p',str(native_port),'-U',admin,'-d','postgres'],False,env=native_env)
                if ready.returncode==0:break
                time.sleep(.2)
            else:raise TimeoutError('Native isolated PostgreSQL startup deadline')
            run([str(bin_dir/'createdb.exe'),'-h','127.0.0.1','-p',str(native_port),'-U',admin,database],env=native_env)
        else:
            run(['docker','image','inspect',PG])
            env={**os.environ,'POSTGRES_PASSWORD':secrets.token_hex(32)}
            run(['docker','run','--pull=never','-d','--name',name,'--network','none','--read-only','--memory','1g','--cpus','1','--pids-limit','128','--label','azums.test=browser-key-storage','--tmpfs','/var/lib/postgresql/data:rw,nosuid,size=2147483648','--tmpfs','/var/run/postgresql:rw,size=4m','--tmpfs','/tmp:rw,size=16m','-e','POSTGRES_PASSWORD','-e','POSTGRES_USER='+admin,'-e','POSTGRES_DB='+database,PG],env=env);created=True
            for _ in range(100):
                ready=run(['docker','exec',name,'pg_isready','-U',admin,'-d',database],False);logs=run(['docker','logs',name],False)
                if ready.returncode==0 and b'PostgreSQL init process complete' in logs.stdout+logs.stderr:break
                time.sleep(.2)
            else:raise TimeoutError('Isolated PostgreSQL startup deadline')
        migrations=sorted((ROOT/'migrations').glob('*.sql'));assert len(migrations)==75
        sql('BEGIN;'+''.join(p.read_text() for p in migrations[:74])+'COMMIT;')
        sql("INSERT INTO organizations(id,name) VALUES("+q(org)+",'isolated A'),("+q(other_org)+",'isolated B');INSERT INTO iam_users(id,email,display_name,password_hash) VALUES("+q(owner)+",'owner-a@example.invalid','fixture A','not-a-password'),("+q(other_owner)+",'owner-b@example.invalid','fixture B','not-a-password');")
        legacy=str(uuid.uuid4());sql("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state) VALUES("+','.join(q(v) for v in [legacy,org,owner,'staging','legacy_fixture',h(legacy),h(legacy+'r'),h(legacy+'c'),'https://fixture.invalid','awaiting_credential'])+");")
        before=snapshot();guard=text("SELECT pg_get_functiondef('native_enrollment_guard'::regproc);")
        sql('BEGIN;'+migrations[74].read_text()+'COMMIT;');after=snapshot()
        assert all(after.get(table)==value for table,value in before.items());assert guard==text("SELECT pg_get_functiondef('native_enrollment_guard'::regproc);")
        fact('all_original_table_rows_and_enrollment_guard_definition_unchanged')
        assert text("SELECT authorization_method||'|'||(browser_public_key IS NULL)::text FROM native_wallet_enrollments WHERE id="+q(legacy)+";")=='passkey|true';fact('legacy_default_is_explicit_passkey_without_rewriting_old_context')
        sql("UPDATE native_wallet_enrollments SET state='expired' WHERE id="+q(legacy)+";");fact('legacy_transition_still_enforced_by_unchanged_guard')
        key=public_key();ident,insert=enrollment(key);sql(insert)
        for label,k,mode in [('missing_browser_key',None,'browser_key'),('invalid_authorization_method',None,'none'),('passkey_with_browser_key',key,'passkey'),('uppercase_browser_key',key.upper(),'browser_key'),('compressed_instead_of_hex65',key[:66],'browser_key')]:
            _,statement=enrollment(k,method=mode);denied(label,statement)
        denied('enrollment_browser_key_is_immutable',"UPDATE native_wallet_enrollments SET browser_public_key="+q(public_key())+" WHERE id="+q(ident)+";")
        denied('legacy_method_is_immutable',"UPDATE native_wallet_enrollments SET authorization_method='browser_key',browser_public_key="+q(public_key())+" WHERE id="+q(legacy)+";")
        pending,statement=enrollment(key);sql(statement);fact('unproved_public_keys_do_not_reserve_unique_registration')
        reg,statement=registration(ident,key);denied('registration_requires_original_credential_and_public_envelope',statement)
        prepare_registration(ident,key,reg['registration_sha256'])
        for label,overrides in [('wrong_registration_creator',{'created_by':other_owner}),('wrong_registration_tenant',{'organization_id':other_org}),('wrong_registration_key',{'public_key':public_key()}),('wrong_public_key_digest',{'public_key_sha256':h('wrong')}),('wrong_registration_digest',{'registration_sha256':h('wrong')}),('uppercase_proof_digest',{'proof_sha256':'A'*64})]:
            _,bad=registration(ident,key,**overrides);denied(label,bad)
        sql(statement);fact('verified_registration_accepts_exact_original_public_context')
        denied('only_proved_registration_can_claim_public_key',"UPDATE native_wallet_enrollments SET credential_id="+q(('03' if key[-1] in '13579bdf' else '02')+key[2:66])+",attestation_sha256="+q(reg['registration_sha256'])+",attestation_cipher=decode('01','hex') WHERE id="+q(pending)+";")
        for label,statement in [('registration_update',"UPDATE native_browser_wallet_registrations SET proof_sha256="+q(h('replacement'))+";"),('registration_delete','DELETE FROM native_browser_wallet_registrations;'),('registration_truncate','TRUNCATE native_browser_wallet_registrations CASCADE;')]:denied(label,statement)
        wallet=connect(ident)
        other_key=public_key();other_enrollment,statement=enrollment(other_key);sql(statement);other_reg,_=registration(other_enrollment,other_key);prepare_registration(other_enrollment,other_key,other_reg['registration_sha256']);other_wallet=connect(other_enrollment)
        for label,rid,override in [('proof_wrong_creator',request(ident,wallet,key,reg['registration_sha256'],creator=other_owner),{}),('proof_wrong_registration',request(ident,wallet,key,h('wrong')),{}),('proof_wrong_wallet_enrollment',request(ident,other_wallet,key,reg['registration_sha256']),{}),('proof_expired_request',request(ident,wallet,key,reg['registration_sha256'],expired=True),{}),('proof_wrong_tenant',request(ident,wallet,key,reg['registration_sha256']),{'organization_id':other_org}),('proof_wrong_key',request(ident,wallet,key,reg['registration_sha256']),{'public_key_sha256':h(other_key)}),('proof_noncanonical_digest',request(ident,wallet,key,reg['registration_sha256']),{'assertion_sha256':'A'*64}),('proof_future_time',request(ident,wallet,key,reg['registration_sha256']),{'verified_at':'2100-01-01T00:00:00Z'})]:denied(label,proof(rid,ident,key,**override))
        rid=request(ident,wallet,key,reg['registration_sha256']);statement=proof(rid,ident,key);sql(statement);fact('exact_live_wallet_ownership_proof_accepted_without_authenticator_counter')
        denied('proof_duplicate_request_is_not_a_second_proof',statement)
        for label,statement in [('proof_update',"UPDATE native_browser_wallet_ownership_proofs SET assertion_sha256="+q(h('replacement'))+";"),('proof_delete','DELETE FROM native_browser_wallet_ownership_proofs;'),('proof_truncate','TRUNCATE native_browser_wallet_ownership_proofs;')]:denied(label,statement)
        assert text("SELECT count(*) FROM information_schema.columns WHERE table_name IN('native_browser_wallet_registrations','native_browser_wallet_ownership_proofs') AND column_name IN('private_key','signature','assertion','authenticator_counter');")=='0';fact('no_private_key_signature_assertion_or_fake_counter_columns')
        assert text('SELECT count(*) FROM native_browser_wallet_registrations;')=='1' and text('SELECT count(*) FROM native_browser_wallet_ownership_proofs;')=='1';fact('denials_preserve_exactly_one_registration_and_proof')
        status='PASS_ISOLATED_BROWSER_KEY_SQL'
    finally:
        cleanup=None
        if native_process is not None:
            assert native_data.resolve().is_relative_to(folder.resolve())
            if native_process.poll() is None:
                stop=subprocess.run([str(bin_dir/'pg_ctl.exe'),'-D',str(native_data),'stop','-m','fast','-w','-t','15'],capture_output=True,timeout=20,env=native_env)
                cleanup=stop.returncode
                if native_process.poll() is None:native_process.terminate()
                native_process.wait(timeout=10)
            else:cleanup=native_process.returncode
        if native_log is not None:native_log.close()
        if created:
            check=json.loads(run(['docker','inspect',name]).stdout)[0];assert check['Config']['Labels']['azums.test']=='browser-key-storage'
            cleanup=run(['docker','rm','-f',name],False).returncode
        record={'status':status,'facts':facts,'migration_sha256':hashlib.sha256((ROOT/'migrations/0075_browser_customer_wallet_keys.sql').read_bytes()).hexdigest(),'provider_requests':0,'vps_sessions':0,'synthetic_records_only':True,'private_keys_or_raw_signatures_persisted':False,'engine':'native PostgreSQL17 owned loopback fixture' if args.native else 'networkless Docker PostgreSQL17','cleanup_exit_code':cleanup}
        (folder/'result.json').write_text(json.dumps(record,indent=2));print(json.dumps({'status':status,'checks':len(facts),'folder':str(folder)}))


if __name__=='__main__':main()
