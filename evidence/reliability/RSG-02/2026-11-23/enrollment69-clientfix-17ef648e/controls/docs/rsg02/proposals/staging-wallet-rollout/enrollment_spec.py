"""Pure configuration boundary for one customer enrollment, without providers."""
import copy,re
ORG='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';OWNER='163af4f1-ed18-4aad-ba8f-a791e2464c2e';PARENT='60d45888-5f74-48f4-bfcf-104c6ff09050'
CANDIDATE='ca25da64-0a28-4d4c-91d6-fcd2b32d3670';CONTINUATION='9b09c17c-2917-4a42-9f94-0e66b80e374a'
def scope(issued):
    assert isinstance(issued,int) and issued>0
    return {'attempt_id':CANDIDATE,'organization_id':ORG,'owner_id':OWNER,'provider_parent':PARENT,'issued_epoch':issued,'expires_epoch':issued+900,'continuation_id':CONTINUATION}
def prepare(original,path):
    assert set(original['services'])=={'api'}
    out=copy.deepcopy(original);service=out['services']['api'];env=service['environment']
    assert env['AZUMS_ENV']=='staging' and env['AZUMS_BROWSER_ORIGIN']=='https://staging.getazums.com'
    assert env['AZUMS_NATIVE_WALLETS_ENABLED']=='false'
    assert env['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED']=='false' and env['AZUMS_PAYSTACK_ENABLED']=='false'
    assert service['image']=='sha256:5be3af3c7862e8e100f4c099cc5e7ed34521122a3a47591a678bca8d820aba5b'
    assert re.fullmatch(r'/opt/azums/rsg02/staging-wallet-activation/enrollment_[0-9a-f-]{36}/manual-scope.json',path)
    assert not any(any(x in m['target'].lower() for x in ['turnkey','alchemy','paystack','operator','migrator','provisioning']) for m in service['volumes'])
    assert not any(any(x in k for x in ['PLATFORM_SETTINGS','PROVISIONING_APPROVAL','CUSTOMER_SETTINGS']) for k in env)
    assert len(service['volumes'])==3 and not service.get('ports')
    env['AZUMS_NATIVE_WALLETS_ENABLED']='true';env['AZUMS_MANUAL_WALLET_ENROLLMENT_FILE']='/run/secrets/manual-wallet-scope.json'
    service['volumes'].append({'type':'bind','source':path,'target':'/run/secrets/manual-wallet-scope.json','read_only':True})
    return out
