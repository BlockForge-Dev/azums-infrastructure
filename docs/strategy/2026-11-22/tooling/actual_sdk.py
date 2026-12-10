"""Actual verified Rust image + synthetic PostgreSQL + local trusted-hop gateway."""
from pathlib import Path
import hashlib,ipaddress,json,os,secrets,socket,subprocess,sys,time,uuid
ROOT=Path(__file__).resolve().parents[4];sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import protect_private,sources
from rsg02_release import fingerprint,sha
from rsg02_encrypted_backup import PG
W=ROOT/'.local/strategy/2026-11-22-correctness'
IMAGE='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'
NODE='node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9'

def main():
    assert fingerprint(sources())=='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
    folder=W/'strategy-evidence'/('actual-rust-'+uuid.uuid4().hex[:8]);folder.mkdir();protect_private(folder)
    deadline=time.monotonic()+600;network='azums-strategy-'+uuid.uuid4().hex[:8];names=[];status='FAIL';result=None
    def cmd(args,**kw):
        p=subprocess.run(args,capture_output=True,timeout=min(kw.pop('timeout',60),max(1,deadline-time.monotonic())),**kw)
        if p.returncode:raise RuntimeError('Isolated actual SDK check failed; no credentials or raw records emitted')
        return p
    for image in [PG,NODE,IMAGE]:cmd(['docker','image','inspect',image])
    cmd(['docker','network','create','--internal','--label','azums.test=strategy-sdk',network])
    info=json.loads(cmd(['docker','network','inspect',network]).stdout)[0]
    subnet=ipaddress.ip_network(next(v['Subnet'] for v in info['IPAM']['Config'] if ':' not in v['Subnet']));proxy=str(subnet.network_address+10)
    password=secrets.token_hex(32);settings=folder/'private';settings.mkdir();(settings/'admin-password').write_text(password)
    pg='azums-strategy-db-'+uuid.uuid4().hex[:8];api='azums-strategy-api-'+uuid.uuid4().hex[:8];gateway='azums-strategy-hop-'+uuid.uuid4().hex[:8]
    common=['--pull=never','--label','azums.test=strategy-sdk','--network',network,'--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true']
    def sql(text):return cmd(['docker','exec','-i',pg,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U','strategy_dba','-d','azums_staging'],input=text.encode()).stdout
    try:
        # PostgreSQL initialization needs its normal image capabilities; it has
        # no external network or persistent customer data.
        cmd(['docker','run','--pull=never','-d','--name',pg,'--label','azums.test=strategy-sdk','--network',network,'--network-alias','database','--memory','1g','--cpus','1','--pids-limit','128','-e','POSTGRES_USER=strategy_dba','-e','POSTGRES_DB=azums_staging','-e','POSTGRES_PASSWORD_FILE=/run/secrets/admin-password','--mount',f'type=bind,source={settings/"admin-password"},target=/run/secrets/admin-password,readonly',PG]);names.append(pg)
        for _ in range(90):
            p=subprocess.run(['docker','exec',pg,'pg_isready','-U','strategy_dba','-d','azums_staging'],capture_output=True,timeout=10)
            if p.returncode==0:break
            time.sleep(.25)
        else:raise RuntimeError('Isolated database startup deadline')
        journal='CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY,description text NOT NULL,installed_on timestamptz NOT NULL DEFAULT now(),success boolean NOT NULL,checksum bytea NOT NULL,execution_time bigint NOT NULL);'
        statements=[journal]
        for version,path in enumerate(sorted((ROOT/'migrations').glob('*.sql'))[:45],1):
            statements.extend(['BEGIN;',path.read_text(encoding='utf-8'),f"INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) VALUES({version},'Synthetic SDK fixture',true,decode('{hashlib.sha384(path.read_bytes()).hexdigest()}','hex'),0); COMMIT;"])
        sql('\n'.join(statements));sql("INSERT INTO azums_environment(singleton,environment) VALUES(true,'staging');")
        sql((ROOT/'infra/rsg02/staging-database-roles.bootstrap.sql').read_text())
        for role in ['azums_staging_migrator','azums_staging_runtime']:
            secret=secrets.token_hex(32);sql(f"ALTER ROLE {role} PASSWORD '{secret}';");(settings/role).write_text(f'postgres://{role}:{secret}@database:5432/azums_staging')
        (settings/'identity_key').write_text(secrets.token_hex(32));(settings/'sandbox_token').write_text(secrets.token_hex(32))
        env={'AZUMS_ENV':'staging','AZUMS_HOSTED_ORIGIN':'https://staging.getazums.com','AZUMS_BROWSER_ORIGIN':'https://staging.getazums.com','AZUMS_TRUSTED_PROXY_IP':proxy,'AZUMS_API_BIND':'0.0.0.0:8080','AZUMS_MAIL_DELIVERY':'smtp','AZUMS_MAIL_RECIPIENTS':'synthetic@example.test','AZUMS_IDENTITY_KEY_FILE':'/run/secrets/identity_key','AZUMS_SANDBOX_TOKEN_FILE':'/run/secrets/sandbox_token','AZUMS_DATABASE_URL_FILE':'/run/secrets/azums_staging_migrator'}
        def api_args():
            args=['docker','run',*common,'--read-only','--memory','256m','--cpus','0.5','--tmpfs','/tmp:size=16m','--mount',f'type=bind,source={settings},target=/run/secrets,readonly']
            for k,v in env.items():args+=['-e',k+'='+v]
            return args
        cmd(api_args()+['--rm',IMAGE,'azums-api','database-migrate'],timeout=120)
        sql((ROOT/'infra/rsg02/staging-database-roles.grants.sql').read_text()+(ROOT/'infra/rsg02/staging-runtime-tables.sql').read_text()+'\nCOMMIT;')
        org,other,user=str(uuid.uuid4()),str(uuid.uuid4()),str(uuid.uuid4());key='azums_staging_'+secrets.token_hex(32);otherkey='azums_staging_'+secrets.token_hex(32);narrow='azums_staging_'+secrets.token_hex(32)
        sql(f"INSERT INTO organizations(id,name) VALUES('{org}','Synthetic marketplace'),('{other}','Synthetic fintech'); INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES('{user}','synthetic@example.test','Synthetic QA','unusable-hash',true,decode('00','hex')); INSERT INTO iam_memberships(organization_id,user_id,role,active) VALUES('{org}','{user}','owner',true),('{other}','{user}','owner',true);")
        scopes=['organization:read','collections:read','orders:read','payouts:read','outcomes:read','billing:read','payouts:write','payouts:approve']
        for tenant,token,permissions in [(org,key,scopes),(other,otherkey,scopes),(org,narrow,['organization:read','outcomes:read'])]:
            sql(f"INSERT INTO iam_api_keys(id,organization_id,created_by,name,token_hash,prefix,scopes,environment,expires_at) VALUES('{uuid.uuid4()}','{tenant}','{user}','Synthetic QA','{hashlib.sha256(token.encode()).hexdigest()}','azums_staging_',ARRAY["+','.join("'"+v+"'" for v in permissions)+"], 'staging',clock_timestamp()+interval '10 minutes');")
        env['AZUMS_DATABASE_URL_FILE']='/run/secrets/azums_staging_runtime';env['AZUMS_NATIVE_WALLETS_ENABLED']='true'
        # Mount only runtime+disposable identity/token files into the server.
        args=api_args();mount=args.index('--mount');args[mount:mount+2]=sum([['--mount',f'type=bind,source={settings/n},target=/run/secrets/{n},readonly'] for n in ['azums_staging_runtime','identity_key','sandbox_token']],[])
        cmd(args+['-d','--name',api,'--network-alias','api',IMAGE,'azums-api']);names.append(api)
        js="const http=require('http');http.createServer((q,r)=>{const h={...q.headers,'x-azums-client-ip':'127.0.0.1'};const p=http.request({hostname:'api',port:8080,path:q.url,method:q.method,headers:h},s=>{r.writeHead(s.statusCode,s.headers);s.pipe(r)});p.on('error',()=>{r.writeHead(503);r.end('{}')});q.pipe(p)}).listen(8080,'0.0.0.0');"
        cmd(['docker','run',*common,'-d','--name',gateway,'--ip',proxy,'--network-alias','gateway','--user','10001:10001','--read-only','--memory','128m','--cpus','0.25',NODE,'node','-e',js]);names.append(gateway)
        config={'client':{'baseUrl':'http://127.0.0.1:8080','organizationId':org,'apiKey':key,'timeoutMs':15000},'otherOrg':other,'otherKey':otherkey,'narrowKey':narrow,'internalGateway':True}
        time.sleep(2)
        p=cmd(['docker','run',*common,'--rm','-i','--user','10001:10001','--read-only','--memory','128m','--cpus','0.25','--mount',f'type=bind,source={W/"sdk/typescript/dist"},target=/suite/sdk/typescript/dist,readonly','--mount',f'type=bind,source={W/"tools/check_strategy_actual_sdk.mjs"},target=/suite/tools/check_strategy_actual_sdk.mjs,readonly',NODE,'node','/suite/tools/check_strategy_actual_sdk.mjs'],input=json.dumps(config).encode(),timeout=120)
        result=json.loads(p.stdout);assert result['status']=='PASS_ACTUAL_RUST_SDK_AND_TWO_SOLUTION_READ_RECIPES'
        assert sql('SELECT (SELECT count(*) FROM native_transfers)+(SELECT count(*) FROM native_payment_orders)+(SELECT count(*) FROM native_outcome_receipts);').strip()==b'0'
        status='PASS_ACTUAL_RUST_NATIVE_SDK_READS_AND_AUTHORIZATION'
    finally:
        for name in reversed(names):
            obj=json.loads(cmd(['docker','inspect',name]).stdout)[0];assert obj['Config']['Labels']['azums.test']=='strategy-sdk'
            cmd(['docker','stop','--time','3',name]);cmd(['docker','rm','-v',name])
        cmd(['docker','network','rm',network])
        report={'status':status,'sdk_result':result,'backend_image':IMAGE,'backend_source_sha256':'3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a','actual_runtime':'azums_staging_runtime','network_internal':True,'provider_settings_mounted':False,'real_provider_requests':0,'real_funds':False,'synthetic_identity_setup':'Disposable database fixture only; no real customer account or MFA secret used.','financial_records_created':0 if result else None,'limits':['Empty financial native reads and authorization only; no funded provider workflow or legacy sandbox order execution.']}
        (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print(json.dumps({'status':status,'result':(folder/'validation.json').relative_to(W).as_posix()}),flush=True)
if __name__=='__main__':main()
