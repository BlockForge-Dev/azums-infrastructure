"""Pure restricted-reader spec; no network, provider, login or deployment."""
import copy
import pathlib
import re


def prepare(original, image, source, provider_mount, verified_resolution):
    assert re.fullmatch(r'sha256:[a-f0-9]{64}', image)
    assert re.fullmatch(r'[a-f0-9]{64}', source)
    assert verified_resolution['attempt_id'] == '314db30e-3943-47f9-9409-8db7f479451b'
    assert verified_resolution.get('customer_root_verified') is True
    assert verified_resolution.get('exactly_one_child_added') is True
    assert verified_resolution.get('delegated_policies_absent') is True
    assert verified_resolution.get('creation_or_signing_submitted') is False
    assert set(original['services']) == {'api'}
    result = copy.deepcopy(original)
    service = result['services']['api']
    env = service['environment']
    assert service['image'] == image
    assert service['labels']['com.azums.source-sha256'] == source
    assert env['AZUMS_ENV'] == 'staging'
    assert env['AZUMS_BROWSER_ORIGIN'] == 'https://staging.getazums.com'
    assert all(env[name] == 'false' for name in ('AZUMS_NATIVE_WALLETS_ENABLED',
        'AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED', 'AZUMS_PAYSTACK_ENABLED'))
    assert not any(any(label in name for label in ('OPERATOR','MIGRATOR','APPROVAL','MANUAL_WALLET',
                  'PLATFORM_SETTINGS','CUSTOMER_SETTINGS','REPLACEMENT_ENABLED','REOPEN_ENABLED','FINALIZATION_ENABLED')) for name in env)
    assert len(service['volumes']) == 3 and all(m['read_only'] for m in service['volumes'])
    assert {m['target'] for m in service['volumes']} == {
        '/run/secrets/database_url','/run/secrets/identity_key','/run/secrets/sandbox_token'}
    assert service['user'] == '10001:10001' and service['read_only'] and not service.get('ports')
    assert provider_mount['read_only'] is True
    path = provider_mount['source']
    assert pathlib.PurePosixPath(path).is_absolute() and '..' not in pathlib.PurePosixPath(path).parts
    assert 'operator_database' not in path and 'migrator_database' not in path
    env['AZUMS_NATIVE_WALLETS_ENABLED'] = 'true'
    env['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE'] = '/run/secrets/turnkey_wallet_readonly'
    service['volumes'].append({'type':'bind','source':path,
        'target':'/run/secrets/turnkey_wallet_readonly','read_only':True})
    # No new provider permission is created. This is the existing non-root,
    # no-ALLOW-policy metadata principal, freshly checked by Rust reconciliation.
    # No provisioning approval, operator credential, signer or RPC key is added.
    return result
