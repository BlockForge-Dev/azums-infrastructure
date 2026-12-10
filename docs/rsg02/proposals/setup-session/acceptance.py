"""Validate complete local execution evidence before issuing any authority."""
import hashlib
from pathlib import Path
import release


def validate(record):
    assert record['status']=='PASS_LOCAL_BOUNDED_SETUP_EXECUTION_CONTROLS_ONLY'
    assert record['tests_run']>=53 and record['failures']==record['errors']==0
    assert record['source_sha256']==release.approved.f.fingerprint(release.manifest())
    proof=record['actual_cleanup_process']
    assert proof['status']=='PASS_ACTUAL_PRIVATE_CASE_WATCHDOG_SUBPROCESS_AND_EXPIRY'
    for folder,key in [(release.HERE,'helper_hashes'),(release.OLD_HERE,'inherited_helper_hashes')]:
        expected={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.iterdir() if p.is_file()}
        assert record[key]==expected,'Complete helper manifest must match accepted bytes'
    log=release.ROOT/record['log']
    assert log.resolve().is_relative_to(release.BASE.resolve())
    assert hashlib.sha256(log.read_bytes()).hexdigest()==record['log_sha256']
