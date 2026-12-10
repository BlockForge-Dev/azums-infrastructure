"""Pure API-only schema69 release spec; financial and enrollment gates stay shut."""
import copy,re
SOURCE='26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702'
OLD='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'

def prepare(original,image,source):
    assert source==SOURCE and re.fullmatch(r'sha256:[a-f0-9]{64}',image) and image!=OLD
    assert set(original['services'])=={'api'}
    result=copy.deepcopy(original);api=result['services']['api'];env=api['environment']
    assert api['image']==OLD and env['AZUMS_ENV']=='staging'
    assert env['AZUMS_BROWSER_ORIGIN']=='https://staging.getazums.com'
    assert env['AZUMS_NATIVE_WALLETS_ENABLED']=='false' and env['AZUMS_PAYSTACK_ENABLED']=='false'
    assert env['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED']=='false'
    assert 'AZUMS_MANUAL_WALLET_ENROLLMENT_FILE' not in env
    assert not any(any(label in name for label in ['PLATFORM_SETTINGS','CUSTOMER_SETTINGS','PROVISIONING_APPROVAL','REPLACEMENT_ENABLED']) for name in env)
    assert len(api['volumes'])==3 and not api.get('ports')
    assert all(m['read_only'] for m in api['volumes'])
    assert {m['target'] for m in api['volumes']}=={'/run/secrets/database_url','/run/secrets/identity_key','/run/secrets/sandbox_token'}
    assert api['user']=='10001:10001' and api['read_only']
    api['image']=image;api['labels']['com.azums.source-sha256']=source
    return result
