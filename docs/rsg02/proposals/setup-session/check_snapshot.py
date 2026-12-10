"""Execute the transported rollout snapshot against isolated synthetic PG only."""
import ast,datetime,hashlib,json,subprocess,time,uuid
import release,rollout


def main():
    folder=release.BASE/('snapshot-proof-'+uuid.uuid4().hex[:10]);folder.mkdir()
    name='azums-local-setup-snapshot-'+uuid.uuid4().hex[:10]
    facts=[]
    def run(args,data=None,allow=False):
        result=subprocess.run(args,input=data,capture_output=True,timeout=60)
        if not allow and result.returncode:raise RuntimeError(result.stderr.decode(errors='replace')[-2000:])
        return result
    def sql(statement):
        return run(['docker','exec','-i',name,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U','local_dba','-d','local_fixture'],statement.encode()).stdout.decode().strip()
    try:
        run(['docker','run','-d','--pull','never','--network','none','--memory','256m','--cpus','1',
          '--label','azums.test=setup74-snapshot','-e','POSTGRES_USER=local_dba','-e','POSTGRES_PASSWORD=isolated_fixture_only',
          '-e','POSTGRES_DB=local_fixture','--name',name,release.previous.helper.backup.PG])
        for _ in range(90):
            logs=run(['docker','logs',name],allow=True)
            ready=run(['docker','exec',name,'pg_isready','-U','local_dba','-d','local_fixture'],allow=True)
            if ready.returncode==0 and b'PostgreSQL init process complete' in logs.stdout+logs.stderr:break
            time.sleep(.25)
        else:raise TimeoutError('Isolated PostgreSQL fixture did not become ready')
        sql("CREATE TABLE _sqlx_migrations(version bigint,success boolean); INSERT INTO _sqlx_migrations SELECT n,true FROM generate_series(1,73)n; CREATE TABLE turnkey_device_request_dispositions(id serial PRIMARY KEY,evidence text); CREATE TABLE turnkey_native_device_windows(id serial PRIMARY KEY,state text); INSERT INTO turnkey_device_request_dispositions(evidence) VALUES('retained unknown'); INSERT INTO turnkey_native_device_windows(state) VALUES('expired'); CREATE TABLE retained_financial_records(id serial PRIMARY KEY,amount numeric); INSERT INTO retained_financial_records(amount) VALUES(123456789012345678901234567890);")
        source=rollout.remote_source();tree=ast.parse(source)
        selected=[node for node in tree.body if isinstance(node,(ast.FunctionDef,ast.AsyncFunctionDef)) and node.name in ['snapshot','verify_projection']]
        assert len(selected)==2
        namespace={'json':json,'hashlib':hashlib,'sql':sql}
        exec(compile(ast.Module(body=selected,type_ignores=[]),'actual_transported_snapshot','exec'),namespace)
        before=namespace['snapshot']()
        facts.append('actual schema73 snapshot executes')
        sql('ALTER TABLE turnkey_device_request_dispositions ADD COLUMN setup_session_id uuid; ALTER TABLE turnkey_native_device_windows ADD COLUMN setup_session_id uuid; INSERT INTO _sqlx_migrations VALUES(74,true); CREATE TABLE turnkey_native_setup_sessions(id uuid); CREATE TABLE turnkey_native_setup_preparations(id uuid);')
        namespace['verify_projection'](before)
        facts.append('schema74 nullable-column projection retains actual old table/journal/sequence digest')
        sql("UPDATE retained_financial_records SET amount=amount+1;")
        try:namespace['verify_projection'](before)
        except AssertionError:facts.append('financial record mutation rejected')
        else:raise AssertionError('Mutation escaped projection')
        sql("UPDATE retained_financial_records SET amount=amount-1; SELECT nextval('retained_financial_records_id_seq');")
        try:namespace['verify_projection'](before)
        except AssertionError:facts.append('sequence mutation rejected')
        else:raise AssertionError('Sequence mutation escaped projection')
        status='PASS_ACTUAL_ISOLATED_SCHEMA74_ROLLOUT_PROJECTION'
    except Exception as error:
        status='FAIL_ISOLATED_SCHEMA74_ROLLOUT_PROJECTION';facts.append(type(error).__name__+': '+str(error));raise
    finally:
        cleanup=run(['docker','rm','-f',name],allow=True)
        release.save(folder/'result.json',{'status':locals().get('status','FAIL_ISOLATED_SCHEMA74_ROLLOUT_PROJECTION'),
          'facts':facts,'rollout_remote_sha256':hashlib.sha256(rollout.remote_source().encode()).hexdigest(),
          'source_sha256':rollout.SOURCE,'provider_queries':0,'ssh_sessions':0,'synthetic_records_only':True,'cleanup_exit_code':cleanup.returncode})
    print(json.dumps({'status':status,'folder':str(folder),'checks':len(facts)}))

if __name__=='__main__':main()
