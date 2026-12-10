"""Sequential local gates after the already-running final Rust validation."""
import json
import pathlib
import subprocess
import sys
import time
import validate_registration_reopen as candidate
import registration_reopen_release as release


def main(validation):
    validation = validation.resolve()
    assert validation.parent == candidate.BASE
    end = time.monotonic() + 1800
    while not (validation / 'complete.json').exists():
        if (validation / 'progress.json').exists():
            progress = json.loads((validation / 'progress.json').read_text())
            assert progress['status'] != 'FAIL', 'Final core validation failed; no further dispatch'
        assert time.monotonic() < end, 'No final Rust verdict within local wait bound'
        time.sleep(2)
    proof = json.loads((validation / 'complete.json').read_text())
    assert proof['source_sha256'] == candidate.helper.fingerprint(candidate.manifest())
    for stage in ('runtime', 'financial'):
        print(json.dumps({'status': 'STARTING_LOCAL_GATE', 'stage': stage}), flush=True)
        subprocess.run([sys.executable, str(pathlib.Path(__file__).with_name('validate_registration_reopen_runtime.py')), stage],
                       check=True, timeout=2300)
    release.seal()


if __name__ == '__main__':
    main(pathlib.Path(sys.argv[1]))
