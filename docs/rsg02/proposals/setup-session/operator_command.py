"""Prepare the existing Rust CLI command for the reviewed SSH executor.

Pure command construction: no SSH/subprocess/HTTP/database client or live CLI.
The executor must verify the deployed image/source, live session, independent
watchdogs and the separately granted execution budget before calling this.
"""
import re
import uuid
from pathlib import PurePosixPath

SOURCE = '943ecdab33bea97f62f9cdff167b0a93fda59e61bb40c94d88d6032a101bc646'
POLICY = '028af872183c371c4b075d86a89b34178d5a1bf3944a36237e93a7dab776f1dc'
ATTEMPT = '314db30e-3943-47f9-9409-8db7f479451b'
BASE = '/opt/azums/rsg02/staging-wallet-activation'
OPERATOR_DB = BASE+'/foundation_continuation_9d4e66ebd0cd/private/operator_database_url'


def need(ok, message):
    if not ok:
        raise ValueError(message)


class PreparedCommand:
    __slots__ = ('args', 'stdin', 'provider_read_ceiling', 'provider_submission_ceiling')

    def __init__(self, args, stdin, reads, submits):
        self.args, self.stdin = args, stdin
        self.provider_read_ceiling, self.provider_submission_ceiling = reads, submits

    def __repr__(self):
        return '<PreparedNativeOperatorCommand: authorization input withheld>'


def prepare(common, *, image_id, source_sha256, window_id, policy_sha256,
            execution_approved, provider_source, action, activity_id=None, stdin=None):
    need(execution_approved is True, 'policy approval alone does not authorize execution')
    need(source_sha256 == SOURCE and policy_sha256 == POLICY, 'exact reviewed source and policy required')
    need(re.fullmatch(r'sha256:[a-f0-9]{64}', image_id) is not None and common['image'] == image_id, 'reviewed immutable image required')
    need(str(uuid.UUID(window_id)) == window_id and window_id != ATTEMPT, 'separate exact native window required')
    environment = common['environment']
    need(environment['AZUMS_ENV'] == 'staging' and environment['AZUMS_BROWSER_ORIGIN'] == 'https://staging.getazums.com', 'exact staging environment and browser origin required')
    need(common['labels']['com.azums.source-sha256'] == source_sha256, 'deployed source label must match reviewed source')
    need(common['user'] == '10001:10001' and common['read_only'] is True and not common.get('ports'), 'restricted non-root API service required')
    need(all(environment[name] == 'false' for name in ['AZUMS_NATIVE_WALLETS_ENABLED', 'AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED', 'AZUMS_PAYSTACK_ENABLED']), 'ordinary financial execution stays disabled')
    need(environment.get('AZUMS_NATIVE_STAMP_WINDOW_ENABLED', 'false') == 'false', 'ordinary API must not carry native operator authority')
    need(not any(k in environment for k in ['AZUMS_DATABASE_URL', 'AZUMS_IDENTITY_KEY', 'AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE']), 'only existing file-bound runtime configuration permitted')
    volumes = common['volumes']
    need(len(volumes) == 3 and {m['target'] for m in volumes} == {'/run/secrets/database_url', '/run/secrets/identity_key', '/run/secrets/sandbox_token'}, 'exact three ordinary API mounts required')
    need(all(m['read_only'] is True for m in volumes), 'writable secret mounts forbidden')
    for path in [m['source'] for m in volumes]+[provider_source]:
        parsed = PurePosixPath(path)
        need(parsed.is_absolute() and str(parsed).startswith('/opt/azums/') and '..' not in parsed.parts and ',' not in path, 'exact existing server-secret paths required')
    need(provider_source not in [m['source'] for m in volumes], 'provider reader is separate from ordinary API secrets')
    folder = BASE+'/native74_'+window_id
    review_path = folder+'/review-native-window.json'
    reads, submits = 0, 0
    if action == 'prepare':
        tail = ['native-window-prepare', '/run/secrets/review-native-window.json']
        reads = 8
    elif action in ['reserve', 'status', 'close']:
        tail = ['native-window-'+action, window_id]
    elif action == 'submit':
        need(isinstance(stdin, bytes) and 0 < len(stdin) <= 65536, 'bounded memory-only Rust stdin required')
        tail = ['native-window-submit', window_id]
        submits = 1
    elif action == 'reconcile':
        need(isinstance(activity_id, str) and str(uuid.UUID(activity_id)) == activity_id, 'original provider activity required')
        tail = ['native-window-reconcile', window_id, activity_id]
        reads = 16
    else:
        raise ValueError('unsupported native window action')
    need(action == 'submit' or stdin is None, 'authorization input belongs only to submit')
    env = {**environment, 'AZUMS_DATABASE_URL_FILE': '/run/secrets/operator_database_url',
           'AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE': '/run/secrets/turnkey_platform',
           'AZUMS_NATIVE_STAMP_WINDOW_ENABLED': 'true', 'RUST_LOG': 'error'}
    mounts = [dict(m) for m in volumes if m['target'] != '/run/secrets/database_url']
    mounts += [{'source': OPERATOR_DB, 'target': '/run/secrets/operator_database_url', 'read_only': True},
               {'source': provider_source, 'target': '/run/secrets/turnkey_platform', 'read_only': True},
               {'source': review_path, 'target': '/run/secrets/review-native-window.json', 'read_only': True}]
    args = ['docker', 'run', '--pull=never', '--rm', '--name', 'azums-native74-'+action+'-'+window_id,
            '--label', 'azums.test=native74-private-operator', '--network', 'container:azums-staging-api-1',
            '--read-only', '--memory', '384m', '--cpus', '0.5', '--pids-limit', '128', '--ulimit', 'core=0',
            '--cap-drop', 'ALL', '--security-opt', 'no-new-privileges:true', '--tmpfs', '/tmp:size=16m']
    if action == 'submit':
        args += ['-i']
    for mount in mounts:
        args += ['--mount', 'type=bind,source='+mount['source']+',target='+mount['target']+',readonly']
    for key, value in sorted(env.items()):
        args += ['-e', key+'='+value]
    args += [image_id, 'azums-api', 'provider-oneoff']+tail
    return PreparedCommand(args, stdin, reads, submits)
