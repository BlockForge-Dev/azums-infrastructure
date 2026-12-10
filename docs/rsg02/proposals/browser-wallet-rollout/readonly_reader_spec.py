"""Optional PURE post-acceptance reader spec. Never deployed automatically.

The root operator must obtain fresh independent provider evidence and an accepted
canonical oneoff resolution before invoking this transformation. The ordinary
API receives no operator/database or reusable creation/signing authorization.
"""
import copy,datetime,re
import service_specs as specs

PROVIDERS={
 'AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE':('/opt/azums/staging/provider-config/turnkey-staging.json','/run/secrets/turnkey_platform_staging'),
 'AZUMS_ALCHEMY_SETTINGS_FILE':('/opt/azums/staging/provider-config/alchemy-staging.json','/run/secrets/alchemy_staging'),
}

def prepare(original,image,source,evidence,*,now=None):
    specs.identity(image);assert re.fullmatch(r'[a-f0-9]{64}',source)
    assert set(original['services'])=={'api'}
    specs.boundary(original,'api');base=original['services']['api']
    assert base['image']==image and base['labels']['com.azums.source-sha256']==source and base['labels']['com.azums.schema-version']=='76'
    assert evidence['status']=='PASS_INDEPENDENT_READONLY_PROVIDER_AND_ACCEPTED_ONEOFF_EVIDENCE'
    assert evidence['source_fingerprint']==source and evidence['schema']==76
    now=now or datetime.datetime.now(datetime.timezone.utc);observed=datetime.datetime.fromisoformat(evidence['observed_utc'])
    assert observed.utcoffset()==datetime.timedelta(0) and -2<=(now-observed).total_seconds()<=300,'fresh independent provider evidence required'
    turnkey=evidence['turnkey']
    assert turnkey['identity_verified'] is True and turnkey['principal_non_root'] is True and turnkey['read_only_credential_verified'] is True
    assert turnkey['all_policy_pages_examined'] is True and turnkey['effective_policy_scan_complete'] is True
    assert turnkey['allow_policy_count']==0 and turnkey['creation_allow_count']==turnkey['signing_allow_count']==turnkey['export_allow_count']==0
    assert re.fullmatch(r'[a-f0-9]{64}',turnkey['identity_and_policy_evidence_sha256'])
    alchemy=evidence['alchemy'];assert alchemy['solana_network']=='devnet' and alchemy['base_chain_id']==84532 and alchemy['rpc_identities_verified'] is True
    accepted=evidence['accepted_oneoff'];assert accepted['status']=='accepted' and accepted['customer_only_root_verified'] is True and accepted['accounts_verified'] is True
    assert re.fullmatch(r'[a-f0-9-]{36}',accepted['resolution_id']) and re.fullmatch(r'[a-f0-9]{64}',accepted['evidence_sha256'])
    result=copy.deepcopy(original);api=result['services']['api']
    for name,(source_path,target) in PROVIDERS.items():
        api['environment'][name]=target;api['volumes'].append({'type':'bind','source':source_path,'target':target,'read_only':True})
    assert len(api['volumes'])==5 and all(mount['read_only'] for mount in api['volumes'])
    assert {m['target']:m['source'] for m in api['volumes']}=={**specs.IDENTITIES,**{target:source for source,target in PROVIDERS.values()}}
    assert all(api['environment'][name]=='false' for name in specs.CLOSED)
    assert api['user']=='10001:10001' and api['read_only'] is True
    return result
