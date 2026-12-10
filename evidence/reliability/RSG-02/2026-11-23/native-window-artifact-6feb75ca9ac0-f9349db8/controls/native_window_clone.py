"""Prepare the existing isolated backup-upgrade proof for schema72.

No live database export, provider call or SSH session occurs on import. Actual
staging-data export/restore still requires its separate bounded approval.
"""
import finalization_clone as previous
import native_window_release as release


def adapted():
    original, changed = previous.adapted()
    for before, after in [
        ('before_version in (45,68,69,70)', 'before_version in (45,68,69,70,71)'),
        ("success;')=='71'", "success;')=='72'"),
        ('migrations_after=71,', 'migrations_after=72,'),
    ]:
        assert changed.count(before) == 1, before
        changed = changed.replace(before, after)
    compile(changed, 'local_schema72_clone_probe', 'exec')
    return original, changed


def make_probe(folder, deadline, image, expected_snapshot=None):
    _, changed = adapted()
    namespace = {'__name__': 'local_schema72_clone_probe',
                 '__file__': str(release.validation.HERE/'clone_acceptance.py')}
    exec(compile(changed, 'local_schema72_clone_probe', 'exec'), namespace)
    namespace.update(ROOT=release.SOURCE, IMAGE=image,
                     SOURCE=release.approved.f.fingerprint(release.manifest()))
    return namespace['make_probe'](folder, deadline, expected_snapshot)
