"""Local backup clone proof for schema73 ->74. No live export on import."""
import importlib.util
import release

def adapted():
    path=release.ROOT/'docs/rsg02/proposals/unused-native-preparation/clone.py'
    spec=importlib.util.spec_from_file_location('retained_schema73_clone',path);prior=importlib.util.module_from_spec(spec);spec.loader.exec_module(prior)
    original,text=prior.adapted()
    for before,after in [('before_version in (45,68,69,70,71,72)','before_version in (45,68,69,70,71,72,73)'),
                         ("success;')=='73'","success;')=='74'"),('migrations_after=73,','migrations_after=74,')]:
        assert text.count(before)==1,before;text=text.replace(before,after)
    compile(text,'schema74_clone_probe','exec');return original,text

def make_probe(folder,deadline,image,expected_snapshot=None):
    _,text=adapted();namespace={'__name__':'local_schema74_clone','__file__':str(release.OLD_HERE/'clone_acceptance.py')}
    exec(compile(text,'schema74_clone_probe','exec'),namespace)
    namespace.update(ROOT=release.SOURCE,IMAGE=image,SOURCE=release.approved.f.fingerprint(release.manifest()))
    return namespace['make_probe'](folder,deadline,expected_snapshot)
