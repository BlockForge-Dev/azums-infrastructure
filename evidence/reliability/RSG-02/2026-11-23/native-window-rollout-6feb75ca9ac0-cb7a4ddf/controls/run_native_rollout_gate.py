"""Offline controller tests and real isolated PostgreSQL projection checks."""
import hashlib
import json
import os
import secrets
import subprocess
import sys
import time
import uuid
from pathlib import Path

import native_window_rollout as rollout


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    here, base, root = rollout.HERE, rollout.BASE, rollout.ROOT
    folder = base/('rollout-controls-'+uuid.uuid4().hex[:10])
    folder.mkdir()
    helpers = sorted(p for p in here.iterdir() if p.suffix in ('.py','.sql','.ps1','.mjs','.cjs'))
    before = {p.name:sha(p) for p in helpers}
    source = rollout.release.manifest()
    status, created, checks = 'FAIL_LOCAL_NATIVE72_ROLLOUT_CONTROLS', False, []
    name = 'azums-native72-projection-'+uuid.uuid4().hex[:10]
    deadline = time.monotonic()+180

    def run(args, **kwargs):
        result = subprocess.run(args, capture_output=True, timeout=min(45,max(1,deadline-time.monotonic())), **kwargs)
        if result.returncode:
            (folder/'diagnostic.stderr').write_bytes(result.stderr)
            raise RuntimeError('isolated local gate failed; raw diagnostic retained privately')
        return result.stdout

    def sql(query):
        return run(['docker','exec','-i','-e','PGOPTIONS=-c statement_timeout=5000 -c lock_timeout=1000',
                    name,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U','local_dba','-d','local_projection'],input=query.encode()).decode().strip()

    try:
        tests = subprocess.run([sys.executable,'-m','unittest','-v','test_native_window_rollout','test_native_window_service_spec'],
                               cwd=here, capture_output=True, timeout=45)
        (folder/'tests.log').write_bytes(tests.stdout+tests.stderr)
        assert tests.returncode == 0 and b'Ran 14 tests' in tests.stderr
        pg = rollout.release.validation.previous.helper.backup.PG
        env = {**os.environ, 'POSTGRES_PASSWORD':secrets.token_hex(32)}
        run(['docker','run','--pull=never','-d','--name',name,'--network','none',
             '--label','azums.test=native72-projection','--memory','256m','--cpus','0.5','--pids-limit','128',
             '--tmpfs','/var/lib/postgresql/data:rw,size=128m','--tmpfs','/var/run/postgresql:rw,size=4m',
             '-e','POSTGRES_PASSWORD','-e','POSTGRES_USER=local_dba','-e','POSTGRES_DB=local_projection',pg],env=env)
        created = True
        for _ in range(100):
            ready = subprocess.run(['docker','exec',name,'pg_isready','-U','local_dba','-d','local_projection'],capture_output=True,timeout=5)
            logs = subprocess.run(['docker','logs',name],capture_output=True,timeout=5)
            # Ignore the temporary initdb server, which deliberately shuts down.
            initialized = b'PostgreSQL init process complete; ready for start up.' in logs.stdout+logs.stderr
            if ready.returncode == 0 and initialized:
                break
            time.sleep(.25)
        else:
            raise RuntimeError('local PostgreSQL startup failed')
        sql("CREATE TABLE _sqlx_migrations(version bigint PRIMARY KEY,success boolean); INSERT INTO _sqlx_migrations SELECT i,true FROM generate_series(1,71)i; CREATE TABLE turnkey_oneoff_resolutions(id integer PRIMARY KEY,disposition text NOT NULL); INSERT INTO turnkey_oneoff_resolutions VALUES(1,'historical'); CREATE TABLE old_guard(id integer PRIMARY KEY,state text); INSERT INTO old_guard VALUES(1,'unknown'); CREATE SEQUENCE preserved_sequence; SELECT nextval('preserved_sequence');")
        namespace = {'__name__':'isolated_native72_projection'}
        exec(compile(rollout.remote_source(), 'generated_remote', 'exec'), namespace)
        namespace['sql'] = sql
        snapshot, verify = namespace['snapshot'], namespace['verify_projection']
        before_snapshot = snapshot()
        checks.append('actual_generated_snapshot_sql_executes')
        sql('ALTER TABLE turnkey_oneoff_resolutions ADD COLUMN device_window_id uuid; INSERT INTO _sqlx_migrations VALUES(72,true); CREATE TABLE turnkey_native_device_windows(id uuid PRIMARY KEY);')
        verify(before_snapshot)
        checks.append('new_nullable_resolution_link_and_journal_preserve_original_projection')
        sql("UPDATE old_guard SET state='changed';")
        try:
            verify(before_snapshot)
        except AssertionError:
            checks.append('historical_guard_mutation_detected')
        else:
            raise AssertionError('historical mutation not detected')
        sql("UPDATE old_guard SET state='unknown'; UPDATE turnkey_oneoff_resolutions SET disposition='changed';")
        try:
            verify(before_snapshot)
        except AssertionError:
            checks.append('historical_resolution_mutation_detected')
        else:
            raise AssertionError('historical resolution mutation not detected')
        sql("UPDATE turnkey_oneoff_resolutions SET disposition='historical'; SELECT nextval('preserved_sequence');")
        try:
            verify(before_snapshot)
        except AssertionError:
            checks.append('sequence_change_detected')
        else:
            raise AssertionError('sequence change not detected')
        assert rollout.release.manifest() == source
        assert all(sha(here/n) == digest for n,digest in before.items())
        status = 'PASS_LOCAL_NATIVE72_ROLLOUT_CONTROLS'
    finally:
        if created:
            subprocess.run(['docker','stop','--time','2',name],capture_output=True,timeout=15)
            subprocess.run(['docker','rm',name],capture_output=True,timeout=15)
        result = {'status':status, 'source_sha256':rollout.SOURCE,
                  'unit_tests':14, 'actual_postgres_checks':checks,
                  'helper_hashes':before, 'log':(folder/'tests.log').relative_to(root).as_posix(),
                  'log_sha256':sha(folder/'tests.log'), 'provider_requests':0,'ssh_sessions':0,
                  'wallets_created':0, 'real_staging_data_used':False}
        with (folder/'result.json').open('x') as output:
            json.dump(result,output,indent=2)
        if status.startswith('PASS_'):
            with (root/'docs/rsg02/native-window-rollout-controls.json').open('x') as output:
                json.dump(result,output,indent=2)
        print(json.dumps({'status':status,'unit_tests':14,'actual_postgres_checks':len(checks), 'provider_requests':0,'ssh_sessions':0}))


if __name__ == '__main__':
    main()
