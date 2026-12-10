"""Pure, reviewable staging API replacement spec. No Docker or file mutations."""
import ipaddress
from pathlib import PurePosixPath
import re

OLD_IMAGE='sha256:fa9eb5c5cd0fa624b0f33b645fc8318337e0b81f92151fa3d558fdebaa962e8b'
ENV={'AZUMS_ENV','AZUMS_API_BIND','AZUMS_BROWSER_ORIGIN','AZUMS_HOSTED_ORIGIN',
     'AZUMS_TRUSTED_PROXY_IP','AZUMS_MAIL_DELIVERY','AZUMS_MAIL_RECIPIENTS',
     'AZUMS_IDENTITY_KEY_FILE','AZUMS_SANDBOX_TOKEN_FILE','AZUMS_WEBSITE_LEADS_ENABLED'}

def prepare(inspected,image,runtime_url_file,source_sha):
    c=inspected['Config'];labels=c.get('Labels',{});h=inspected['HostConfig']
    if labels.get('com.docker.compose.project')!='azums-staging' or labels.get('com.docker.compose.service')!='api' or inspected['Image']!=OLD_IMAGE:
        raise ValueError('exact current staging API required')
    if not re.fullmatch(r'sha256:[a-f0-9]{64}',image) or not re.fullmatch(r'[a-f0-9]{64}',source_sha):
        raise ValueError('exact tested candidate identities required')
    path=PurePosixPath(runtime_url_file)
    if not path.is_absolute() or '..' in path.parts or not path.is_relative_to('/opt/azums/rsg02/staging-wallet-activation') or path.name!='runtime_database_url':
        raise ValueError('separate scoped runtime credential file required')
    old=dict(v.split('=',1) for v in c.get('Env',[]) if '=' in v)
    if old.get('AZUMS_ENV')!='staging' or old.get('AZUMS_BROWSER_ORIGIN')!='https://staging.getazums.com' or old.get('AZUMS_DATABASE_URL'):
        raise ValueError('staging file-based credential boundary required')
    if c.get('User') not in ('10001','10001:10001') or h.get('Privileged') or h.get('PortBindings'):
        raise ValueError('review required for unexpected runtime identity or published port')
    env={k:v for k,v in old.items() if k in ENV}
    for key in ['AZUMS_IDENTITY_KEY_FILE','AZUMS_SANDBOX_TOKEN_FILE','AZUMS_MAIL_DELIVERY','AZUMS_MAIL_RECIPIENTS','AZUMS_HOSTED_ORIGIN','AZUMS_TRUSTED_PROXY_IP']:
        if not env.get(key):raise ValueError('required existing account/session configuration missing')
    if env['AZUMS_HOSTED_ORIGIN']!='https://staging.getazums.com' or not ipaddress.ip_address(env['AZUMS_TRUSTED_PROXY_IP']).is_private:
        raise ValueError('existing staging gateway boundary required')
    volumes=[]
    for key in ['AZUMS_IDENTITY_KEY_FILE','AZUMS_SANDBOX_TOKEN_FILE']:
        selected=[m for m in inspected['Mounts'] if m['Destination']==env[key]]
        if len(selected)!=1 or selected[0]['Type']!='bind' or selected[0]['RW'] or not PurePosixPath(selected[0]['Source']).is_absolute():
            raise ValueError('exact read-only existing identity binding required')
        volumes.append({'type':'bind','source':selected[0]['Source'],'target':env[key],'read_only':True})
    env.update(AZUMS_DATABASE_URL_FILE='/run/secrets/database_url',AZUMS_API_BIND='0.0.0.0:8080',
        AZUMS_PAYSTACK_ENABLED='false',AZUMS_NATIVE_WALLETS_ENABLED='false',AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED='false',
        AZUMS_FAULTS_ENABLED='false',AZUMS_LAB_ENABLED='false',AZUMS_SIGNER_FIXTURE_ENABLED='false')
    volumes.append({'type':'bind','source':str(path),'target':'/run/secrets/database_url','read_only':True})
    networks={};bindings={}
    for name,value in inspected['NetworkSettings']['Networks'].items():
        if name!='azums_hosted_ingress' and not name.startswith('azums-staging_'):
            raise ValueError('unexpected cross-project network')
        if not value.get('IPAddress') or not ipaddress.ip_address(value['IPAddress']).is_private:
            raise ValueError('existing private network address required')
        aliases=value.get('Aliases') or []
        if any(not re.fullmatch(r'[A-Za-z0-9_.-]{1,100}',a) for a in aliases):raise ValueError('invalid existing network alias')
        networks[name]={'external':True,'name':name}
        bindings[name]={'ipv4_address':value['IPAddress'],'aliases':aliases}
        if value.get('GlobalIPv6Address'):
            address=value['GlobalIPv6Address']
            if not ipaddress.ip_address(address).is_private:raise ValueError('unexpected public IPv6')
            bindings[name]['ipv6_address']=address
    if 'azums_hosted_ingress' not in networks:raise ValueError('existing gateway network required')
    service={'image':image,'command':['azums-api'],'user':'10001:10001','environment':env,'volumes':volumes,
        'networks':bindings,'read_only':True,'cap_drop':['ALL'],'security_opt':['no-new-privileges:true'],
        'tmpfs':['/tmp:size=32m,mode=1777'],'pids_limit':128,'mem_limit':'1g','cpus':0.75,
        'restart':'unless-stopped','labels':{'com.azums.source-sha256':source_sha}}
    return {'name':'azums-staging','services':{'api':service},'networks':networks}
