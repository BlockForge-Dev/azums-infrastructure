"""Run the integrated local UI; Ctrl+C restores the legacy API port. No DB reset.

Install/build first: cd apps/web; bun install --frozen-lockfile --ignore-scripts;
bun run build. Then: python tools/frontend.py --environment local
"""
from pathlib import Path
import argparse
import json
import os
import socket
import subprocess
import time
import urllib.request
from dev_stack import environment

ROOT = Path(__file__).resolve().parents[1]
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def ready(url, attempts=60):
    for _ in range(attempts):
        try:
            with OPENER.open(url, timeout=3) as response:
                if response.status == 200:
                    return
        except OSError:
            pass
        time.sleep(.5)
    raise RuntimeError('Local presentation service did not become ready')


def compose(env, overlay):
    files = ['-f', 'compose.yaml'] + (['-f', 'infra/compose.frontend.yaml'] if overlay else [])
    result = subprocess.run(['docker', 'compose', *files, 'up', '-d', '--no-deps', '--no-build', '--pull', 'never', 'api'], cwd=ROOT, env=env, capture_output=True)
    if result.returncode:
        raise RuntimeError('Local API port arrangement failed; private Docker output omitted')


def run(name):
    env = environment(name)
    public_port = int(env['AZUMS_API_PORT'])
    api_port, web_port = (18083, 18150) if name == 'local' else (18093, 18160)
    entry = ROOT / 'apps/web/.output/server/index.mjs'
    if not entry.is_file():
        raise RuntimeError('Build apps/web before starting the gateway')
    for port in [api_port, web_port]:
        with socket.socket() as probe:
            try:
                probe.bind(('127.0.0.1', port))
            except OSError:
                raise RuntimeError(f'Local port {port} is already in use') from None
    ready(f'http://127.0.0.1:{public_port}/v1/system')
    with OPENER.open(f'http://127.0.0.1:{public_port}/v1/system', timeout=5) as response:
        system = json.load(response)
    if system.get('mainnet_enabled') is not False or system.get('environment') != name:
        raise RuntimeError('Expected the existing isolated fixture backend')
    env['AZUMS_FRONTEND_API_PORT'] = str(api_port)
    allowed = {'PATH', 'SYSTEMROOT', 'WINDIR', 'TEMP', 'TMP', 'COMSPEC', 'PATHEXT', 'LOCALAPPDATA', 'APPDATA', 'USERPROFILE'}
    safe = {k: v for k, v in os.environ.items() if k.upper() in allowed}
    safe.update(NODE_ENV='production', HOST='127.0.0.1', PORT=str(web_port), NITRO_HOST='127.0.0.1', NITRO_PORT=str(web_port), AZUMS_GATEWAY_PORT=str(public_port), AZUMS_FRONTEND_API_PORT=str(api_port), AZUMS_FRONTEND_WEB_PORT=str(web_port))
    processes = []
    changed = False
    state = ROOT / f'.local/frontend-{name}.json'
    stop = ROOT / f'.local/frontend-{name}.stop'
    stop.unlink(missing_ok=True)
    folder = ROOT / '.local/frontend-integration'
    folder.mkdir(parents=True, exist_ok=True)
    try:
        compose(env, True)
        changed = True
        ready(f'http://127.0.0.1:{api_port}/health/ready')
        with (folder / f'{name}-renderer.log').open('w', encoding='utf-8') as renderer, (folder / f'{name}-gateway.log').open('w', encoding='utf-8') as gateway:
            flags = subprocess.CREATE_NO_WINDOW if os.name == 'nt' else 0
            processes.append(subprocess.Popen(['node', str(entry)], cwd=ROOT/'apps/web', env=safe, stdout=renderer, stderr=renderer, creationflags=flags))
            ready(f'http://127.0.0.1:{web_port}/site')
            processes.append(subprocess.Popen(['node', str(ROOT/'tools/frontend-gateway.mjs')], cwd=ROOT, env=safe, stdout=gateway, stderr=gateway, creationflags=flags))
            ready(f'http://127.0.0.1:{public_port}/app')
            state.write_text(json.dumps({'environment': name, 'url': f'http://127.0.0.1:{public_port}/app', 'api_port': api_port, 'web_port': web_port, 'supervisor_pid': os.getpid(), 'live_execution': False}, indent=2)+'\n')
            print(f'Connected Azums ready: http://127.0.0.1:{public_port}/app', flush=True)
            print('Rust contracts/DB unchanged. Ctrl+C restores the previous interface.', flush=True)
            while not stop.exists() and all(p.poll() is None for p in processes):
                time.sleep(.5)
            if stop.exists():
                stop.unlink()
                return
            raise RuntimeError('Presentation service exited; restoring the previous interface')
    finally:
        for process in reversed(processes):
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=5)
        if changed:
            compose(env, False)
            ready(f'http://127.0.0.1:{public_port}/health/ready')
            print('Previous interface restored; database and volumes preserved.', flush=True)
        state.unlink(missing_ok=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--environment', choices=['local', 'sandbox'], default='local')
    parser.add_argument('--stop', action='store_true', help='Ask the existing local supervisor to restore the previous interface')
    args = parser.parse_args()
    try:
        if args.stop:
            state = ROOT / f'.local/frontend-{args.environment}.json'
            if not state.exists():
                raise RuntimeError('No managed frontend session is recorded')
            (ROOT / f'.local/frontend-{args.environment}.stop').touch()
            print('Requested local presentation shutdown and API port restoration.')
        else:
            run(args.environment)
    except KeyboardInterrupt:
        pass
