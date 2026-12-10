"""Pure rollout boundaries and recovery selection; zero Docker/provider calls."""
from pathlib import Path
import copy,datetime,json,uuid
from common import ROOT,save
import service_specs as specs
import deploy_remote as deploy
import readonly_reader_spec as reader

def fixture():
    documents={};actual={}
    for name in ['api','web','presentation']:
        api=name=='api';env={'AZUMS_ENV':'staging','AZUMS_BROWSER_ORIGIN':specs.ORIGIN,'AZUMS_HOSTED_ORIGIN':specs.ORIGIN,'AZUMS_DATABASE_URL_FILE':'/run/secrets/database_url','AZUMS_NATIVE_WALLETS_ENABLED':'false',**{key:'false' for key in specs.CLOSED}} if api else {'NODE_ENV':'production','HOST':'0.0.0.0','PORT':'3000'}
        if name=='presentation':env['AZUMS_HOSTED_ORIGIN']=specs.ORIGIN
        service={'image':specs.OLD_API if api else specs.OLD_UI,'read_only':True,'user':'10001:10001' if api else 'node','environment':env,'volumes':[{'type':'bind','source':source,'target':target,'read_only':True} for target,source in specs.IDENTITIES.items()] if api else [],'networks':{network:{'ipv4_address':ip} for network,ip in specs.IPS[name].items()},'cap_drop':['ALL'],'security_opt':['no-new-privileges:true'],'labels':{'preserve-me':'unchanged'},'mem_limit':'1g' if api else '512m','cpus':'0.75' if api else '0.5','restart':'unless-stopped'}
        if not api:service['command']=['node','.output/server/index.mjs'] if name=='web' else ['node','tools/hosted-renderer.mjs']
        documents[name]={'services':{name:service},'networks':{network:{'external':True,'name':network} for network in specs.IPS[name]}}
        actual[name]={'Image':service['image'],'State':{'Running':True},'Config':{'User':service['user'],'Env':[key+'='+value for key,value in env.items()],'Labels':{'com.docker.compose.project':'azums-staging','com.docker.compose.service':name,'com.docker.compose.project.config_files':specs.API_COMPOSE if api else specs.UI_COMPOSE}},'HostConfig':{'ReadonlyRootfs':True,'Privileged':False,'PortBindings':{}},'Mounts':[{'Source':value['source'],'Destination':value['target'],'RW':False} for value in service['volumes']],'NetworkSettings':{'Networks':{network:{'IPAddress':ip} for network,ip in specs.IPS[name].items()}}}
    ui={'services':{**documents['web']['services'],**documents['presentation']['services']},'networks':{**documents['web']['networks'],**documents['presentation']['networks']}}
    return documents['api'],ui,actual

def main():
    folder=ROOT/'.local/rsg02'/('browser-rollout-plan-guards-'+uuid.uuid4().hex[:10]);folder.mkdir();facts=[]
    def fact(name):facts.append({'check':name,'status':'PASS'})
    original,ui,actual=fixture();before=copy.deepcopy([original,ui,actual])
    def prepare(a=original,u=ui,live=actual):return specs.prepare(a,u,'sha256:'+'1'*64,'sha256:'+'2'*64,'sha256:'+'3'*64,'4'*64,live)
    values=prepare();assert [original,ui,actual]==before;fact('pure_transform_does_not_mutate_donor_or_live_metadata')
    for kind in ['api','closed']:
        selected=values[kind]['services']['api'];source=original['services']['api']
        for key in ['user','read_only','volumes','networks','cap_drop','security_opt','mem_limit','cpus','restart']:assert selected[key]==source[key]
    fact('session_identity_mounts_static_ips_nonroot_caps_and_resource_limits_preserved')
    for key in specs.CLOSED:assert values['api']['services']['api']['environment'][key]=='false'
    assert values['api']['services']['api']['environment']['AZUMS_BROWSER_WALLET_KEYS_ENABLED']=='true'
    assert values['api']['services']['api']['environment']['AZUMS_NATIVE_WALLETS_ENABLED']=='true';fact('only_customer_registration_gates_open_no_provider_authority_added')
    assert values['closed']['services']['api']['environment']['AZUMS_BROWSER_WALLET_KEYS_ENABLED']=='false' and values['closed']['services']['api']['environment']['AZUMS_NATIVE_WALLETS_ENABLED']=='false';fact('schema76_recovery_closes_browser_and_native_entrypoints')
    for name in ['web','presentation']:
        baseline=copy.deepcopy(ui['services'][name]);result=copy.deepcopy(values['ui']['services'][name]);baseline.pop('image');result.pop('image');result.pop('pull_policy');result['labels'].pop('com.azums.source-sha256');result['labels'].pop('com.azums.schema-version');assert baseline==result
    fact('lovable_web_commands_env_static_networks_and_limits_preserved_exactly')
    cases=[]
    def case(name,mutate):
        a,u,live=fixture();mutate(a,u,live)
        try:prepare(a,u,live)
        except (AssertionError,KeyError):facts.append({'check':name,'status':'PASS'});return
        raise AssertionError('unsafe donor accepted: '+name)
    case('reject_runtime_operator_credential',lambda a,u,l:a['services']['api']['environment'].update(AZUMS_WALLET_OPERATOR_DATABASE_URL_FILE='/tmp/private'))
    case('reject_readwrite_existing_identity',lambda a,u,l:a['services']['api']['volumes'][0].update(read_only=False))
    case('reject_new_provider_mount',lambda a,u,l:a['services']['api']['volumes'].append({'source':'/private/provider','target':'/run/secrets/provider','read_only':True}))
    case('reject_static_ip_drift',lambda a,u,l:a['services']['api']['networks']['azums_hosted_ingress'].update(ipv4_address='172.29.45.99'))
    case('reject_real_financial_execution_flag',lambda a,u,l:a['services']['api']['environment'].update(AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED='true'))
    case('reject_landing_page_credentials',lambda a,u,l:u['services']['web']['environment'].update(PAYSTACK_SECRET_KEY='synthetic'))
    case('reject_production_origin',lambda a,u,l:a['services']['api']['environment'].update(AZUMS_ENV='production'))
    case('reject_unexpected_live_image',lambda a,u,l:l['api'].update(Image='sha256:'+'9'*64))
    case('reject_privileged_frontend',lambda a,u,l:u['services']['presentation'].update(privileged=True))
    assert deploy.recovery_choice('76|76|0')=='closed.compose.json';assert deploy.recovery_choice('74|74|0')=='original-api.compose.json';fact('committed76_never_selects_old74_recovery_binary')
    for state in ['75|75|0','76|76|1','74|75|0','0||0']:
        try:deploy.recovery_choice(state)
        except AssertionError:continue
        raise AssertionError('ambiguous schema recovery accepted')
    fact('partial_unknown_or_failed_journal_leaves_admissions_stopped')
    now=datetime.datetime.now(datetime.timezone.utc)
    evidence={'status':'PASS_INDEPENDENT_READONLY_PROVIDER_AND_ACCEPTED_ONEOFF_EVIDENCE','source_fingerprint':'4'*64,'schema':76,'observed_utc':now.isoformat(),'turnkey':{'identity_verified':True,'principal_non_root':True,'read_only_credential_verified':True,'all_policy_pages_examined':True,'effective_policy_scan_complete':True,'allow_policy_count':0,'creation_allow_count':0,'signing_allow_count':0,'export_allow_count':0,'identity_and_policy_evidence_sha256':'a'*64},'alchemy':{'solana_network':'devnet','base_chain_id':84532,'rpc_identities_verified':True},'accepted_oneoff':{'status':'accepted','customer_only_root_verified':True,'accounts_verified':True,'resolution_id':str(uuid.uuid4()),'evidence_sha256':'b'*64}}
    optional=reader.prepare(values['api'],'sha256:'+'1'*64,'4'*64,evidence,now=now)
    assert len(optional['services']['api']['volumes'])==5 and len(values['api']['services']['api']['volumes'])==3 and len(values['closed']['services']['api']['volumes'])==3
    fact('optional_reader_only_adds_exact_two_readonly_files_after_accepted_oneoff')
    for name,modify in [
        ('reader_rejects_unaccepted_oneoff',lambda v:v['accepted_oneoff'].update(status='pending')),
        ('reader_rejects_any_allow_policy',lambda v:v['turnkey'].update(allow_policy_count=1)),
        ('reader_rejects_incomplete_policy_pagination',lambda v:v['turnkey'].update(all_policy_pages_examined=False)),
        ('reader_rejects_privileged_provider_root',lambda v:v['turnkey'].update(principal_non_root=False)),
        ('reader_rejects_stale_provider_evidence',lambda v:v.update(observed_utc=(now-datetime.timedelta(minutes=6)).isoformat())),
        ('reader_rejects_wrong_chain',lambda v:v['alchemy'].update(base_chain_id=8453)),
    ]:
        altered=copy.deepcopy(evidence);modify(altered)
        try:reader.prepare(values['api'],'sha256:'+'1'*64,'4'*64,altered,now=now)
        except AssertionError:fact(name);continue
        raise AssertionError('unaccepted readonly evidence used')
    record={'status':'PASS_PURE_ROLLOUT_AND_RECOVERY_BOUNDARIES','facts':facts,'provider_requests':0,'vps_sessions':0,'docker_calls':0}
    save(folder/'result.json',record);print(json.dumps({'status':record['status'],'checks':len(facts),'folder':str(folder)}))
if __name__=='__main__':main()
