"""Pure, exact-case replacement enrollment; no external operations."""
import copy,re
ORG='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
OWNER='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
PARENT='60d45888-5f74-48f4-bfcf-104c6ff09050'
OLD='f1577464-b68b-43c1-abc2-da162d1b7f17'
PRIOR='9b09c17c-2917-4a42-9f94-0e66b80e374a'
UNUSED='ca25da64-0a28-4d4c-91d6-fcd2b32d3670'
CANDIDATE='17ef648e-f797-4556-b96f-25e988862b78'
CONTINUATION='966e19b6-b420-4176-8bb7-eec2c8409635'
ABANDONMENT='73791aac-4585-4bf1-bef8-8f2f1e6c891e'
IMAGE='sha256:e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337'
SOURCE='26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702'
UI='sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0'
FRONTEND='c78eaf2d3100f9aaf2ee963459291268126a037e96712200f219e87afb186c03'
ROLLOUT='preparation69_63a3f4543eab448d81c3c0bf94f64485'

def scope(issued,watchdog_end):
    assert type(issued) is int and type(watchdog_end) is int
    assert 600<watchdog_end-issued<=900
    return {'attempt_id':CANDIDATE,'organization_id':ORG,'owner_id':OWNER,
      'provider_parent':PARENT,'issued_epoch':issued,'expires_epoch':watchdog_end,
      'continuation_id':CONTINUATION}

def prepare(original,path):
    assert set(original['services'])=={'api'}
    out=copy.deepcopy(original);s=out['services']['api'];env=s['environment']
    assert s['image']==IMAGE and s['labels']['com.azums.source-sha256']==SOURCE
    assert env['AZUMS_ENV']=='staging' and env['AZUMS_BROWSER_ORIGIN']=='https://staging.getazums.com'
    assert all(env[k]=='false' for k in ('AZUMS_NATIVE_WALLETS_ENABLED','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED','AZUMS_PAYSTACK_ENABLED'))
    assert not any(any(x in k for x in ('PLATFORM_SETTINGS','CUSTOMER_SETTINGS','PROVISIONING','MANUAL_WALLET','REPLACEMENT_ENABLED')) for k in env)
    assert s['user']=='10001:10001' and s['read_only'] and not s.get('ports')
    assert len(s['volumes'])==3 and all(m['read_only'] for m in s['volumes'])
    assert {m['target'] for m in s['volumes']}=={'/run/secrets/database_url','/run/secrets/identity_key','/run/secrets/sandbox_token'}
    assert path=='/opt/azums/rsg02/staging-wallet-activation/enrollment_'+CANDIDATE+'/manual-scope.json'
    env.update(AZUMS_NATIVE_WALLETS_ENABLED='true',AZUMS_MANUAL_WALLET_ENROLLMENT_FILE='/run/secrets/manual-wallet-scope.json')
    s['volumes'].append({'type':'bind','source':path,'target':'/run/secrets/manual-wallet-scope.json','read_only':True})
    return out

def replacement(manual,closure,founder_sha):
    assert re.fullmatch('[a-f0-9]{64}',founder_sha)
    assert manual==scope(manual['issued_epoch'],manual['expires_epoch'])
    assert closure['status']=='PASS_ENROLLMENT_SCOPE_REMOVED' and closure['candidate_id']==UNUSED
    assert closure['scope_removed'] and closure['workers_paused']
    assert closure['provider_requests']==0 and closure['new_creation_authorized'] is False
    assert 0<=manual['issued_epoch']-closure['observed_epoch']<=60
    assert re.fullmatch('[a-f0-9]{64}',closure['receipt_sha256'])
    return {'abandonment_id':ABANDONMENT,'prior_approval_id':PRIOR,'closure':closure,
      'approval':{'id':CONTINUATION,'predecessor_id':OLD,'candidate_id':CANDIDATE,
       'organization_id':ORG,'owner_id':OWNER,'provider_parent':PARENT,
       'issued_epoch':manual['issued_epoch'],'expires_epoch':manual['expires_epoch'],
       'founder_approval_sha256':founder_sha}}
