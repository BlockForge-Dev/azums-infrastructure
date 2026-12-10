"""Retained 52 SQL checks plus bounded-session cases, all isolated."""
import importlib.util,re,sys
import release
from storage_extra import EXTRA

def main():
    previous=release.ROOT/'docs/rsg02/proposals/unused-native-preparation/storage_extra.py'
    spec=importlib.util.spec_from_file_location('retained_unused_preparation_cases',previous);old=importlib.util.module_from_spec(spec);spec.loader.exec_module(old)
    text=(release.OLD_HERE/'check_native_window_storage.py').read_text(encoding='utf-8')
    text=text.replace('import validate_native_window as gate','import release as gate').replace('assert len(migrations) == 72','assert len(migrations) == 74')
    text=text.replace("result={'status':status,'facts':facts,", "result={'status':status,'facts':facts,'source_sha256':gate.approved.f.fingerprint(snapshot),")
    ready="            if run(['docker', 'exec', name, 'pg_isready', '-U', 'local_dba', '-d', database], False).returncode == 0:"
    assert text.count(ready)==1
    text=text.replace(ready,"            logs=run(['docker','logs',name],False)\n            initialized=b'PostgreSQL init process complete; ready for start up.' in logs.stdout+logs.stderr\n"+ready.replace('if run(','if initialized and run('))
    text=text.replace("        assert retained() == initial\n        fact('schema71_to72","        sql('BEGIN;' + migrations[72].read_text() + migrations[73].read_text() + 'COMMIT;')\n        assert retained() == initial\n        fact('schema71_to74")
    text=re.sub(r'epoch-(\d+)',lambda m:'epoch-'+str(int(m[1])+10000),text)
    anchor="        status='PASS_LOCAL_NATIVE_DEVICE_WINDOW_STORAGE' if migration72.read_bytes() == migrations[71].read_bytes() else 'PASS_LOCAL_DRAFT_NATIVE_DEVICE_WINDOW_STORAGE'"
    assert text.count(anchor)==1
    text=text.replace(anchor,old.EXTRA+'\n'+EXTRA+'\n'+anchor)
    namespace={'__name__':'isolated_setup_session_storage','__file__':str(release.OLD_HERE/'check_native_window_storage.py')}
    exec(compile(text,'isolated_setup_session_storage','exec'),namespace);namespace['main']()

if __name__=='__main__':main()
