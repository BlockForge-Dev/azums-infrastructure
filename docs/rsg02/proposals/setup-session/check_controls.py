"""Retained regressions bound to new controls, plus actual subprocess proofs."""
import contextlib,difflib,hashlib,json,types,unittest,uuid
import release

def main():
    folder=release.BASE/('execution-tests-'+uuid.uuid4().hex[:10]);folder.mkdir()
    old=release.ROOT/'docs/rsg02/proposals/native72-execution'
    suite=unittest.TestSuite();bindings=[]
    # Retain directly applicable no-retry and framing regressions. The changed
    # remote preflight and ownership-file test is replaced by actual path tests.
    for name in ['test_local.py','test_workflow.py','test_coordinator_scenarios.py']:
        original=(old/name).read_text(encoding='utf-8');text=original
        if name=='test_coordinator_scenarios.py':
            text=text.replace("        stack.enter_context(patch.object(workflow.local,'sha'", "        import acceptance\n        stack.enter_context(patch.object(acceptance,'validate',return_value=None))\n        stack.enter_context(patch.object(workflow.local,'sha'")
            text=text.replace("'window_started':False}","'window_started':False,'server_epoch':__import__('time').time()}")
            text=text.replace('SimpleNamespace(returncode=0)',"SimpleNamespace(returncode=0,stderr=b'')")
            text=text.replace("['prepare','reserve','reconcile','connect-reader','finish']","['prepare','reconcile','connect-reader','finish']")
            text=text.replace("        stack.enter_context(patch.object(workflow.local,'sha'", "        import check_cleanup_process\n        stack.enter_context(patch.object(check_cleanup_process,'main',return_value={'synthetic_fixture':True}))\n        stack.enter_context(patch.object(workflow.local,'sha'")
        target=folder/name;target.write_text(text,encoding='utf-8')
        (folder/(name+'.diff')).write_text(''.join(difflib.unified_diff(original.splitlines(True),text.splitlines(True),fromfile='retained/'+name,tofile='bound/'+name)),encoding='utf-8')
        module=types.ModuleType(name[:-3]);module.__file__=str(target);exec(compile(text,str(target),'exec'),module.__dict__)
        suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(module));bindings.append({'prior':name,'prior_sha256':hashlib.sha256(original.encode()).hexdigest(),'bound_sha256':hashlib.sha256(text.encode()).hexdigest()})
    import test_controls
    suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(test_controls))
    import test_clock_alignment
    suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(test_clock_alignment))
    remote_tests=(old/'test_remote.py').read_text(encoding='utf-8')
    module=types.ModuleType('retained_remote_tests');exec(compile(remote_tests,'retained_remote_tests','exec'),module.__dict__)
    for name in ['test_sql_cannot_mutate','test_library_hash_mismatch_rejected',
                 'test_creation_command_is_claimed_before_call_and_cannot_repeat',
                 'test_provider_read_ceiling_rejects_before_call','test_empty_close_response_records_closure',
                 'test_uncertain_cleanup_keeps_independent_watchdog',
                 'test_finish_uses_runtime_readonly_proof_and_preserves_acceptance','test_no_acceptance_when_proof_missing']:
        suite.addTest(module.Tests(name))
    # Same retained cryptographic/expiry/no-replay tests, bound to the explicit
    # new module. Their fixtures stay isolated and prove no genuine ownership.
    old_capsule=(release.OLD_HERE/'test_native_create_capsule.py').read_text(encoding='utf-8')
    assert old_capsule.count('import native_create_capsule as gate')==1
    bound=old_capsule.replace('import native_create_capsule as gate','from capsule_binding import capsule as gate')
    module=types.ModuleType('retained_capsule_tests');exec(compile(bound,'retained_capsule_tests','exec'),module.__dict__);suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(module))
    with (folder/'tests.log').open('w',encoding='utf-8') as log,contextlib.redirect_stdout(log):
        result=unittest.TextTestRunner(stream=log,verbosity=2).run(suite)
    from check_cleanup_process import main as process_proof
    actual=process_proof() if result.wasSuccessful() else None
    record={'status':'PASS_LOCAL_BOUNDED_SETUP_EXECUTION_CONTROLS_ONLY' if result.wasSuccessful() and actual else 'FAIL_LOCAL_BOUNDED_SETUP_EXECUTION_CONTROLS',
      'tests_run':result.testsRun,'failures':len(result.failures),'errors':len(result.errors),'actual_cleanup_process':actual,'retained_harness_bindings':bindings,
      'helper_hashes':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(release.HERE.iterdir()) if p.is_file()},
      'inherited_helper_hashes':{p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(release.OLD_HERE.iterdir()) if p.is_file()},
      'log':(folder/'tests.log').relative_to(release.ROOT).as_posix(),'log_sha256':hashlib.sha256((folder/'tests.log').read_bytes()).hexdigest(),
      'source_sha256':release.approved.f.fingerprint(release.manifest()),'provider_queries':0,'ssh_sessions':0,'genuine_wallet_acceptance':False}
    release.save(folder/'result.json',record)
    print(json.dumps({'status':record['status'],'tests_run':record['tests_run'],'failures':record['failures'],'errors':record['errors'],'folder':str(folder)}))
    if not result.wasSuccessful():print((folder/'tests.log').read_text());raise SystemExit(1)

if __name__=='__main__':main()
