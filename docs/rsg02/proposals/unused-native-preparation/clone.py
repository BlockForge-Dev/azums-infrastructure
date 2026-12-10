"""Isolated real-backup proof for schema72 ->73; no hosted calls on import."""
import release
import native_window_clone as prior


def adapted():
    original,text=prior.adapted()
    for before,after in [
        ('before_version in (45,68,69,70,71)','before_version in (45,68,69,70,71,72)'),
        ("success;')=='72'","success;')=='73'"),
        ('migrations_after=72,','migrations_after=73,'),
    ]:
        assert text.count(before)==1,before
        text=text.replace(before,after)
    compile(text,'local_schema73_clone_probe','exec')
    return original,text


def make_probe(folder,deadline,image,expected_snapshot=None):
    _,text=adapted()
    namespace={'__name__':'local_schema73_clone_probe','__file__':str(release.OLD_HERE/'clone_acceptance.py')}
    exec(compile(text,'local_schema73_clone_probe','exec'),namespace)
    namespace.update(ROOT=release.SOURCE,IMAGE=image,SOURCE=release.approved.f.fingerprint(release.manifest()))
    return namespace['make_probe'](folder,deadline,expected_snapshot)
