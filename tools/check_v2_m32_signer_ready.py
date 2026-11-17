"""Confirm the retained isolated restored signer actually serves readiness.

Uses only the task-owned M32 restore identity. No signing request or credential
is sent. Stops the same container in finally; original environments are untouched.
"""
from pathlib import Path
import json
import time

import operations_m32 as ops

ROOT = Path(__file__).resolve().parents[1]


def main():
    drill = json.loads((ROOT / 'evidence/v2/m32/drill-checks.json').read_text())
    restored = drill['checks'][4]['observation']
    name = restored['container'] + '-signer'
    info = ops.inspect(name)
    ops.require(info['Config']['Labels']['azums.m32.drill'] == restored['drill_id'], 'Foreign restore task')
    ops.require(info['HostConfig']['NetworkMode'] == 'none' and not info['HostConfig']['PortBindings'] and not info['State']['Running'], 'Restored signer must start stopped and isolated')
    ops.require(info['Image'] == json.loads(ops.BASELINE.read_text())['runtime_image_id'], 'Unexpected restored signer image')
    started = time.monotonic()
    ops.docker('start', name)
    try:
        for _ in range(60):
            try:
                response = ops.docker('exec', name, 'bash', '-c', "exec 3<>/dev/tcp/127.0.0.1/8082; printf 'GET /health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n' >&3; cat <&3", timeout=10)
                if b' 200 ' in response.splitlines()[0]:
                    break
            except (ValueError, OSError):
                pass
            time.sleep(.5)
        else:
            raise ValueError('Restored signer did not serve readiness')
        record = {'milestone': 'V2 M32', 'checked_at_utc': ops.now(), 'status': 'PASS', 'drill_id': restored['drill_id'], 'isolated_signer_http_readiness': 200, 'seconds_to_readiness': round(time.monotonic() - started, 3), 'health_response_sha256': ops.sha(response), 'source_git_text_sha256': ops.sha(Path(__file__).read_bytes().replace(b'\r\n', b'\n')), 'network_mode': 'none', 'published_ports': 0, 'signing_requests_sent': 0, 'native_custody_verified': False}
    finally:
        ops.docker('stop', '--time', '10', name)
    (ROOT / 'evidence/v2/m32/signer-readiness.json').write_text(json.dumps(record, indent=2) + '\n', encoding='utf-8')
    print('PASS restored signer serves HTTP readiness in isolation; no signing request sent.')


if __name__ == '__main__':
    main()
