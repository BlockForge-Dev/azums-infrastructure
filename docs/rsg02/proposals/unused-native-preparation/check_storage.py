"""Adapt the retained isolated SQL harness without changing prior evidence."""
import re
import sys
import release
from storage_extra import EXTRA


def main():
    text=(release.OLD_HERE/'check_native_window_storage.py').read_text()
    text=text.replace('import validate_native_window as gate','import release as gate')
    text=text.replace('assert len(migrations) == 72','assert len(migrations) == 73')
    readiness="            if run(['docker', 'exec', name, 'pg_isready', '-U', 'local_dba', '-d', database], False).returncode == 0:"
    assert text.count(readiness)==1
    text=text.replace(readiness,"            logs=run(['docker','logs',name],False)\n            initialized=b'PostgreSQL init process complete; ready for start up.' in logs.stdout+logs.stderr\n"+readiness.replace('if run(', 'if initialized and run('))
    text=text.replace("        assert retained() == initial\n        fact('schema71_to72", "        sql('BEGIN;' + migrations[72].read_text() + 'COMMIT;')\n        assert retained() == initial\n        fact('schema71_to73")
    # Shift only synthetic historical fixture dates far enough into the past to
    # represent the real pre-existing window without sleeping/changing clocks.
    text=re.sub(r'epoch-(\d+)',lambda m:'epoch-'+str(int(m[1])+10000),text)
    anchor="        status='PASS_LOCAL_NATIVE_DEVICE_WINDOW_STORAGE' if migration72.read_bytes() == migrations[71].read_bytes() else 'PASS_LOCAL_DRAFT_NATIVE_DEVICE_WINDOW_STORAGE'"
    assert text.count(anchor)==1
    text=text.replace(anchor,EXTRA+'\n'+anchor)
    namespace={'__name__':'isolated_unused_preparation_storage','__file__':str(release.OLD_HERE/'check_native_window_storage.py')}
    sys.path.insert(0,str(release.OLD_HERE))
    exec(compile(text,'isolated_unused_preparation_storage','exec'),namespace)
    namespace['main']()


if __name__=='__main__':main()
