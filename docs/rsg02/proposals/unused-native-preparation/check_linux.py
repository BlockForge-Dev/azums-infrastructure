"""Bound the retained runtime authority probe to schema73, without weakening it."""
import argparse
from pathlib import Path
import release


def source():
    original=(release.OLD_HERE/'check_native_window_linux.py').read_text()
    text=original.replace('import native_window_release as release','import release')
    text=text.replace("Path(__file__).with_name('export_replacement_linux.py')","release.OLD_HERE/'export_replacement_linux.py'")
    # The source helper still has a schema71 oracle. Only its terminal version
    # changes; intermediate migrations, role checks and deadlines are retained.
    text=text.replace("'import native_window_release as gate'","'import release as gate'")
    text=text.replace("'runtime72-'","'runtime73-'")
    text=text.replace("'72', harness)","'73', harness)")
    text=text.replace('45_to_72','45_to_73').replace('schema72','schema73').replace('native72-warm','native73-warm')
    marker="        sql('REVOKE UPDATE(dispatch_attempts) ON public.turnkey_native_device_windows FROM azums_staging_runtime;')\n"
    assert text.count(marker)==1
    text=text.replace(marker,marker+"        sql('GRANT INSERT ON public.turnkey_native_unused_preparation_reviews TO azums_staging_runtime;')\n        cli('startup_rejects_unused_review_insert_leak','azums_staging_runtime',success=False)\n        sql('REVOKE INSERT ON public.turnkey_native_unused_preparation_reviews FROM azums_staging_runtime;')\n")
    text=text.replace('terminal version 71 to 72; add native dispatch-column privilege rejection','terminal version 71 to 73; add native dispatch-column and replacement-review privilege rejection')
    check="    assert release.manifest() == manifest\n    save(folder/'linux-runtime-result.json', proof)"
    assert text.count(check)==1
    text=text.replace(check,"    assert any(item['check'] == 'startup_rejects_unused_review_insert_leak' and item['status'] == 'PASS' for item in proof['underlying_check']['facts'])\n"+check)
    text=text.replace("sorted({built['image_id'], exported['oci_config_digest']})","[built['image_id']]")
    compile(text,'schema73-linux-runtime-adapter','exec')
    return text


def main(folder):
    namespace={'__name__':'local_unused_preparation_runtime'}
    exec(compile(source(),'schema73-linux-runtime-adapter','exec'),namespace)
    namespace['main'](folder)


if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('folder',type=Path)
    main(parser.parse_args().folder)
