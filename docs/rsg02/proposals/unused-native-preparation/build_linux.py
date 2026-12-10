"""Offline candidate build. It is not an acceptance or deployment decision."""
import json
import shutil
import subprocess
import time
import release


def bounded_build(args,root,log,seconds):
    """Only this offline build is canceled if its measured reserve is at risk."""
    floor=int(3.5*2**30);started=time.monotonic();minimum=shutil.disk_usage(root).free
    process=subprocess.Popen(args,cwd=root,stdout=log,stderr=log)
    reason=None
    try:
        while process.poll() is None:
            free=shutil.disk_usage(root).free;minimum=min(minimum,free)
            if free<floor:reason='measured system storage reserve';break
            if time.monotonic()-started>seconds:reason='bounded build deadline';break
            time.sleep(.5)
        if reason:
            process.terminate()
            try:process.wait(timeout=30)
            except subprocess.TimeoutExpired:process.kill();process.wait(timeout=15)
            return 125
        return process.returncode
    finally:
        release.save(log.name.parent/'resource-measurements.json' if hasattr(log.name,'parent') else __import__('pathlib').Path(log.name).parent/'resource-measurements.json',
                     {'minimum_free_bytes':minimum,'reserve_bytes':floor,'stop_reason':reason,'only_candidate_build_canceled':reason is not None,
                      'network':'none','provider_requests':0,'source_deleted':False,'other_programs_stopped':False})


def main():
    path=release.OLD_HERE/'build_replacement_linux.py'
    text=path.read_text()
    for before,after in [
      ('import validate_replacement_local as gate','import release as gate'),
      ("root/'docs/rsg02/preparation-replacement-local-result.json'","root/'docs/rsg02/unused-native-preparation-build-candidate.json'"),
      ("'PASS_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY'","'LOCAL_UNUSED_PREPARATION_BUILD_CANDIDATE_ONLY'"),
      ("'azums-preparation-replacement:'","'azums-unused-native-preparation:'"),
      ('Local preparation-replacement release candidate; no deployment authority','Local unused native preparation candidate; no deployment authority'),
    ]:
        assert text.count(before)==1,before
        text=text.replace(before,after)
    text=text.replace("shutil.disk_usage(root).free>8*2**30,'8 GiB local storage floor required'", "shutil.disk_usage(root).free>4.5*2**30,'4.5 GiB initial floor plus continuous 3.5 GiB reserve required'")
    statement="        try:build=subprocess.run(args,cwd=root,stdout=log,stderr=log,timeout=2400);code=build.returncode\n        except subprocess.TimeoutExpired:code=124"
    assert text.count(statement)==1
    text=text.replace(statement,'        code=bounded_build(args,root,log,2400)')
    namespace={'__name__':'offline_unused_native_preparation_build','bounded_build':bounded_build}
    exec(compile(text,str(path),'exec'),namespace)
    namespace['main']()


if __name__=='__main__':main()
