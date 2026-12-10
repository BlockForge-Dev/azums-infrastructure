"""Test limited database capabilities only in the isolated encrypted local restore."""
import argparse
import json
from pathlib import Path
import subprocess
import time
import uuid

import check_local_native_restore as financial_restore
import rsg02_encrypted_backup as backup
from rsg01_baseline import protect_private
from rsg02_release import ROOT


def main(base):
    base = base.resolve()
    assert base.is_relative_to(ROOT / '.local/rsg02')
    original = base / 'local-backup-proof-714070d092'
    prior = json.loads((original / 'validation.json').read_text())
    assert prior['status'] == 'PASS_LOCAL_SYNTHETIC_ENCRYPTED_RESTORE' and not prior['vps_used']
    archive = original / 'database.pgcustom.azenc'
    assert backup.sha(archive) == prior['encrypted_archive_sha256']
    key = backup.dpapi((base / 'backup-key-vault/local-backup-proof-714070d092.dpapi').read_bytes(), False)
    folder = base / ('runtime-role-proof-' + uuid.uuid4().hex[:10])
    folder.mkdir()
    protect_private(folder)
    deadline = time.monotonic() + 900
    begin = time.monotonic()
    facts = []

    def probe(container, owner, before):
        source = ROOT / 'infra/rsg02/runtime-role.local-probe.sql'
        def sql(statement, user=owner):
            return subprocess.run(['docker', 'exec', '-i', container, 'psql', '-XqAt', '-v', 'ON_ERROR_STOP=1', '-v', 'VERBOSITY=sqlstate', '-U', user, '-d', owner], input=statement.encode(), capture_output=True, timeout=min(30, max(1, deadline-time.monotonic())))
        assert sql(source.read_text()).returncode == 0, 'Local lab grants failed'
        runtime = 'azums_rsg02_runtime_probe'
        identity = sql('SELECT current_user||\':\'||session_user;', runtime)
        assert identity.returncode == 0 and identity.stdout.strip().decode() == runtime + ':' + runtime
        facts.append({'check': 'separate_restricted_session_principal', 'status': 'PASS'})
        assert before['tables']['native_outcome_receipts']['rows'] > 0
        for name, statement, code in [
            ('cannot_create_schema', 'CREATE SCHEMA rsg02_forbidden;', b'42501'),
            ('cannot_grant_self_superuser', 'ALTER ROLE azums_rsg02_runtime_probe SUPERUSER;', b'42501'),
            ('cannot_create_role', 'CREATE ROLE rsg02_forbidden;', b'42501'),
            ('cannot_assume_owner', 'SET ROLE azums_rsg02_restore;', b'42501'),
            ('cannot_disable_financial_triggers', 'ALTER TABLE native_transfers DISABLE TRIGGER ALL;', b'42501'),
            ('cannot_set_replication_bypass', "SET session_replication_role='replica';", b'42501'),
            ('cannot_truncate_financial_records', 'TRUNCATE native_transfers CASCADE;', b'42501'),
            ('cannot_write_migration_journal', 'DELETE FROM _sqlx_migrations;', b'42501'),
            ('cannot_delete_signed_receipt', 'DELETE FROM native_outcome_receipts;', b'P0001'),
        ]:
            answer = sql(statement, runtime)
            assert answer.returncode != 0 and code in answer.stderr, 'Expected database capability denial missing: ' + name
            facts.append({'check': name, 'status': 'PASS', 'expected_sqlstate': code.decode()})
        answer = sql('SELECT count(*) FROM native_transfers; UPDATE native_transfers SET id=id WHERE false;', runtime)
        assert answer.returncode == 0
        facts.append({'check': 'normal_select_and_nonmutating_update_privilege', 'status': 'PASS'})
        # Mirror SQLx's table-ensure operation rather than assuming DDL separation works.
        ensure = sql('CREATE TABLE IF NOT EXISTS _sqlx_migrations(version bigint PRIMARY KEY);', runtime)
        facts.append({'check': 'sqlx_existing_journal_table_ensure', 'status': 'PASS' if ensure.returncode == 0 else 'BLOCKED', 'sqlstate_permission_denied': b'42501' in ensure.stderr, 'full_api_startup_tested': False})
        after = financial_restore.snapshot(container)
        assert before == after, 'Role probes changed authoritative financial rows/sequences'
        functions = sql("SELECT count(*) FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.prosecdef;")
        assert functions.returncode == 0
        return {'facts': facts, 'all_authoritative_rows_and_sequences_unchanged': True, 'public_security_definer_function_count': int(functions.stdout.strip()), 'grants_sha256': backup.sha(source), 'full_application_suite_under_runtime_role': 'NOT_TESTED', 'runtime_row_level_tenant_isolation': 'NOT_TESTED_NOT_CONFERRED_BY_DML_GRANTS'}

    status = 'FAIL'
    restored = None
    try:
        print(json.dumps({'stage': 'isolated_role_and_financial_immutability_probe', 'provider_requests': 0, 'vps_used': False}), flush=True)
        restored = backup.restore(archive, key, folder, deadline, post_restore=probe)
        assert restored['tables'] == prior['restore']['tables']
        assert restored['sequences_sha256'] == prior['restore']['sequences_sha256']
        status = 'PASS_EXECUTED_LOCAL_DATABASE_CAPABILITY_PROBES_ONLY'
    finally:
        backup.write(folder / 'validation.json', {'status': status, 'source_sha256': backup.ACCEPTED, 'operator_sha256': backup.sha(Path(__file__)), 'backup_helper_sha256': backup.sha(Path(backup.__file__)), 'crypto_checks': backup.crypto_checks(), 'original_local_archive_sha256': backup.sha(archive), 'elapsed_seconds': round(time.monotonic()-begin, 3), 'facts': facts, 'restore': restored, 'provider_requests': 0, 'vps_used': False, 'actual_staging_records_copied': False, 'production_roles_changed': False, 'limitations': ['Only disposable local roles were created.', 'This is not application-level tenant isolation, migration lifecycle or full financial regression acceptance under a new runtime role.', 'Do not deploy these lab grants to staging.']})
        print(json.dumps({'status': status, 'result': str((folder/'validation.json').relative_to(ROOT))}), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    main(parser.parse_args().base)
