"""Offline release-profile build with existing strict local resource limits."""
import pathlib,shutil,subprocess,time
import release


def bounded_build(args,root,log,seconds):
    floor=int(3.5*2**30);started=time.monotonic();minimum=shutil.disk_usage(root).free
    process=subprocess.Popen(args,cwd=root,stdout=log,stderr=log)
    reason=None;tree_exit=None
    try:
        while process.poll() is None:
            free=shutil.disk_usage(root).free;minimum=min(minimum,free)
            if free<floor:reason='measured system storage reserve';break
            if time.monotonic()-started>seconds:reason='bounded build deadline';break
            time.sleep(.5)
        if reason:
            # Stop the owned client AND its buildx child while the parent PID
            # still exists. Killing only docker.exe previously orphaned buildx.
            stopped=subprocess.run(['taskkill.exe','/PID',str(process.pid),'/T','/F'],capture_output=True,timeout=15)
            tree_exit=stopped.returncode
            try:process.wait(timeout=15)
            except subprocess.TimeoutExpired:process.kill();process.wait(timeout=5)
            return 125
        return process.returncode
    finally:
        release.save(pathlib.Path(log.name).parent/'resource-measurements.json',
          {'minimum_free_bytes':minimum,'reserve_bytes':floor,'stop_reason':reason,'only_candidate_build_canceled':reason is not None and tree_exit==0,
           'windows_process_tree_termination_used':reason is not None,'tree_termination_exit_code':tree_exit,'network':'none','provider_requests':0,
           'source_deleted':False,'other_programs_stopped':False})

def main():
    text=(release.ROOT/'docs/rsg02/proposals/unused-native-preparation/build_linux.py').read_text(encoding='utf-8')
    for before,after in [('unused-native-preparation-build-candidate.json','setup-session-build-candidate.json'),
                         ('LOCAL_UNUSED_PREPARATION_BUILD_CANDIDATE_ONLY','LOCAL_SETUP_SESSION_BUILD_CANDIDATE_ONLY'),
                         ('azums-unused-native-preparation:','azums-bounded-native-setup:')]:
        assert text.count(before)==1,before;text=text.replace(before,after)
    start,stop=text.index('def bounded_build('),text.index('def main():')
    text=text[:start]+text[stop:]
    namespace={'__name__':'offline_bounded_setup_session_build','bounded_build':bounded_build}
    exec(compile(text,'offline_bounded_setup_session_build','exec'),namespace);namespace['main']()

if __name__=='__main__':main()
