"""Staging's independent expiry timer. No provider call or credential export."""
from pathlib import Path
import json
import subprocess

ATTEMPT = 'ff2cd097-f846-4453-b395-a2c944c85771'
PRIVATE = Path('/opt/azums/staging/provider-probes/turnkey-oneoff')

def main():
    result = subprocess.run(
        ['docker', 'exec', 'azums-staging-api-1', 'azums-api', 'provider-oneoff', 'watchdog'],
        capture_output=True, text=True, timeout=18, check=True,
    )
    status = json.loads(result.stdout)
    assert status['provider_requests'] == 0 and not status['provider_permission_granted']
    state = subprocess.check_output([
        'docker', 'exec', 'azums-staging-postgres-1', 'psql',
        '-U', 'azums_staging', '-d', 'azums_staging', '-At', '-v', 'ON_ERROR_STOP=1',
        '-c', "SELECT state FROM turnkey_oneoff_creations WHERE id='" + ATTEMPT + "'",
    ], text=True, timeout=10).strip()
    if state in {'completed', 'failed', 'expired', 'unknown'}:
        root = PRIVATE.resolve(strict=True)
        artifact = PRIVATE / (ATTEMPT + '.json')
        assert not artifact.is_symlink() and artifact.resolve().parent == root
        if artifact.exists():
            artifact.unlink()
    print(json.dumps(status))

if __name__ == '__main__':
    main()
