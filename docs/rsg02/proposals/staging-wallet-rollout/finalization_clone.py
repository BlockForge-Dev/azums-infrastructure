"""Verify a disposable encrypted backup upgrade to schema71; no external reads."""
import finalization_release as release
import registration_reopen_clone as previous


def adapted():
    original, changed = previous.adapted()
    assert "before_version in (45,68,69)" in changed
    changed = changed.replace('before_version in (45,68,69)', 'before_version in (45,68,69,70)')
    changed = changed.replace("success;')=='70'", "success;')=='71'")
    changed = changed.replace('migrations_after=70,', 'migrations_after=71,')
    compile(changed, 'local_schema71_clone_probe', 'exec')
    return original, changed


def make_probe(folder, deadline, image, expected_snapshot=None):
    _, changed = adapted()
    namespace = {'__name__': 'local_schema71_clone_probe', '__file__': str(release.HERE / 'clone_acceptance.py')}
    exec(compile(changed, 'local_schema71_clone_probe', 'exec'), namespace)
    namespace.update(ROOT=release.SOURCE, IMAGE=image, SOURCE=release.helper.fingerprint(release.candidate.manifest()))
    return namespace['make_probe'](folder, deadline, expected_snapshot)
