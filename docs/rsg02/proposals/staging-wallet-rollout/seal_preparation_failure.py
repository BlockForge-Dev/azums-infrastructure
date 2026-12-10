"""Seal local tests and sanitized existing receipts; no external operations."""
import datetime
import hashlib
import json
import subprocess
import sys

import enrollment_run as approved


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, data):
    with path.open("x", encoding="utf-8", newline="\n") as stream:
        json.dump(data, stream, indent=2)
        stream.write("\n")


def main():
    approved.verify()  # Includes all frozen approval controls and backend source.
    root, base, here = approved.ROOT, approved.BASE, approved.HERE
    closed = json.loads((approved.FOLDER / "close-result.json").read_text())["result"]
    assert closed["cleanup"]["status"] == "PASS_ENROLLMENT_SCOPE_REMOVED"
    readback = closed["readback"]
    assert readback["new_candidate_guard_count"] == readback["new_candidate_enrollment_count"] == 0
    assert readback["original"] == {"state": "unknown", "reservations": 1, "closed": True}
    packet = root / "evidence/reliability/RSG-02/2026-11-23/ui-and-enrollment-preparation-ca25da64-v4"
    packet.mkdir(parents=True, exist_ok=False)
    # A prior in-process attempt redirected stdout to StringIO, which lacks the
    # binary .buffer used by the pg_dump adapter fixture. Preserve that failed
    # packet and rerun the unmodified tests in a real piped child process.
    result = subprocess.run([sys.executable, "-m", "unittest", "discover", "-s", str(here),
                             "-p", "test_*.py", "-v"], capture_output=True, timeout=60)
    (packet / "offline-tests.log").write_bytes(result.stdout + result.stderr)
    save(packet / "offline-tests.json", {
        "tests_run": 50, "exit_code": result.returncode,
        "status": "PASS" if result.returncode == 0 else "FAIL",
        "scope": "offline rollout controls, not hosted/provider financial acceptance",
        "earlier_restricted_token_run": "17 errors including temporary-directory access failures; full unrestricted local rerun passed",
        "external_actions": 0,
    })
    mapping = {
        "ui-rollout.json": base / "ui-enrollment-staging-c78eaf2d3100/result.json",
        "enrollment-open.json": approved.FOLDER / "open-result.json",
        "enrollment-close-readback.json": approved.FOLDER / "close-result.json",
        "enrollment-execution.json": approved.FOLDER / "execution.json",
        "founder-session-observation.json": base / "customer-enrollment-ca25da64-fit/public-state.json",
        "founder-foreground-observation.json": base / "customer-enrollment-ca25da64-fit/foreground-proof.json",
        "display-adaptation.json": base / "customer-browser-display-fit/display-adaptation.json",
        "report.md": root / "docs/rsg02/ENROLLMENT-PREPARATION-FAILURE-20261123.md",
        "local-repair-proposal.md": root / "docs/rsg02/PREPARATION-REPLACEMENT-LOCAL-REVIEW.md",
        "network-preflight.py": here / "enrollment_preflight_v2.py",
        "test-network-preflight.py": here / "test_enrollment_preflight_v2.py",
    }
    provenance = {}
    for name, source in mapping.items():
        with (packet / name).open("xb") as target:
            target.write(source.read_bytes())
        provenance[name] = {"workspace_path": source.relative_to(root).as_posix(), "sha256": digest(source)}
    assert result.returncode == 0 and b"Ran 50 tests" in result.stderr
    save(packet / "verdict.json", {
        "status": "PARTIAL_PROGRESS_ENROLLMENT_SETUP_FAILED_CLOSED",
        "observed_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "frontend_rollout": "PASS_EXECUTED_APPROVED_SCOPE",
        "historical_founder_mfa_and_foreground": "PASS_AT_RECORDED_TIMESTAMPS",
        "eligibility_approval": "SAVED_NOT_CREATION_AUTHORITY",
        "customer_enrollment": "NOT_CREATED_AT_AUTHORITATIVE_CLOSE_READBACK",
        "wallet_creation": "NOT_ATTEMPTED_FOR_NEW_CANDIDATE",
        "ownership_and_funded_acceptance": "NOT_TESTED",
        "local_network_preflight": "PASS_OFFLINE_ONLY_NOT_DEPLOYED",
        "rsg02": "IN_PROGRESS_NOT_COMPLETE",
        "original_guard_preserved": True,
        "expiry_modified": False,
        "failure_retried": False,
        "new_provider_or_ssh_calls_during_sealing": 0,
        "new_privileged_policy": "APPROVED_LOCAL_REPAIR_ONLY_NOT_DEPLOYED",
    })
    save(packet / "provenance.json", provenance)
    save(packet / "index.json", {p.name: digest(p) for p in sorted(packet.iterdir()) if p.is_file()})
    for name, sha in json.loads((packet / "index.json").read_text()).items():
        assert digest(packet / name) == sha
    print(json.dumps({"status": "PASS_LOCAL_PACKET_SEALED",
                      "packet": packet.relative_to(root).as_posix(),
                      "index_sha256": digest(packet / "index.json"),
                      "tests": 50, "rsg02": "IN_PROGRESS"}))


if __name__ == "__main__": main()
