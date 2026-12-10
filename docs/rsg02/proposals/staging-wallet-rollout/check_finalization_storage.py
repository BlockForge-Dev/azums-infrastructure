"""Actual isolated SQL/role/concurrency tests; never a genuine provider proof.

The already-authorized local public frozen request is used only to check its
exact hash binding. No private key, new staging export or provider call is used.
All audit events, balances and database states here are synthetic and ephemeral.
"""
import concurrent.futures
import hashlib
import json
import pathlib
import re
import time
import uuid
import validate_finalization as gate
from check_replacement_storage import ORG, OWNER, PARENT, OLD, DEVICE, lit, h

CANDIDATE = '314db30e-3943-47f9-9409-8db7f479451b'
ENROLLMENT = '9742feda-e642-423e-b492-e6fbecb075f3'
CONTINUATION = 'e49d57b6-a3e0-4fba-b438-fbbdabf17b81'
INTENT = '98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'


def finalization_cases(context):
    sql, text, fact = context['sql'], context['text'], context['fact']
    main_db = context['database']
    plan_path = gate.prep.previous.BASE / ('enrollment-' + CANDIDATE) / 'registration-reopen/directory-preflight-resume/frozen-plan.json'
    plan = json.loads(plan_path.read_text())
    parameters = json.dumps(plan['parameters'], sort_keys=True, separators=(',', ':'), ensure_ascii=False)
    assert h(parameters) == INTENT and plan['id'] == CANDIDATE and plan['enrollment_id'] == ENROLLMENT
    attestation = plan['parameters']['rootUsers'][0]['authenticators'][0]['attestation']
    registration = json.dumps({name: attestation[name] for name in ('credentialId', 'clientDataJson', 'attestationObject', 'transports')}, separators=(',', ':'), ensure_ascii=False)
    registration_sha = h(registration)
    counter = 0

    def clone(template, label):
        nonlocal counter
        counter += 1
        name = 'finalize_' + label + '_' + str(counter)
        assert re.fullmatch('[a-z0-9_]+', name)
        sql('CREATE DATABASE ' + name + ' TEMPLATE ' + template + ';')
        return name

    def seed(label, audit='timely', state='expired'):
        db = clone(main_db, label)
        expires = "date_trunc('second',clock_timestamp())+interval '2 seconds'"
        event = ''
        if audit != 'missing':
            date = 'now()' if audit == 'timely' else '(' + expires + "+interval '1 minute')"
            event = f"INSERT INTO iam_audit(organization_id,actor_id,action,object_id,request_id,created_at) VALUES('{ORG}','{OWNER}','wallet.manual_passkey_ready','{ENROLLMENT}','{uuid.uuid4()}',{date});"
        create = f"INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,credential_id,attestation_sha256,attestation_cipher,manual_attempt_id,manual_parent,manual_scope_sha256,expires_at) VALUES('{ENROLLMENT}','{ORG}','{OWNER}','staging','isolated_retained_registration',repeat('8',64),repeat('8',64),'isolated-stored-challenge','https://staging.getazums.com','awaiting_manual_approval',{lit(attestation['credentialId'])},'{registration_sha}',decode('01','hex'),'{CANDIDATE}','{PARENT}',repeat('d',64),{expires});"
        sql('BEGIN;' + context['request'](db, CONTINUATION, CANDIDATE)
            + context['approval'](db, CONTINUATION, CANDIDATE, 'f' * 64, 'd' * 64, 2)
            + create + event + (f"UPDATE native_wallet_enrollments SET state='cancelled_authorization' WHERE id='{ENROLLMENT}';" if state == 'cancelled_authorization' else '') + 'COMMIT;', db)
        time.sleep(2.1)
        if state == 'expired':
            sql(f"UPDATE native_wallet_enrollments SET state='expired',last_code='isolated_expired',updated_at=now() WHERE id='{ENROLLMENT}';", db)
        return db

    def snapshot(db):
        return text(f"SELECT encode(sha256(convert_to(to_jsonb(e)::text,'UTF8')),'hex') FROM native_wallet_enrollments e WHERE id='{ENROLLMENT}';", db)

    def statement(db, changes=None, ttl=180):
        changes = changes or {}
        evidence = json.dumps(context['evidence'](db), sort_keys=True, separators=(',', ':'))
        candidate = changes.get('candidate_id', CANDIDATE)
        continuation = changes.get('continuation_id', CONTINUATION)
        intent = changes.get('intent_sha256', INTENT)
        registration_hash = changes.get('registration_sha256', registration_sha)
        founder = changes.get('founder_approval_sha256', '9' * 64)
        kind = 'true' if changes.get('accepted_registration_finalization', True) else 'false'
        issued = "floor(extract(epoch FROM clock_timestamp()))" + changes.get('issued_offset', '')
        return f"INSERT INTO turnkey_continuation_intents(candidate_id,continuation_id,intent_sha256,registration_sha256,founder_approval_sha256,evidence_document,evidence_sha256,issued_epoch,expires_epoch,accepted_registration_finalization) VALUES('{candidate}','{continuation}','{intent}','{registration_hash}','{founder}',{lit(evidence)},'{h(evidence)}',{issued},({issued})+{ttl},{kind});"

    def guard(ttl=180):
        return f"INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,expires_at,provider_root) SELECT '{CANDIDATE}','{ORG}','{OWNER}','{PARENT}','ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',{lit(plan['parameters']['subOrganizationName'])},{lit(parameters)},'{INTENT}','[]','{h('[]')}',to_timestamp(i.expires_epoch),'{DEVICE}' FROM turnkey_continuation_intents i WHERE i.candidate_id='{CANDIDATE}';"

    def tx(db, changes=None, ttl=180):
        return 'SET ROLE azums_staging_wallet_operator;BEGIN;' + statement(db, changes, ttl) + guard(ttl) + 'COMMIT;'

    def denied(label, query, db):
        assert sql(query, db, False).returncode != 0, label
        fact(label)

    seed_db = seed('seed')
    original = snapshot(seed_db)
    for changes in ({'accepted_registration_finalization': False}, {'intent_sha256': 'a' * 64},
                    {'registration_sha256': 'b' * 64}, {'founder_approval_sha256': 'f' * 64},
                    {'candidate_id': str(uuid.uuid4())}, {'issued_offset': '+60'}):
        db = clone(seed_db, 'invalid')
        denied('finalization_rejects_' + next(iter(changes)), tx(db, changes), db)
        assert text('SELECT count(*) FROM turnkey_continuation_intents;', db) == '0'
    db = clone(seed_db, 'long')
    denied('finalization_rejects_more_than_15_minutes', tx(db, ttl=901), db)
    for audit in ('missing', 'late'):
        db = seed(audit, audit=audit)
        denied('finalization_requires_' + audit + '_audit_not_to_be_accepted', tx(db), db)
    db = seed('cancelled', state='cancelled_authorization')
    denied('cancelled_registration_cannot_be_finalized', tx(db), db)
    db = clone(seed_db, 'race')
    before = snapshot(db)
    queries = [tx(db), tx(db)]
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        results = list(pool.map(lambda q: sql(q, db, False), queries))
    assert sum(result.returncode == 0 for result in results) == 1
    assert text(f"SELECT count(*) FROM turnkey_oneoff_creations WHERE id='{CANDIDATE}';", db) == '1'
    assert snapshot(db) == before
    fact('concurrent_finalizations_admit_exactly_one_original_guard_and_preserve_registration')
    denied('duplicate_finalization_cannot_rearm_or_replace_original_guard', tx(db), db)
    denied('original_enrollment_expiry_cannot_be_extended', f"UPDATE native_wallet_enrollments SET expires_at=expires_at+interval '1 hour' WHERE id='{ENROLLMENT}';", db)
    denied('accepted_credential_cannot_be_replaced', f"UPDATE native_wallet_enrollments SET credential_id='different' WHERE id='{ENROLLMENT}';", db)
    db2 = clone(seed_db, 'disconnect')
    sql('SET ROLE azums_staging_wallet_operator;BEGIN;' + statement(db2) + '\n\\q\n', db2)
    assert text('SELECT count(*) FROM turnkey_continuation_intents;', db2) == '0' and snapshot(db2) == original
    fact('disconnect_before_guard_commit_rolls_back_new_authorization_without_losing_key')
    db2 = clone(seed_db, 'runtime')
    denied('ordinary_runtime_cannot_insert_finalization_authorization', 'SET ROLE azums_staging_runtime;BEGIN;' + statement(db2) + 'COMMIT;', db2)
    assert text("SELECT has_column_privilege('azums_staging_wallet_operator','iam_audit','details','SELECT');", db2) == 'f'
    assert text("SELECT has_column_privilege('azums_staging_wallet_operator','iam_audit','created_at','SELECT');", db2) == 't'
    denied('operator_cannot_fabricate_customer_acceptance_audit', f"SET ROLE azums_staging_wallet_operator;INSERT INTO iam_audit(actor_id,action,object_id,request_id) VALUES('{OWNER}','wallet.manual_passkey_ready','{ENROLLMENT}','{uuid.uuid4()}');", db2)
    fact('operator_reads_only_acceptance_metadata_and_cannot_read_details_or_create_audit')
    # Extract the exact production reservation SQL rather than reproduce its predicate.
    rust = (gate.SOURCE / 'crates/identity/src/provider_oneoff.rs').read_text()
    match = re.search(r'db::query\("(UPDATE turnkey_oneoff_creations g SET state=\'reserved\'.*?)"\)', rust)
    assert match
    reserve = json.loads('"' + match[1] + '"').replace('$1', "'" + CANDIDATE + "'::uuid").replace('$2', "'" + INTENT + "'")
    reserve = "SET ROLE azums_staging_wallet_operator;WITH changed AS (" + reserve + ' RETURNING id) SELECT count(*) FROM changed;'
    sql(f"INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES('{uuid.uuid4()}');", db)
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        claimed = list(pool.map(lambda _: text(reserve, db), range(2)))
    assert sorted(claimed) == ['0', '1']
    fact('actual_production_reservation_sql_consumes_one_allowance_under_concurrency')
    denied('consumed_dispatch_counter_cannot_be_reset', f"SET ROLE azums_staging_wallet_operator;UPDATE turnkey_oneoff_creations SET dispatch_attempts=0 WHERE id='{CANDIDATE}';", db)
    db3 = clone(seed_db, 'expiry')
    sql(tx(db3, ttl=2), db3)
    time.sleep(2.1)
    sql(f"INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES('{uuid.uuid4()}');", db3)
    assert text(reserve, db3) == '0'
    fact('expired_new_authorization_does_not_reuse_the_accepted_key_for_dispatch')
    # Durable unknown stays unknown; only append the independently checked result.
    sql(f"UPDATE turnkey_oneoff_creations SET state='unknown',closed_at=clock_timestamp(),closure_sha256=intent_sha256 WHERE id='{CANDIDATE}';", db)
    retained_guard = text(f"SELECT encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex') FROM turnkey_oneoff_creations g WHERE id='{CANDIDATE}';", db)
    activity, child, wallet, root = (str(uuid.uuid4()) for _ in range(4))
    result_sql = f"SET ROLE azums_staging_wallet_operator;INSERT INTO turnkey_oneoff_resolutions(attempt_id,organization_id,enrollment_id,provider_activity,provider_child,provider_wallet,response_sha256,control_sha256,after_child_ids,after_sha256,device_evidence_sha256) VALUES('{CANDIDATE}','{ORG}','{ENROLLMENT}','{activity}','{child}','{wallet}',repeat('5',64),repeat('6',64),{lit(json.dumps([child]))},'{h(json.dumps([child],separators=(',',':')))}',repeat('7',64));"
    sql(result_sql, db)
    assert text(f"SELECT encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex') FROM turnkey_oneoff_creations g WHERE id='{CANDIDATE}';", db) == retained_guard
    fact('positive_original_resolution_is_append_only_and_preserves_unknown_guard')
    sql(f"SET ROLE azums_staging_runtime;UPDATE native_wallet_enrollments SET state='connected',provider_activity='{activity}',provider_suborganization='{child}',provider_wallet='{wallet}',provider_customer_root='{root}' WHERE id='{ENROLLMENT}';", db)
    assert text(f"SELECT state FROM native_wallet_enrollments WHERE id='{ENROLLMENT}';", db) == 'connected'
    fact('retained_expired_registration_connects_only_after_its_exact_original_resolution')
    db4 = clone(seed_db, 'noresult')
    denied('expired_registration_cannot_claim_connection_without_resolution', f"UPDATE native_wallet_enrollments SET state='connected' WHERE id='{ENROLLMENT}';", db4)
    assert text(f"SELECT expires_at::text FROM native_wallet_enrollments WHERE id='{ENROLLMENT}';", db) == text(f"SELECT expires_at::text FROM native_wallet_enrollments WHERE id='{ENROLLMENT}';", seed_db)
    fact('successful_connection_preserves_original_expiry_and_accepted_registration_identity')


def main():
    original = pathlib.Path(__file__).with_name('check_registration_reopen_storage.py').read_text()
    text = original.replace('import validate_registration_reopen as gate', 'import validate_finalization as gate')
    text = text.replace('len(migrations)==70', 'len(migrations)==71')
    needle = "sql('BEGIN;'+migrations[69].read_text()+'COMMIT;')"
    assert text.count(needle) == 1
    text = text.replace(needle, needle + ";sql('BEGIN;'+migrations[70].read_text()+'COMMIT;')")
    needle = '        tx=transaction(database);denied('
    assert text.count(needle) == 1
    text = text.replace(needle, '        finalization_cases(locals())\n' + needle)
    text = text.replace('PASS_LOCAL_UNSIGNED_REGISTRATION_REOPEN_STORAGE', 'PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_STORAGE')
    text = text.replace("'migration70_sha256':source_hashes['migrations/0070_unsigned_registration_reopen.sql']", "'migration71_sha256':source_hashes['migrations/0071_accepted_registration_finalization.sql']")
    text = text.replace("'test_data':'synthetic isolated PostgreSQL, not provider acceptance'", "'test_data':'synthetic isolated PostgreSQL; exact already-authorized local public request binding only; no private keys, real audit records or genuine provider acceptance'")
    namespace = {'__name__': 'isolated_finalization_storage', 'finalization_cases': finalization_cases}
    exec(compile(text, 'isolated_finalization_storage', 'exec'), namespace)
    namespace['main']()


if __name__ == '__main__':
    main()
