"""Disposable retained/fresh backup upgrade proof through the actual schema-70 image."""
import difflib
import pathlib
import registration_reopen_release as release


def adapted():
    original = (release.HERE / 'clone_acceptance.py').read_text()
    replacements = {
        "assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='45'":
            "before_version=int(sql('SELECT count(*) FROM _sqlx_migrations WHERE success;'));assert before_version in (45,68,69)\n        sequence_before=json.loads(sql(\"SELECT coalesce(json_agg(row_to_json(s) ORDER BY sequencename),'[]'::json) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public') s\"))",
        "assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='68'":
            "assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='70'",
        "where=' WHERE version<=45' if table=='_sqlx_migrations' else ''":
            "where=' WHERE version<='+str(before_version) if table=='_sqlx_migrations' else ''",
        'facts.update(migrations_before=45,migrations_after=68,':
            '''sequence_names=','.join("'"+row['sequencename'].replace("'","''")+"'" for row in sequence_before)
            sequence_after=json.loads(sql("SELECT coalesce(json_agg(row_to_json(s) ORDER BY sequencename),'[]'::json) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public' AND sequencename=ANY(ARRAY["+sequence_names+"]::text[])) s"))
            assert sequence_after==sequence_before,'Original sequence values changed'
            facts.update(original_sequences_unchanged=True,migrations_before=before_version,migrations_after=70,'''
    }
    changed = original
    for old, new in replacements.items():
        assert changed.count(old) == 1
        changed = changed.replace(old, new)
    compile(changed, 'local_schema70_clone_probe', 'exec')
    return original, changed


def make_probe(folder, deadline, image, expected_snapshot=None):
    original, changed = adapted()
    namespace = {'__name__': 'local_schema70_clone_probe', '__file__': str(release.HERE / 'clone_acceptance.py')}
    exec(compile(changed, 'local_schema70_clone_probe', 'exec'), namespace)
    namespace.update(ROOT=release.SOURCE, IMAGE=image, SOURCE=release.helper.fingerprint(release.candidate.manifest()))
    return namespace['make_probe'](folder, deadline, expected_snapshot)
