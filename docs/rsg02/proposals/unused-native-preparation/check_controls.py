"""Rerun retained coordinator tests against the changed controllers, offline."""
import difflib
import hashlib
import json
import sys
import types
import unittest
import uuid
import release


def main():
    folder=release.BASE/('execution-tests-'+uuid.uuid4().hex[:10]);folder.mkdir()
    old=release.ROOT/'docs/rsg02/proposals/native72-execution'
    suite=unittest.TestSuite();bindings=[]
    for name in ['test_local.py','test_remote.py','test_workflow.py','test_coordinator_scenarios.py']:
        original=(old/name).read_text();text=original
        if name=='test_remote.py':
            text=text.replace("return '72|72'","return '73|73'")
            text=text.replace("            return '0'","            if 'FROM turnkey_native_device_windows' in query:return '1'\n            return '0'")
            text=text.replace("lambda query:'1' if 'FROM turnkey_native_device_windows' in query else prior(query)","lambda query:'2' if 'FROM turnkey_native_device_windows' in query else prior(query)")
            text=text.replace("s.command=command;s.sql=lambda q:body","s.command=command;s.sql=lambda q:body;s.append_review=lambda approval:None")
        if name=='test_coordinator_scenarios.py':
            text=text.replace("'window_started':False}","'window_started':False,'server_epoch':__import__('time').time()}")
            text=text.replace('SimpleNamespace(returncode=0)','SimpleNamespace(returncode=0,stderr=b\'\')')
        target=folder/name;target.write_text(text,encoding='utf-8')
        (folder/(name+'.diff')).write_text(''.join(difflib.unified_diff(original.splitlines(True),text.splitlines(True),fromfile='prior/'+name,tofile='bound/'+name)),encoding='utf-8')
        module=types.ModuleType(name[:-3]);module.__file__=str(target)
        exec(compile(text,str(target),'exec'),module.__dict__)
        suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(module))
        bindings.append({'prior':name,'prior_sha256':hashlib.sha256(original.encode()).hexdigest(),'bound_sha256':hashlib.sha256(text.encode()).hexdigest()})
    import test_execution,test_clock_alignment
    suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(test_execution))
    suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(test_clock_alignment))
    with (folder/'tests.log').open('w',encoding='utf-8') as log:
        result=unittest.TextTestRunner(stream=log,verbosity=2).run(suite)
    record={'status':'PASS_LOCAL_SCHEMA73_EXECUTION_CONTROLS_ONLY' if result.wasSuccessful() else 'FAIL_LOCAL_SCHEMA73_EXECUTION_CONTROLS',
            'tests_passed':result.testsRun-len(result.failures)-len(result.errors),'tests_run':result.testsRun,
            'failures':len(result.failures),'errors':len(result.errors),'retained_harness_bindings':bindings,
            'helper_hashes':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(release.HERE.iterdir()) if p.is_file()},
            'inherited_helper_hashes':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(release.OLD_HERE.iterdir()) if p.is_file()},
            'log':(folder/'tests.log').relative_to(release.ROOT).as_posix(),'log_sha256':hashlib.sha256((folder/'tests.log').read_bytes()).hexdigest(),
            'provider_queries':0,'ssh_sessions':0,'genuine_wallet_acceptance':False}
    release.save(folder/'result.json',record)
    print(json.dumps({'status':record['status'],'tests_run':record['tests_run'],'failures':record['failures'],'errors':record['errors'],'folder':str(folder)}))
    if not result.wasSuccessful():print((folder/'tests.log').read_text());raise SystemExit(1)


if __name__=='__main__':main()
