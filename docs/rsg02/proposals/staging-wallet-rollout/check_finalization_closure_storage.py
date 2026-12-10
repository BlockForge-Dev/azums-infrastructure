"""Test the exact private closure SQL on disposable, synthetic PostgreSQL only."""
import pathlib
import check_finalization_storage as existing
from finalization_device_remote import close_sql


def main():
    path = pathlib.Path(existing.__file__)
    source = path.read_text(encoding='utf-8')
    marker = '\n\ndef main():\n'
    assert source.count(marker) == 1
    extra = '''
    # Exact application-independent operator closure, enforced by existing
    # immutable database guards. Every row here is a disposable fixture.
    from finalization_device_remote import close_sql
    for consumed in (False, True):
        close_db = clone(seed_db, 'close_consumed' if consumed else 'close_prepared')
        sql(tx(close_db), close_db)
        enrollment_before = snapshot(close_db)
        expiry_before = text(f"SELECT expires_at::text FROM turnkey_oneoff_creations WHERE id='{CANDIDATE}';", close_db)
        if consumed:
            sql("SET ROLE azums_staging_runtime;INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES('"+str(uuid.uuid4())+"');", close_db)
            assert text(reserve, close_db) == '1'
        sql('SET ROLE azums_staging_wallet_operator;'+close_sql('7'*64), close_db)
        expected = 'unknown|1' if consumed else 'expired|0'
        assert text(f"SELECT state||'|'||dispatch_attempts FROM turnkey_oneoff_creations WHERE id='{CANDIDATE}';", close_db) == expected
        assert snapshot(close_db) == enrollment_before
        assert text(f"SELECT expires_at::text FROM turnkey_oneoff_creations WHERE id='{CANDIDATE}';", close_db) == expiry_before
        count_before = text(f"SELECT count(*) FROM turnkey_oneoff_events WHERE attempt_id='{CANDIDATE}';", close_db)
        closed_before = text(f"SELECT encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex') FROM turnkey_oneoff_creations g WHERE id='{CANDIDATE}';", close_db)
        sql('SET ROLE azums_staging_wallet_operator;'+close_sql('8'*64), close_db)
        assert text(f"SELECT count(*) FROM turnkey_oneoff_events WHERE attempt_id='{CANDIDATE}';", close_db) == count_before
        assert text(f"SELECT encode(sha256(convert_to(to_jsonb(g)::text,'UTF8')),'hex') FROM turnkey_oneoff_creations g WHERE id='{CANDIDATE}';", close_db) == closed_before
        assert text('SELECT count(*) FROM turnkey_continuation_intents;', close_db) == '1'
        fact('exact_private_close_preserves_registration_deadline_counter_and_history_'+expected.replace('|','_'))
        assert text(reserve, close_db) == '0'
        fact('closed_allowance_cannot_dispatch_again_'+expected.replace('|','_'))
'''
    # Insert inside the original finalization function, preserving old evidence
    # and controllers. Its existing isolated harness supplies fresh databases.
    source = source.replace(marker, '\n' + extra + marker)
    source = source.replace('PASS_LOCAL_ACCEPTED_PASSKEY_FINALIZATION_STORAGE',
                            'PASS_LOCAL_FINALIZATION_CLOSURE_AND_STORAGE')
    compile(source, 'isolated_closure_storage', 'exec')
    namespace = {'__name__':'isolated_closure_storage', '__file__':str(path)}
    exec(compile(source, 'isolated_closure_storage', 'exec'), namespace)
    namespace['main']()


if __name__ == '__main__':
    main()
