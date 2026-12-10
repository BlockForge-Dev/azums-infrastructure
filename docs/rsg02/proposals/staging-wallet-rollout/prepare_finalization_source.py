"""Isolate schema70 for local accepted-passkey finalization repair; no external I/O."""
import json
import shutil
import validate_registration_reopen as previous

ROOT = previous.ROOT
BASE = previous.prep.base.approved.BASE / 'accepted-passkey-finalization-local'
SOURCE = BASE / 'source'
helper = previous.helper


def main():
    baseline = previous.manifest()
    assert helper.fingerprint(baseline) == '73d76a5a0ffb1470521328148f0517baa9bb532e5a6c2e12f289c2deade597e8'
    assert not BASE.exists()
    BASE.mkdir()
    helper.backup.protect_private(BASE)
    for name, digest in baseline.items():
        target = SOURCE / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(previous.SOURCE / name, target)
        assert helper.sha(target) == digest
    helper.controller.save(BASE / 'base-source-hashes.json', baseline)
    helper.controller.save(BASE / 'scope.json', {
        'status': 'LOCAL_REPAIR_ONLY_NO_EXTERNAL_ACTION',
        'authority': 'Standing founder direction to finish the wallet workflow with recommended routine repairs, without repeated document approvals',
        'candidate_id': '314db30e-3943-47f9-9409-8db7f479451b',
        'enrollment_id': '9742feda-e642-423e-b492-e6fbecb075f3',
        'intent_sha256': '98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d',
        'purpose': 'Separate timely accepted customer registration from a fresh bounded provider-creation authorization; preserve old deadlines and all guards',
        'provider_queries': 0, 'vps_sessions': 0, 'deployment_authorized_by_this_record': False,
        'provider_creation_authorized_by_this_record': False, 'funds_authorized': False,
        'new_native_provider_device_approval_required': True,
        'diagnostic_registration_or_audit_export': 'not performed; rejected helper removed; acceptance predicates evaluated server-side'})
    print(json.dumps({'status': 'PASS_ISOLATED_SCHEMA70_FOR_LOCAL_FINALIZATION_REPAIR', 'files': len(baseline), 'provider_requests': 0}), flush=True)


if __name__ == '__main__':
    main()
