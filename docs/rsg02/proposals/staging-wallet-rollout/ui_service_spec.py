"""Pure replacement of only the existing credential-free Lovable services."""
import copy,ipaddress,re
OLD='sha256:dcb9cbd2c6427cd48840670051839d5d1666986a7dd43cdf94f6fd88fb6be1b0'
def prepare(values,image):
    assert set(values)=={'web','presentation'} and re.fullmatch(r'sha256:[0-9a-f]{64}',image)
    output={'services':{},'networks':{}}
    for name,value in values.items():
        config=value['Config'];host=value['HostConfig'];labels=config['Labels']
        assert value['Image']==OLD and value['State']['Running'] and labels['com.docker.compose.project']=='azums-staging' and labels['com.docker.compose.service']==name
        assert not value['Mounts'] and not host.get('PortBindings') and not host.get('Privileged')
        command=config['Cmd'];assert command and command[0]=='node'
        assert command==(['node','.output/server/index.mjs'] if name=='web' else ['node','tools/hosted-renderer.mjs'])
        env=dict(item.split('=',1) for item in config.get('Env',[]) if '=' in item)
        if name=='presentation':assert env.get('AZUMS_HOSTED_ORIGIN')=='https://staging.getazums.com'
        assert not any(re.search(r'PASSWORD|SECRET|TOKEN|DATABASE|API_KEY|PROVIDER|TURNKEY|ALCHEMY|PAYSTACK|SMTP',key,re.I) for key in env)
        assert all('getazums.com' not in val or 'https://staging.getazums.com' in val for val in env.values())
        networks={}
        for network,info in value['NetworkSettings']['Networks'].items():
            assert network=='azums_hosted_ingress' or network.startswith('azums-staging_')
            assert ipaddress.ip_address(info['IPAddress']).is_private
            aliases=info.get('Aliases') or [];assert all(re.fullmatch(r'[A-Za-z0-9_.-]{1,100}',s) for s in aliases)
            networks[network]={'ipv4_address':info['IPAddress'],'aliases':copy.deepcopy(aliases)};output['networks'][network]={'external':True,'name':network}
        output['services'][name]={'image':image,'pull_policy':'never','container_name':'azums-staging-'+name+'-1','user':'node','command':copy.deepcopy(command),'environment':env,'networks':networks,'restart':'unless-stopped','read_only':True,'tmpfs':['/tmp:size=64m'],'cap_drop':['ALL'],'security_opt':['no-new-privileges:true'],'mem_limit':'512m','cpus':0.35,'pids_limit':128}
    return output
