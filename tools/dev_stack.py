"""Build/run an isolated local or sandbox development stack. No volume deletion.

Examples: python tools/dev_stack.py up --offline --build-base <same-project-cache>
          python tools/dev_stack.py up --environment sandbox --no-build
          python tools/dev_stack.py down --environment sandbox
"""
from pathlib import Path
import argparse
import os
import re
import subprocess
import sys
import time
import urllib.request
from datetime import datetime, timezone

ROOT = Path(__file__).resolve().parents[1]


def environment(name, image='v2-m30'):
    if name not in {'local', 'sandbox'} or not re.fullmatch(r'[a-zA-Z0-9_][a-zA-Z0-9_.-]{0,100}', image):
        raise ValueError('unsupported development environment or image tag')
    sandbox = name == 'sandbox'
    values = os.environ.copy()
    values.update({
        'AZUMS_ENVIRONMENT': name,
        'AZUMS_PROJECT_NAME': 'azums-v2-sandbox' if sandbox else 'azums-m06',
        'AZUMS_SECRET_DIRECTORY': '.local/environments/sandbox/secrets' if sandbox else '.local/secrets',
        'AZUMS_API_PORT': '18090' if sandbox else '18080',
        'AZUMS_LAB_PORT': '18091' if sandbox else '18081',
        'AZUMS_DATABASE_PORT': '55442' if sandbox else '55432',
        'AZUMS_BROWSER_ORIGIN': 'http://127.0.0.1:18090' if sandbox else 'http://127.0.0.1:18080',
        'AZUMS_IMAGE_TAG': image,
        'AZUMS_SIGNER_PORT': '18092' if sandbox else '18082',
        'AZUMS_SIGNER_KEY_DIRECTORY': '.local/signer-fixture/sandbox' if sandbox else '.local/signer-fixture/local',
    })
    return values


def compose(env, *args, capture=False):
    return subprocess.run(['docker', 'compose', *args], cwd=ROOT, env=env, check=True,
                          stdout=subprocess.PIPE if capture else None,
                          stderr=subprocess.PIPE if capture else None)


def backup(env):
    folder = ROOT / '.local/backups'
    folder.mkdir(parents=True, exist_ok=True)
    folder.chmod(0o700)
    stamp = datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')
    target = folder / f"{env['AZUMS_ENVIRONMENT']}-before-v2-m30-{stamp}.dump"
    with target.open('xb') as output:
        result = subprocess.run(['docker', 'compose', 'exec', '-T', 'postgres', 'pg_dump', '-U', 'azums_local', '-d', 'azums_local', '-Fc'], cwd=ROOT, env=env, stdout=output, stderr=subprocess.PIPE)
    if result.returncode != 0:
        raise RuntimeError('development database backup failed; activation stopped (private error omitted)')
    with target.open('rb') as source:
        result = subprocess.run(['docker', 'compose', 'exec', '-T', 'postgres', 'pg_restore', '--list'], cwd=ROOT, env=env, stdin=source, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    if result.returncode != 0:
        raise RuntimeError('backup catalog validation failed; activation stopped')
    target.chmod(0o600)
    print(f"Pre-activation database archive saved: {target.relative_to(ROOT)}; catalog checked, restore not exercised.", flush=True)


def wait_ready(env):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    deadline = time.monotonic()+90
    while time.monotonic() < deadline:
        try:
            for port in [env['AZUMS_API_PORT'], env['AZUMS_LAB_PORT'],env['AZUMS_SIGNER_PORT']]:
                with opener.open(f'http://127.0.0.1:{port}/health/ready', timeout=3) as response:
                    if response.status != 200:
                        raise RuntimeError('development readiness pending')
            result = compose(env, 'exec', '-T', 'postgres', 'psql', '-U', 'azums_local', '-d', 'azums_local', '-Atc',
                "SELECT EXISTS(SELECT 1 FROM fixture_indexer_cursors WHERE updated_at>now()-interval '15 seconds')", capture=True)
            if result.stdout.strip() == b't':
                return
        except (OSError, RuntimeError, subprocess.CalledProcessError):
            pass
        time.sleep(1)
    raise RuntimeError('development stack readiness timed out; data preserved, inspect sanitized service logs')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=['up', 'down'])
    parser.add_argument('--environment', choices=['local', 'sandbox'], default='local')
    parser.add_argument('--image', default='v2-m30')
    parser.add_argument('--no-build', action='store_true')
    parser.add_argument('--offline', action='store_true')
    parser.add_argument('--vendor-directory', default='.local/vendor-m07')
    parser.add_argument('--build-base')
    args = parser.parse_args()
    env = environment(args.environment, args.image)
    if args.action == 'down':
        compose(env, 'down')
        print('Stack stopped; database volumes and secret files preserved.')
        return
    subprocess.run([sys.executable, str(ROOT/'tools/bootstrap_local.py'), '--environment', args.environment], cwd=ROOT, check=True)
    if not args.no_build:
        files = ['-f', 'compose.yaml']
        if args.offline:
            vendor = (ROOT/args.vendor_directory).resolve()
            if not vendor.is_relative_to(ROOT) or not vendor.is_dir():
                raise ValueError('vendor directory must exist inside the workspace')
            env['AZUMS_VENDOR_DIRECTORY'] = vendor.relative_to(ROOT).as_posix()
            files += ['-f', 'infra/compose.offline.yaml']
        options = ['build']
        if args.build_base:
            options += ['--build-arg', f'BUILD_BASE={args.build_base}']
        compose(env, *files, *options, 'api')
    key_folder=(ROOT/env['AZUMS_SIGNER_KEY_DIRECTORY']).resolve()
    if not key_folder.is_relative_to(ROOT):raise ValueError('signer fixture key path must stay in workspace')
    key_folder.mkdir(parents=True,exist_ok=True);key_folder.chmod(0o700)
    result=subprocess.run(['docker','run','--rm','--network','none','--user','0','--mount',f'type=bind,source={key_folder},target=/setup',f"azums-local:{env['AZUMS_IMAGE_TAG']}",'azums-signer-fixture','init-provider','/setup'],cwd=ROOT,capture_output=True)
    if result.returncode:raise RuntimeError('isolated signer fixture initialization failed (private output omitted)')
    result=subprocess.run(['docker','run','--rm','--network','none','--user','0','--mount',f'type=bind,source={key_folder},target=/setup',f"azums-local:{env['AZUMS_IMAGE_TAG']}",'azums-signer-fixture','init-sponsor','/setup'],cwd=ROOT,capture_output=True)
    if result.returncode:raise RuntimeError('isolated sponsor protocol key initialization failed (private output omitted)')
    result=subprocess.run(['docker','run','--rm','--network','none','--user','0','--mount',f'type=bind,source={key_folder},target=/setup',f"azums-local:{env['AZUMS_IMAGE_TAG']}",'azums-signer-fixture','init-base-sponsor','/setup'],cwd=ROOT,capture_output=True)
    if result.returncode:raise RuntimeError('isolated Base sponsor key initialization failed (private output omitted)')
    result=subprocess.run(['docker','run','--rm','--network','none','--user','0','--mount',f'type=bind,source={key_folder},target=/setup',f"azums-local:{env['AZUMS_IMAGE_TAG']}",'azums-signer-fixture','init-receipt','/setup'],cwd=ROOT,capture_output=True)
    if result.returncode:raise RuntimeError('isolated receipt issuer key initialization failed (private output omitted)')
    compose(env, 'up', '-d', '--no-build', '--pull', 'never', 'postgres')
    for _ in range(40):
        try:
            compose(env, 'exec', '-T', 'postgres', 'pg_isready', '-h', '127.0.0.1', '-U', 'azums_local', '-d', 'azums_local', capture=True)
            break
        except subprocess.CalledProcessError:
            pass
        time.sleep(1)
    else:
        raise RuntimeError('development PostgreSQL did not become ready; activation stopped')
    backup(env)
    compose(env, 'up', '-d', '--no-build', '--pull', 'never', '--scale', 'worker=2')
    wait_ready(env)
    print(f"{args.environment} API ready: http://127.0.0.1:{env['AZUMS_API_PORT']}/; fixture lab/indexer ready. No live assets or signing.")


if __name__ == '__main__':
    main()
