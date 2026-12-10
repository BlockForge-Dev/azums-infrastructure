"""Pure current74 -> reviewed76 service changes. No Docker/network execution."""
import copy,re

OLD_API='sha256:a3813a836b6348eb01deea0616d45ee7317a216180f283507b9d6aaf235c8477'
OLD_UI='sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0'
PG='sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'
ORIGIN='https://staging.getazums.com'
API_COMPOSE='/opt/azums/rsg02/staging-wallet-activation/preparation74_22d02f03b98646eba6082a5d909d7f33/api74.compose.json'
UI_COMPOSE='/opt/azums/rsg02/staging-wallet-activation/ui_enrollment_c78eaf2d3100/new.compose.json'
IDENTITIES={
 '/run/secrets/database_url':'/opt/azums/rsg02/staging-wallet-activation/foundation_continuation_9d4e66ebd0cd/private/runtime_database_url',
 '/run/secrets/identity_key':'/opt/azums/staging/secrets/identity_key',
 '/run/secrets/sandbox_token':'/opt/azums/staging/secrets/sandbox_token',
}
IPS={
 'api':{'azums-staging_backend':'172.24.0.4','azums-staging_provider-egress':'172.23.0.3','azums_hosted_ingress':'172.29.45.41'},
 'web':{'azums-staging_renderer':'172.22.0.2'},
 'presentation':{'azums-staging_renderer':'172.22.0.3','azums_hosted_ingress':'172.29.45.51'},
}
CLOSED=['AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED','AZUMS_PAYSTACK_ENABLED','AZUMS_LAB_ENABLED','AZUMS_SIGNER_FIXTURE_ENABLED','AZUMS_FAULTS_ENABLED']
FORBIDDEN=re.compile(r'OPERATOR|MIGRATOR|MANUAL_WALLET|PLATFORM_SETTINGS|CUSTOMER_SETTINGS|REOPEN_ENABLED|REPLACEMENT_ENABLED|FINALIZATION_ENABLED|NATIVE_STAMP_WINDOW|API_KEY|SECRET_KEY|PRIVATE_KEY|APPROVAL',re.I)

def identity(image):assert re.fullmatch(r'sha256:[a-f0-9]{64}',image)

def network_map(spec,service):
    result={}
    for alias,value in spec['services'][service]['networks'].items():
        definition=spec['networks'][alias]
        assert definition.get('external') is True
        name=definition.get('name',alias);assert name in IPS[service]
        assert not value.get('ipv6_address')
        result[name]=value['ipv4_address']
    assert result==IPS[service],'staging static network identity drift'
    return result

def mounts(spec,service):
    values=spec['services'][service].get('volumes',[])
    assert all(isinstance(value,dict) and value.get('type','bind')=='bind' and value.get('read_only') is True for value in values)
    return {value['target']:value['source'] for value in values}

def boundary(spec,service):
    value=spec['services'][service];env=value['environment']
    assert isinstance(env,dict) and value['read_only'] is True
    assert not any(value.get(key) for key in ['ports','privileged','devices','pid','ipc','network_mode','extra_hosts','secrets'])
    assert set(value.get('cap_drop',[]))=={'ALL'} and not value.get('cap_add')
    assert 'no-new-privileges:true' in value.get('security_opt',[]) or 'no-new-privileges' in value.get('security_opt',[])
    assert value['user']==('10001:10001' if service=='api' else 'node')
    assert value.get('pull_policy','never')=='never'
    network_map(spec,service)
    if service=='api':
        assert mounts(spec,service)==IDENTITIES
        assert env['AZUMS_ENV']=='staging' and env['AZUMS_BROWSER_ORIGIN']==env['AZUMS_HOSTED_ORIGIN']==ORIGIN
        assert env['AZUMS_DATABASE_URL_FILE']=='/run/secrets/database_url'
        assert not any(FORBIDDEN.search(name) for name in env),'ordinary service privileged/provider authority denied'
        assert all(env.get(name,'false')=='false' for name in CLOSED)
    else:
        assert not mounts(spec,service)
        assert value['command']==(['node','.output/server/index.mjs'] if service=='web' else ['node','tools/hosted-renderer.mjs'])
        assert not any(re.search(r'PASSWORD|SECRET|TOKEN|DATABASE|API_KEY|PROVIDER|TURNKEY|ALCHEMY|PAYSTACK|SMTP',name,re.I) for name in env)
        if service=='presentation':assert env['AZUMS_HOSTED_ORIGIN']==ORIGIN

def live_matches(spec,service,actual,expected_image):
    boundary(spec,service);value=spec['services'][service]
    assert actual['Image']==expected_image and actual['State']['Running']
    labels=actual['Config']['Labels']
    assert labels['com.docker.compose.project']=='azums-staging' and labels['com.docker.compose.service']==service
    assert labels['com.docker.compose.project.config_files']==(API_COMPOSE if service=='api' else UI_COMPOSE)
    assert actual['Config']['User']==value['user'] and actual['HostConfig']['ReadonlyRootfs'] is True
    assert not actual['HostConfig'].get('Privileged') and not actual['HostConfig'].get('PortBindings')
    assert {name:info['IPAddress'] for name,info in actual['NetworkSettings']['Networks'].items()}==network_map(spec,service)
    assert {m['Destination']:m['Source'] for m in actual['Mounts']}==mounts(spec,service) and all(not m['RW'] for m in actual['Mounts'])
    actual_env=dict(item.split('=',1) for item in actual['Config']['Env'] if '=' in item)
    assert all(actual_env.get(name)==content for name,content in value['environment'].items()),'existing service environment drift'
    if service=='api':assert {k:v for k,v in actual_env.items() if k.startswith('AZUMS_')}==value['environment']

def prepare(api_original,ui_original,api_image,closed_image,web_image,source,actual):
    for image in [api_image,closed_image,web_image]:identity(image)
    assert len({api_image,closed_image,OLD_API})==3 and web_image!=OLD_UI
    assert re.fullmatch(r'[a-f0-9]{64}',source)
    assert set(api_original['services'])=={'api'} and set(ui_original['services'])=={'web','presentation'}
    for service in ['api','web','presentation']:
        original=api_original if service=='api' else ui_original
        assert original['services'][service]['image']==(OLD_API if service=='api' else OLD_UI)
        live_matches(original,service,actual[service],OLD_API if service=='api' else OLD_UI)
    api=copy.deepcopy(api_original);closed=copy.deepcopy(api_original);ui=copy.deepcopy(ui_original)
    for result,selected,open_registration in [(api,api_image,True),(closed,closed_image,False)]:
        value=result['services']['api'];value['image']=selected;value['pull_policy']='never'
        value.setdefault('labels',{}).update({'com.azums.source-sha256':source,'com.azums.schema-version':'76'})
        value['environment'].update({name:'false' for name in CLOSED})
        value['environment']['AZUMS_NATIVE_WALLETS_ENABLED']='true' if open_registration else 'false'
        value['environment']['AZUMS_BROWSER_WALLET_KEYS_ENABLED']='true' if open_registration else 'false'
        boundary(result,'api')
    for name in ['web','presentation']:
        value=ui['services'][name];value['image']=web_image;value['pull_policy']='never'
        value.setdefault('labels',{}).update({'com.azums.source-sha256':source,'com.azums.schema-version':'76'})
        boundary(ui,name)
    return {'api':api,'closed':closed,'ui':ui}
