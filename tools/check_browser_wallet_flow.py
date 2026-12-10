"""Disposable loopback SQL + Rust handler acceptance; no real provider calls."""
import argparse, hashlib, json, os, shutil, socket, subprocess, time, uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--execute', action='store_true')
    parser.add_argument('--restricted-database', action='store_true')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--manual-registration', action='store_true')
    mode.add_argument('--automated-provisioning', action='store_true')
    args = parser.parse_args()
    if not args.execute:
        print(json.dumps({'status':'INERT_LOCAL_ONLY','provider_requests':0})); return
    if args.automated_provisioning and not args.restricted_database:
        parser.error('automated provisioning must exercise the separated database roles')
    folder = ROOT/'.local/rsg02'/('browser-wallet-flow-'+uuid.uuid4().hex[:10])
    folder.mkdir(parents=True)
    pg = Path(shutil.which('postgres') or '').parent
    assert (pg/'initdb.exe').is_file(), 'PostgreSQL17 native tools required'
    assert shutil.disk_usage(ROOT).free > 256*2**20, 'Insufficient disposable database space'
    # Deliberately exclude every provider setting and credential from children.
    names={'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','PATH','LOCALAPPDATA','APPDATA','USERPROFILE','LIB','INCLUDE','LIBPATH','CARGO_HOME','RUSTUP_HOME'}
    env={k:v for k,v in os.environ.items() if k.upper() in names}
    env.update(PGCONNECT_TIMEOUT='2',PGCLIENTENCODING='UTF8',RUST_BACKTRACE='1',RUST_MIN_STACK='33554432',CARGO_NET_OFFLINE='true')
    # PowerShell's Cargo wrapper configures MSVC; a Python subprocess does not.
    # Load compiler paths in memory, excluding account/provider variables.
    vcvars=Path('C:/Program Files/Microsoft Visual Studio/18/Community/VC/Auxiliary/Build/vcvars64.bat')
    assert vcvars.is_file(), 'Installed MSVC toolchain required'
    batch=folder/'compiler-environment.cmd'
    batch.write_text('@echo off\ncall "'+str(vcvars)+'" >nul\nif errorlevel 1 exit /b %errorlevel%\nset\n',encoding='utf-8')
    compiler=subprocess.check_output(['cmd','/d','/c',str(batch)],env=env,text=True,timeout=30)
    for line in compiler.splitlines():
        if '=' in line:
            key,value=line.split('=',1)
            if key.upper() in {'PATH','LIB','LIBPATH','INCLUDE','VCINSTALLDIR','VCTOOLSINSTALLDIR','WINDOWSSDKDIR','WINDOWSSDKVERSION'}:env[key.upper()]=value
    assert 'LIB' in env and 'INCLUDE' in env
    admin='browser_wallet_fixture'; data=folder/'postgres-data'; process=None; output=None
    started=time.monotonic(); facts=[]; exit_code=None; cleanup=None
    def run(command, **kwargs):
        return subprocess.run(command,env=env,capture_output=True,check=True,timeout=60,**kwargs)
    try:
        if os.name=='nt':
            owner=subprocess.check_output(['whoami'],text=True).strip()
            run(['icacls',str(folder),'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F'])
        version=run([str(pg/'psql.exe'),'--version']).stdout.decode()
        assert 'PostgreSQL) 17.' in version
        run([str(pg/'initdb.exe'),'-D',str(data),'-U',admin,'--auth-local=trust','--auth-host=trust','--no-locale','--encoding=UTF8','--no-instructions'])
        with socket.socket() as sock:
            sock.bind(('127.0.0.1',0)); port=sock.getsockname()[1]
        output=(folder/'postgres.log').open('wb')
        command=[str(pg/'postgres.exe'),'-D',str(data),'-h','127.0.0.1','-p',str(port),'-c','max_connections=16','-c','shared_buffers=32MB','-c','max_wal_size=64MB','-c','min_wal_size=32MB','-c','temp_file_limit=65536']
        process=subprocess.Popen(command,env=env,cwd=folder,stdin=subprocess.DEVNULL,stdout=output,stderr=subprocess.STDOUT,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        for _ in range(100):
            assert process.poll() is None
            ready=subprocess.run([str(pg/'pg_isready.exe'),'-h','127.0.0.1','-p',str(port),'-U',admin,'-d','postgres'],env=env,capture_output=True,timeout=3)
            if ready.returncode==0: break
            time.sleep(.2)
        else: raise TimeoutError('Owned fixture startup deadline')
        run([str(pg/'createdb.exe'),'-h','127.0.0.1','-p',str(port),'-U',admin,'azums_commercial_qa'])
        env.update(AZUMS_TEST_DATABASE_URL=f'postgres://{admin}@127.0.0.1:{port}/azums_commercial_qa',AZUMS_TEST_LOCAL_FUNDED_ONLY='true',AZUMS_TEST_BROWSER_WALLET_ONLY='true',AZUMS_NATIVE_WALLETS_ENABLED='true',AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED='false',AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE=str(folder/'native-responses.json'))
        if args.automated_provisioning:env['AZUMS_TEST_BROWSER_PROVISIONER']='true'
        elif args.manual_registration:env['AZUMS_TEST_BROWSER_MANUAL_REGISTRATION_ONLY']='true'
        else:env['AZUMS_TEST_BROWSER_PLATFORM_COMPATIBILITY']='true'
        if args.restricted_database: env['AZUMS_TEST_DATABASE_AUTHORITY']='restricted'
        command=['cargo','test','-p','azums-identity','--lib','--offline','-j','1','paystack::integration_tests::verified_purchase_is_tenant_bound_exact_atomic_and_idempotent','--','--ignored','--exact','--nocapture']
        with (folder/'rust.log').open('wb') as log:
            result=subprocess.run(command,env=env,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT,timeout=900)
        exit_code=result.returncode
        assert exit_code==0, 'Rust acceptance failed; diagnostics preserved in '+str(folder/'rust.log')
        if args.automated_provisioning:
            import jsonschema
            proof=json.loads((folder/'browser-provisioner-workflow.json').read_text(encoding='utf-8'))
            assert proof['status']=='PASS_ISOLATED_AUTOMATED_BROWSER_PROVISIONING'
            assert proof['database_role']=='azums_staging_wallet_provisioner' and proof['real_provider_requests']==0
            assert proof['provider']['customer_workspaces_created']==1 and proof['provider']['customer_signatures']==0
            assert proof['provider']['ledger_effects']==0 and proof['creation']['dispatch_attempts']==1
            spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text(encoding='utf-8'))
            enrollment=spec['paths']['/v1/organizations/{org}/wallet-enrollments/{enrollment}']['get']['responses']['200']['content']['application/json']['schema']
            ownership=spec['paths']['/v1/organizations/{org}/wallets/{wallet}/ownership']['post']['responses']['200']['content']['application/json']['schema']
            jsonschema.Draft202012Validator(enrollment).validate(proof['creation'])
            assert len(proof['ownership'])==2
            for result in proof['ownership']:
                jsonschema.Draft202012Validator(ownership).validate(result)
                assert result['ownership_verified'] is True
            facts=['customer registers through actual Rust API using the restricted ordinary role','lost provider response reconciled without issuing a second creation','concurrent provisioning admits one original request under dedicated database role','Turnkey fixture connection bound to exactly two customer accounts','customer browser key proves ownership; wrong-key proof rejected','no provider transaction signing or funds movement','actual response documents match OpenAPI']
        elif args.manual_registration:
            proof=json.loads((folder/'browser-manual-registration.json').read_text(encoding='utf-8'))
            assert proof['status']=='PASS_LOCAL_BROWSER_MANUAL_REGISTRATION'
            assert proof['provider']['customer_workspaces_created']==0 and proof['provider']['customer_signatures']==0
            assert proof['accepted_public_registrations']==1 and proof['private_scopes_armed']==0 and proof['provider_creation_permissions']==0
            import jsonschema
            spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text(encoding='utf-8'))
            schema=spec['paths']['/v1/organizations/{org}/wallet-enrollments/{enrollment}/credential']['post']['responses']['200']['content']['application/json']['schema']
            jsonschema.Draft202012Validator(schema).validate(proof['creation'])
            facts=['real customer public proof accepted with denied provider transport','wrong public key and modified registration rejected','same proof replay retains original enrollment','reconcile is database-only before private creation','exactly one public registration and zero private creation scopes','zero provider creations or signatures','actual Rust registration response matches OpenAPI']
        else:
            proof=json.loads((folder/'browser-wallet-workflow.json').read_text(encoding='utf-8'))
            assert proof['status']=='PASS_ISOLATED_BROWSER_WALLET_WORKFLOW'
            assert proof['provider']['customer_workspaces_created']==1 and proof['provider']['ledger_effects']==2
            assert proof['provider']['customer_signatures']==2 and len(proof['ownership'])==2
            import jsonschema
            spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text(encoding='utf-8'))
            def wire(path,method,value):
                schema=spec['paths'][path][method]['responses']['200']['content']['application/json']['schema']
                jsonschema.Draft202012Validator(schema).validate(value)
            wire('/v1/organizations/{org}/wallet-enrollments/{enrollment}/credential','post',proof['creation'])
            for value in proof['ownership']:wire('/v1/organizations/{org}/wallets/{wallet}/ownership','post',value)
            wire('/v1/organizations/{org}/wallets/{wallet}/reconcile','post',proof['balances'])
            for value in proof['transfers']:wire('/v1/organizations/{org}/native/payouts/{id}/reconcile','post',value)
            facts=['actual Rust responses validate against current OpenAPI','client-selected enrollment is idempotent','invalid key and altered body rejected before provider dispatch','lost creation response and concurrent replay create exactly one workspace','original result recovered by public key','exclusive root configuration and platform signing denial verified','two network accounts bound to original enrollment','ownership requires exact original customer signature','ownership proof replay has no extra effects','exact balances read through existing observer','customer signature gates transfers','lost signing result recovers original signature without resigning','two finalized simulated transfers have exactly two ledger effects']
    finally:
        if process is not None:
            if process.poll() is None:
                assert data.resolve().is_relative_to(folder.resolve())
                stopped=subprocess.run([str(pg/'pg_ctl.exe'),'-D',str(data),'stop','-m','fast','-w','-t','15'],env=env,capture_output=True,timeout=20)
                cleanup=stopped.returncode
                if process.poll() is None: process.terminate()
                process.wait(timeout=10)
            else: cleanup=process.returncode
        if output is not None: output.close()
        verdict=('PASS_ISOLATED_AUTOMATED_BROWSER_PROVISIONING' if args.automated_provisioning else 'PASS_LOCAL_BROWSER_MANUAL_REGISTRATION' if args.manual_registration else 'PASS_LOCAL_BROWSER_WALLET_FLOW')
        sources=['crates/identity/src/browser_wallets.rs','crates/identity/src/browser_oneoff.rs','crates/identity/src/local_financial_system/browser_workflow.rs','crates/identity/src/local_financial_system/database_authority.rs','migrations/0075_browser_customer_wallet_keys.sql','migrations/0076_browser_wallet_oneoff_creation.sql','infra/rsg02/browser-oneoff-grants.sql']
        sources+=['crates/identity/src/browser_wallet_provisioner.rs','crates/identity/src/native_wallets.rs','crates/identity/src/local_financial_system/server.rs','crates/identity/src/local_financial_system/server/custody.rs','crates/providers/src/turnkey.rs','crates/platform/src/database.rs','migrations/0077_browser_wallet_provisioner.sql','infra/rsg02/browser-wallet-provisioner-grants.sql']
        record={'status':verdict if exit_code==0 and facts and cleanup==0 else 'FAIL_LOCAL_BROWSER_WALLET_FLOW','checks':facts,'cargo_exit_code':exit_code,'restricted_database':args.restricted_database,'provider_requests':0,'vps_sessions':0,'deployment_or_push':False,'genuine_provider_acceptance':False,'manual_registration_only':args.manual_registration,'automated_provisioning':args.automated_provisioning,'legacy_platform_mode_fixture':not (args.manual_registration or args.automated_provisioning),'elapsed_seconds':round(time.monotonic()-started,3),'cleanup_exit_code':cleanup,'source_sha256':{name:hashlib.sha256((ROOT/name).read_bytes()).hexdigest() for name in sources}}
        (folder/'result.json').write_text(json.dumps(record,indent=2),encoding='utf-8')
        print(json.dumps({'status':record['status'],'folder':str(folder),'checks':len(facts)}))

if __name__=='__main__': main()
