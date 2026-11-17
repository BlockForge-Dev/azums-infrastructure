"""Local/sandbox onboarding and tenancy checks. All KYB decisions are fixtures.

No real business verification, paid plan, vendor callback or live activation.
Fixture account secrets are saved only under ignored .local for browser QA.
"""
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import hashlib
import json
import os
import subprocess
import uuid

import check_m07 as iam
from dev_stack import ROOT, compose, environment, wait_ready

CHECKS=[]
LOCAL=environment('local');SANDBOX=environment('sandbox')


def sql(statement,env=LOCAL,ok=True):
    p=subprocess.run(['docker','compose','exec','-T','postgres','psql','-U','azums_local','-d','azums_local','-Atc',statement],cwd=ROOT,env=env,capture_output=True,text=True,timeout=60)
    if ok:assert p.returncode==0,'database fixture operation failed (private output omitted)'
    return p.stdout.strip() if ok else p.returncode


def signup(label,env=LOCAL):
    prior_base=iam.BASE;prior_docker=iam.docker
    iam.BASE='http://127.0.0.1:'+env['AZUMS_API_PORT']
    def docker(*args,ok=True):
        p=subprocess.run(['docker','compose',*args],cwd=ROOT,env=env,capture_output=True,text=True,timeout=120)
        if ok:assert p.returncode==0,'mailbox fixture failed (private output omitted)'
        return p
    iam.docker=docker
    try:return iam.signup(label)
    finally:iam.BASE=prior_base;iam.docker=prior_docker


def base(org):return '/v1/organizations/'+org
def state(client,org):return client.call(base(org)+'/onboarding')['onboarding']
def profile(client,org,name='M09 Example Payments',revision=None,expected=200):
    revision=state(client,org)['revision'] if revision is None else revision
    return client.call(base(org)+'/onboarding/profile',{'business_name':name,'country_code':'ng','business_model':'payment_fintech','sandbox_notice_version':'sandbox-onboarding-v1','sandbox_notice_accepted':True,'expected_revision':revision},method='PATCH',expected=expected)
def plan(client,org,identifier='sandbox_free',expected=200):
    o=state(client,org)
    return client.call(base(org)+'/onboarding/plan',{'plan_id':identifier,'catalog_version':o['catalog']['version'],'expected_revision':o['revision']},method='PUT',expected=expected)
def submit(client,org):return client.call(base(org)+'/onboarding/kyb',{'expected_revision':state(client,org)['revision']},expected=201)['submission_id']
def review(org,submission,decision,case,env=LOCAL,ok=True):
    p=subprocess.run(['docker','compose','exec','-T','api','azums-api','local-kyb-review',org,submission,decision,case],cwd=ROOT,env=env,capture_output=True,text=True,timeout=90)
    if ok:
        assert p.returncode==0,'fixture review failed (output omitted)'
        result=json.loads(p.stdout.strip().splitlines()[-1]);assert result['real_business_verification'] is False and result['production_enabled'] is False
        return result
    assert p.returncode!=0,'invalid fixture review unexpectedly succeeded'
def check(name,work):
    work();CHECKS.append({'name':name,'status':'PASS'});print('PASS '+name,flush=True)


def main():
    wait_ready(LOCAL);wait_ready(SANDBOX)
    for env in [LOCAL,SANDBOX]:
        system=iam.Client(base='http://127.0.0.1:'+env['AZUMS_API_PORT']).call('/v1/system')
        assert system['milestone'] in ['V2 M09','V2 M10','V2 M11','V2 M12','V2 M13','V2 M14','V2 M15','V2 M16','V2 M17','V2 M18','V2 M19','V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30'] and system['environment']==env['AZUMS_ENVIRONMENT'] and not system['mainnet_enabled']
    a=signup('m09-owner-a');b=signup('m09-owner-b');ca=a['client'];cb=b['client']
    orga=ca.call('/v1/organizations',{'name':'M09 Cedar Payments'},expected=201)['organization']['id']
    orgb=cb.call('/v1/organizations',{'name':'M09 Other Payments'},expected=201)['organization']['id']

    def defaults():
        for client,org in [(ca,orga),(cb,orgb)]:
            o=state(client,org);assert o['revision']==0 and not o['sandbox_setup']['ready'] and o['kyb']['status']=='not_submitted'
            assert not o['live_mode_available'] and not o['production_eligibility']['allowed'] and len(o['production_eligibility']['blockers'])==5
            assert all(p['price'] is None and not p['production_eligible'] for p in o['catalog']['plans'])
        # New organizations initialize lazily on onboarding GET. Unrelated registry-only
        # organizations need not have requested their onboarding record yet.
        assert sql(f"SELECT count(*) FROM organizations o LEFT JOIN organization_onboarding b ON b.organization_id=o.id WHERE b.organization_id IS NULL AND o.id IN ('{uuid.UUID(orga)}','{uuid.UUID(orgb)}')")=='0'
    check('new and existing organizations have sandbox-only defaults, explicit blockers and unpriced non-production plans',defaults)

    def validation():
        path=base(orga)+'/onboarding/profile';template={'business_name':'Test Payments','country_code':'NG','business_model':'payment_fintech','sandbox_notice_version':'sandbox-onboarding-v1','sandbox_notice_accepted':True,'expected_revision':0}
        for field,value in [('country_code','N123'),('business_model','unsupported'),('sandbox_notice_version','old'),('sandbox_notice_accepted',False),('business_name','x')]:
            body=dict(template);body[field]=value;ca.call(path,body,method='PATCH',expected=400)
        body=dict(template);body['production_enabled']=True;ca.call(path,body,method='PATCH',expected=400)
        ca.call(base(orga)+'/onboarding/kyb',{'expected_revision':0},expected=400)
        assert state(ca,orga)['revision']==0
        profile(ca,orga);profile(cb,orgb,'Other Tenant Business')
        assert state(ca,orga)['profile']['country_code']=='NG' and state(ca,orga)['profile']['declaration_only']
    check('strict declarations and current sandbox notice required; invalid inputs cannot change state',validation)

    roles={'owner':a}
    for role in ['admin','developer','operator','finance','approver','auditor']:
        account=signup('m09-'+role);roles[role]=account
        ca.call(base(orga)+'/invitations',{'email':account['email'],'role':role},expected=201)
        token=iam.mailbox(account['email'])['token'];account['client'].call('/v1/invitations/accept',{'token':token})

    def permissions():
        for role,account in roles.items():
            client=account['client'];o=state(client,orga)
            assert o['actions']['edit_profile']==(role in ['owner','admin'])
            assert o['actions']['select_plan']==(role in ['owner','admin','finance'])
            profile(client,orga,revision=-1,expected=409 if role in ['owner','admin'] else 403)
            body={'plan_id':'sandbox_free','catalog_version':'sandbox-catalog-v1','expected_revision':-1}
            client.call(base(orga)+'/onboarding/plan',body,method='PUT',expected=409 if role in ['owner','admin','finance'] else 403)
        plan(roles['finance']['client'],orga)
        assert state(ca,orga)['sandbox_setup']['ready']
    check('all seven roles enforce onboarding permissions; finance selects a sandbox plan without KYB write authority',permissions)

    shared={}
    def isolation():
        ca.call(base(orgb)+'/onboarding',expected=404);cb.call(base(orga)+'/onboarding',expected=404)
        profile(cb,orga,revision=0,expected=404)
        for suffix in ['/keys','/members','/audit','/sandbox/jobs','/onboarding/kyb']:
            cb.call(base(orga)+suffix,expected=404)
        sid=submit(ca,orga);shared['submission']=sid
        cb.call(base(orgb)+'/onboarding/kyb/'+sid,expected=404)
        assert not cb.call(base(orgb)+'/onboarding/kyb')['submissions']
        badkey=iam.key(ca,orga,['jobs:read']);iam.Client(badkey['secret']).call(base(orga)+'/onboarding',expected=403)
        issued=iam.key(ca,orga,['organization:read']);shared['key']=issued
        service=iam.Client(issued['secret']);assert not state(service,orga)['actions']['select_plan']
        profile(service,orga,revision=-1,expected=403);plan(service,orga,expected=403)
        service.call(base(orgb)+'/onboarding',expected=404)
    check('two tenants isolate actual profiles, submissions, IAM, audit and jobs; service keys cannot manage onboarding',isolation)

    def lifecycle():
        sid=shared['submission'];case='fixture_case_'+uuid.uuid4().hex[:12]
        review(orgb,sid,'in_review',case,ok=False)
        review(orga,sid,'fixture_approved',case,ok=False)
        ca.call(base(orga)+'/onboarding/kyb/'+sid+'/review',{'decision':'approved'},expected=404)
        review(orga,sid,'in_review',case)
        assert state(ca,orga)['kyb']['status']=='in_review'
        review(orga,sid,'fixture_approved','fixture_case_other',ok=False)
        review(orga,sid,'fixture_approved',case)
        assert review(orga,sid,'fixture_approved',case)['replayed']
        o=state(ca,orga);assert o['kyb']['status']=='fixture_approved' and not o['kyb']['real_business_verification'] and not o['production_eligibility']['allowed']
        review(orga,sid,'fixture_rejected',case,ok=False)
        shared['case']=case
    check('operator-only simulated KYB follows exact review transitions and remains distinct from real approval',lifecycle)

    def invalidation():
        old=shared['submission'];profile(ca,orga,'Revised Cedar Business')
        o=state(ca,orga);assert o['kyb']['status']=='not_submitted' and o['kyb']['submission_id'] is None
        review(orga,old,'fixture_approved',shared['case'],ok=False)
        history=ca.call(base(orga)+'/onboarding/kyb/'+old)['submissions'][0]
        assert history['snapshot']['business_name']=='M09 Example Payments' and history['status']=='fixture_approved'
        assert sql(f"UPDATE iam_kyb_submissions SET snapshot='{{}}'::jsonb WHERE id='{uuid.UUID(old)}'",ok=False)!=0
        current=submit(ca,orga);case='fixture_case_'+uuid.uuid4().hex[:12]
        review(orga,current,'in_review',case);review(orga,current,'fixture_rejected',case)
        assert state(ca,orga)['kyb']['status']=='fixture_rejected'
    check('editing declarations invalidates current review; old snapshots persist and stale decisions cannot apply',invalidation)

    def concurrency():
        revision=state(ca,orga)['revision']
        def update(_):
            c=iam.Client();token=ca.cookie()
            try:
                c.call(base(orga)+'/onboarding/profile',{'business_name':'Concurrent Cedar','country_code':'NG','business_model':'payment_fintech','sandbox_notice_version':'sandbox-onboarding-v1','sandbox_notice_accepted':True,'expected_revision':revision},method='PATCH',headers={'Cookie':'azums_session='+token});return 200
            except AssertionError as error:
                if ': 409, expected 200' in str(error):return 409
                raise
        with ThreadPoolExecutor(max_workers=2) as pool:results=list(pool.map(update,range(2)))
        assert sorted(results)==[200,409] and state(ca,orga)['revision']==revision+1
    check('concurrent profile changes use revision fencing instead of silently overwriting declarations',concurrency)

    def denies_live():
        for client in [ca,roles['finance']['client'],iam.Client(shared['key']['secret'])]:
            client.call(base(orga)+'/production/activate',{},expected=403)
        plan(ca,orga,'production',expected=400)
        for statement in [f"UPDATE organizations SET production_enabled=true WHERE id='{uuid.UUID(orga)}'",f"UPDATE organizations SET legal_status='approved' WHERE id='{uuid.UUID(orga)}'",f"UPDATE organization_onboarding SET selected_plan_id='live_enterprise' WHERE organization_id='{uuid.UUID(orga)}'"]:
            assert sql(statement,ok=False)!=0
        assert sql(f"SELECT production_enabled||'|'||legal_status FROM organizations WHERE id='{uuid.UUID(orga)}'")=='false|pending'
        events=ca.call(base(orga)+'/audit')['events'];actions={e['action'] for e in events}
        assert {'onboarding.profile_updated','onboarding.plan_selected','onboarding.kyb_submitted','onboarding.kyb_fixture_reviewed','production.activation_denied'}<=actions
        review_event=next(e for e in events if e['action']=='onboarding.kyb_fixture_reviewed')
        assert review_event['actor_id']==str(uuid.UUID(int=0)) and review_event['details']['actor_type']=='development_fixture_operator'
    check('fixture approvals, plan selections and direct DB edits cannot enable production; denials and changes audited',denies_live)

    def demotion():
        finance=roles['finance'];ca.call(base(orga)+'/members/'+finance['user_id'],{'role':'auditor','active':True},method='PATCH')
        plan(finance['client'],orga,expected=403)
        ca.call(base(orga)+'/members/'+finance['user_id'],{'role':'finance','active':False},method='PATCH')
        finance['client'].call(base(orga)+'/onboarding',expected=404)
        ca.call(base(orga)+'/members/'+finance['user_id'],{'role':'finance','active':True},method='PATCH')
        issued=shared['key'];ca.call(base(orga)+'/keys/'+issued['id'],{},method='DELETE');iam.Client(issued['secret']).call(base(orga)+'/onboarding',expected=401)
    check('role changes, disabled membership and key revocation immediately affect onboarding access',demotion)

    sandbox={}
    def sandbox_flow():
        account=signup('m09-sandbox-owner',SANDBOX);client=account['client'];org=client.call('/v1/organizations',{'name':'M09 Sandbox Company'},expected=201)['organization']['id']
        profile(client,org,'Sandbox Declared Business');plan(client,org,'evaluation');sid=submit(client,org)
        review(org,sid,'in_review','fixture_case_sandbox',SANDBOX);review(org,sid,'fixture_approved','fixture_case_sandbox',SANDBOX)
        assert state(client,org)['sandbox_setup']['ready'] and not state(client,org)['production_eligibility']['allowed']
        localcookie=ca.cookie();sandboxcookie=client.cookie()
        assert any(c.name=='azums_sandbox_session' for c in client.jar)
        headers={'Cookie':f'azums_session={localcookie}; azums_sandbox_session={sandboxcookie}'}
        assert ca.call('/v1/auth/me',headers=headers)['user']['id']==a['user_id']
        assert client.call('/v1/auth/me',headers=headers)['user']['id']==account['user_id']
        client.call('/v1/auth/me',headers={'Cookie':'azums_session='+localcookie},expected=401)
        ca.call('/v1/auth/me',headers={'Cookie':'azums_sandbox_session='+sandboxcookie},expected=401)
        account['organization_id']=org;sandbox.update(account)
    check('complete onboarding works in isolated sandbox; physical environments select distinct browser session cookies',sandbox_flow)

    def storage():
        for env in [LOCAL,SANDBOX]:
            logs=compose(env,'logs','--no-color','--no-log-prefix','api',capture=True).stdout.decode()
            assert all(value not in logs for value in iam.SECRETS if value),'fixture credential appeared in logs (value omitted)'
    check('onboarding and fixture operations retain credential-free application logs',storage)

    fixtures={'owner_a':a,'owner_b':b,'finance':roles['finance'],'auditor':roles['auditor'],'sandbox_owner':sandbox,'organization_a':orga,'organization_b':orgb}
    serial={name:{k:v for k,v in value.items() if k!='client'} if isinstance(value,dict) else value for name,value in fixtures.items()}
    target=ROOT/'.local/m09-fixtures.json';target.write_text(json.dumps(serial,indent=2));target.chmod(0o600)
    output=ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m09');output.mkdir(parents=True,exist_ok=True)
    report={'milestone':'V2 M09','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':CHECKS,'scope':'actual IAM/onboarding/diagnostic resources in local and isolated sandbox','kyb_mode':'local_fixture','real_business_verification':False,'production_enabled':False,'limitations':['External mail delivery, real KYB and legal/security/commercial activation are not certified','Wallet/order/financial-ledger/invoice/webhook objects are absent; their isolation must be tested when those modules are delivered','Fixture reviews use a named development-operator actor type with nil actor UUID, not a real compliance reviewer']}
    (output/'api-checks.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f'V2 M09: {len(CHECKS)} check groups PASS. Test credentials not printed.',flush=True)


if __name__=='__main__':main()
