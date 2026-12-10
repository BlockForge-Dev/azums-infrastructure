"""Validate Compose resource-only changes locally; never creates/deploys services."""
import argparse
import json
import math
import os
from pathlib import Path
import re
import subprocess
import uuid

from rsg01_baseline import protect_private
from rsg02_release import ROOT, sha, write


def main(base):
    base = base.resolve()
    assert base.is_relative_to(ROOT / '.local/rsg02')
    folder = base / ('resource-config-' + uuid.uuid4().hex[:10])
    folder.mkdir()
    protect_private(folder)
    files = [ROOT / 'infra/real' / name for name in ['compose.yaml', 'providers.staging.override.yaml', 'native-wallets.staging.override.yaml', 'observability.staging.override.yaml', 'workflows.staging.override.yaml', 'anchain.staging.override.yaml']]
    override = ROOT / 'infra/rsg02/staging-resources.override.yaml'
    variables = set(re.findall(r'\$\{([A-Z0-9_]+)', '\n'.join(p.read_text() for p in files)))
    values = {name: 'rsg02-local-placeholder' for name in variables}
    values.update(AZUMS_DEPLOYMENT='staging', AZUMS_BACKEND_IMAGE='sha256:7c803a0eeef07b0313a3ed7c2da932dc3d40993ed32a672ec29bfdcc749626e2', AZUMS_APP_IMAGE='sha256:6774e80e8e2f084c3703156d55ba2f471c6682a76458e40c8627905f2585459d', AZUMS_APP_HOST='staging.getazums.com', AZUMS_DATABASE_USER='azums_staging', AZUMS_DATABASE_NAME='azums_staging', AZUMS_DATA_VOLUME='rsg02-unstarted-data-volume', AZUMS_API_PRIVATE_IP='172.29.45.12', AZUMS_PRESENTATION_PRIVATE_IP='172.29.45.13', AZUMS_SECRET_DIRECTORY=str(folder/'no-real-secrets'), AZUMS_PROVIDER_SECRET_DIRECTORY=str(folder/'no-real-provider-secrets'), AZUMS_MAIL_SECRET_FILE=str(folder/'no-real-mail-secret'), AZUMS_MAIL_RECIPIENTS='', AZUMS_PAYSTACK_TEST_TRANSPORT_ONLY='true', AZUMS_PAYSTACK_RECURRING_READY='false', AZUMS_PAYSTACK_TEST_ACCEPTANCE_ORGANIZATION_ID='', AZUMS_PAYSTACK_TEST_ACCEPTANCE_EXPIRES_EPOCH='')
    empty = folder / 'empty.env'
    empty.write_text('')
    env = {k:v for k,v in os.environ.items() if not k.startswith(('AZUMS_', 'COMPOSE_'))}
    env.update(values)
    def model(inputs):
        command = ['docker', 'compose', '--env-file', str(empty), '-p', 'azums-staging']
        for source in inputs:
            command += ['-f', str(source)]
        command += ['config', '--format', 'json']
        p = subprocess.run(command, capture_output=True, env=env, text=True, timeout=60)
        assert p.returncode == 0, 'Local Compose model rejected; no services started'
        return json.loads(p.stdout)
    before = model(files)
    after = model(files + [override])
    expected = {'postgres': (1536, .75, 128), 'api': (512, .75, 128), 'payment-worker': (384, .4, 128), 'native-observer': (384, .3, 128), 'mailer': (192, .15, 64), 'web': (512, .5, 128), 'presentation': (128, .2, 64)}
    assert set(after['services']) == set(before['services']) == set(expected)
    for name, (memory, cpu, pids) in expected.items():
        a = before['services'][name]
        b = after['services'][name]
        assert int(b['mem_limit']) == memory*1024**2 and math.isclose(float(b['cpus']), cpu, rel_tol=0, abs_tol=1e-6) and int(b['pids_limit']) == pids, (name, b['mem_limit'], b['cpus'], b['pids_limit'])
        assert b['logging'] == {'driver': 'json-file', 'options': {'max-size': '10m', 'max-file': '3'}}
        allowed = {'mem_limit', 'cpus', 'pids_limit', 'logging'} | ({'command'} if name == 'postgres' else set())
        assert {k:v for k,v in a.items() if k not in allowed} == {k:v for k,v in b.items() if k not in allowed}, 'Non-resource service semantics changed: ' + name
    assert {k:v for k,v in before.items() if k!='services'} == {k:v for k,v in after.items() if k!='services'}
    assert after['services']['postgres']['command'] == ['postgres', '-c', 'max_connections=48', '-c', 'shared_buffers=256MB', '-c', 'work_mem=4MB']
    result = {'status': 'PASS_LOCAL_COMPOSE_MODEL_ONLY', 'operator_sha256': sha(Path(__file__)), 'inputs_sha256': {p.relative_to(ROOT).as_posix(): sha(p) for p in files+[override]}, 'services': {n:{'ram_ceiling_mib':v[0], 'cpu_ceiling':v[1], 'pid_ceiling':v[2]} for n,v in expected.items()}, 'service_ram_ceiling_sum_mib': sum(v[0] for v in expected.values()), 'service_cpu_ceiling_sum': round(sum(v[1] for v in expected.values()),2), 'networks_mounts_permissions_images_commands_unchanged_except_declared_postgres_tuning': True, 'all_environment_interpolation_supplied_from_synthetic_values': True, 'provider_secret_files_read': False, 'services_started': 0, 'provider_requests': 0, 'vps_used': False, 'limitations': ['This validates model syntax and resource-only deltas, not capacity or hosted compatibility.', 'CPU ceilings total more than two cores and are not reservations.', 'Existing mounted secrets, image rollback, connection demand and approved provider budgets require separate deployment review.']}
    write(folder/'validation.json', result)
    print(json.dumps({'status': result['status'], 'result': str((folder/'validation.json').relative_to(ROOT))}))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    main(parser.parse_args().base)
