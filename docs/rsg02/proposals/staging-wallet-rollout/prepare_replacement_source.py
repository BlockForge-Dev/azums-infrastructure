"""Create the approved isolated local source; never mutate accepted application."""
import datetime
import hashlib
import json
from pathlib import Path
import shutil
import enrollment_run as approved


def main():
    approved.verify()
    root, base = approved.ROOT, approved.BASE
    folder = base / "preparation-replacement-local"
    folder.mkdir(exist_ok=False)
    approved.f.backup.protect_private(folder)
    manifest = approved.f.sources()
    assert approved.f.fingerprint(manifest) == approved.f.adapter.SOURCE
    source = folder / "source"
    for relative, expected in manifest.items():
        target = source / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / relative, target)
        assert approved.f.sha(target) == expected
    request = root / "docs/rsg02/PREPARATION-REPLACEMENT-LOCAL-REVIEW.md"
    record = {
        "status": "APPROVED_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY",
        "approval_reference": "2026-11-23:user_reply_Approve_the_local-only_repair",
        "approval_question_reference": "request_user_input_async:local-only replacement repair",
        "user_answer": "Approve the local-only repair",
        "request": request.relative_to(root).as_posix(), "request_sha256": approved.f.sha(request),
        "recorded_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "accepted_base_source_sha256": approved.f.adapter.SOURCE,
        "source": source.relative_to(root).as_posix(),
        "provider_calls": 0, "ssh_sessions": 0, "deployments": 0,
        "wallet_creation_authorized": False,
    }
    # Bind the literal user reply to the reviewed document, never a CLI flag.
    approved.f.controller.save(folder / "authorization.json", record)
    approved.f.controller.save(folder / "base-source-hashes.json", manifest)
    assert approved.f.sources() == manifest
    print(json.dumps({"status": record["status"], "source": str(source), "files": len(manifest)}))


if __name__ == "__main__": main()
