"""Actual source-bound Linux authority/startup probe for schema74."""
import argparse,importlib.util
from pathlib import Path
import release

def source():
    path=release.ROOT/'docs/rsg02/proposals/unused-native-preparation/check_linux.py'
    spec=importlib.util.spec_from_file_location('retained_schema73_runtime_wrapper',path);prior=importlib.util.module_from_spec(spec);spec.loader.exec_module(prior)
    text=prior.source().replace("'73', harness)","'74', harness)").replace('schema73','schema74').replace('runtime73','runtime74').replace('45_to_73','45_to_74')
    marker="        sql('REVOKE INSERT ON public.turnkey_native_unused_preparation_reviews FROM azums_staging_runtime;')\n"
    assert text.count(marker)==1
    extra=''
    for table,name in [('turnkey_native_setup_sessions','setup_session'),('turnkey_native_setup_preparations','setup_preparation')]:
        extra+="        sql('GRANT INSERT ON public."+table+" TO azums_staging_runtime;')\n        cli('startup_rejects_"+name+"_insert_leak','azums_staging_runtime',success=False)\n        sql('REVOKE INSERT ON public."+table+" FROM azums_staging_runtime;')\n"
    text=text.replace(marker,marker+extra)
    anchor="    assert release.manifest() == manifest\n    save(folder/'linux-runtime-result.json', proof)"
    assert text.count(anchor)==1
    checks=''
    for name in ['setup_session','setup_preparation']:
        checks+="    assert any(item['check']=='startup_rejects_"+name+"_insert_leak' and item['status']=='PASS' for item in proof['underlying_check']['facts'])\n"
    text=text.replace(anchor,checks+anchor)
    compile(text,'schema74_actual_linux_probe','exec');return text

def main(folder):
    namespace={'__name__':'local_schema74_runtime'};exec(compile(source(),'schema74_actual_linux_probe','exec'),namespace);namespace['main'](folder)

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('folder',type=Path);main(parser.parse_args().folder)
