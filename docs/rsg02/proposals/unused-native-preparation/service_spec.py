"""Pure staging API specification; no deployment or network access."""
import copy
import re
from finalization_wallet_reader import prepare as existing_reader

SOURCE = 'f351454ff6321d386baecee28e7da0e9cfb2cdd9c55d37740e4d5bb1f5b50e3b'
OLD_SOURCE = '6feb75ca9ac0e45b9154efbc663d952574ac9a7843fa0da0af0a7a6207ce758c'
OLD_IMAGE = 'sha256:f5efd2ded0f8b70618db4340409f8132b7b3562df73ce4ea926091ecd8a28eac'
FORBIDDEN = ('OPERATOR', 'MIGRATOR', 'APPROVAL', 'MANUAL_WALLET', 'PLATFORM_SETTINGS', 'CUSTOMER_SETTINGS',
             'REPLACEMENT_ENABLED', 'REOPEN_ENABLED', 'FINALIZATION_ENABLED', 'NATIVE_STAMP_WINDOW')


def need(ok, message):
    if not ok:
        raise ValueError(message)


def prepare(original, image, source):
    need(source == SOURCE and re.fullmatch(r'sha256:[a-f0-9]{64}', image) is not None and image != OLD_IMAGE, 'exact source and new immutable image required')
    need(set(original['services']) == {'api'}, 'API-only change required')
    result = copy.deepcopy(original)
    api = result['services']['api']
    env = api['environment']
    need(api['image'] == OLD_IMAGE and api['labels']['com.azums.source-sha256'] == OLD_SOURCE, 'expected deployed schema71 image/source required')
    need(env['AZUMS_ENV'] == 'staging' and env['AZUMS_BROWSER_ORIGIN'] == 'https://staging.getazums.com', 'exact staging origin required')
    need(all(env[n] == 'false' for n in ['AZUMS_NATIVE_WALLETS_ENABLED', 'AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED', 'AZUMS_PAYSTACK_ENABLED']), 'financial gates remain closed')
    need(not any(any(label in name for label in FORBIDDEN) for name in env), 'ordinary API must not receive operator or provider authority')
    need(len(api['volumes']) == 3 and all(m['read_only'] is True for m in api['volumes']), 'three readonly ordinary secrets required')
    need({m['target'] for m in api['volumes']} == {'/run/secrets/database_url','/run/secrets/identity_key','/run/secrets/sandbox_token'}, 'operator/provider mounts are forbidden')
    need(api['user'] == '10001:10001' and api['read_only'] is True and not api.get('ports'), 'restricted existing API process required')
    api['image'] = image
    api['labels']['com.azums.source-sha256'] = source
    return result


def prepare_reader(original, image, source, provider_mount, resolution, *, device_window_bound):
    need(source == SOURCE and device_window_bound is True, 'server-verified exact consumed window resolution required')
    env = original['services']['api']['environment']
    need(not any(any(label in name for label in FORBIDDEN) for name in env), 'no private window authority in customer API')
    return existing_reader(original, image, source, provider_mount, resolution)
