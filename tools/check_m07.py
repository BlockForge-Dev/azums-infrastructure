"""Local M07 IAM integration checks. Fixture secrets stay in memory/.local only."""
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path
import base64
import hashlib
import hmac
import http.cookiejar
import json
import os
import struct
import subprocess
import time
import urllib.error
import urllib.request
import uuid

ROOT=Path(__file__).resolve().parents[1]
BASE="http://127.0.0.1:18080"
CHECKS=[]
SECRETS=[]
SUFFIX=uuid.uuid4().hex[:10]

def docker(*args,ok=True):
    p=subprocess.run(["docker","compose",*args],cwd=ROOT,capture_output=True,text=True,timeout=120)
    if ok and p.returncode:raise AssertionError("Docker fixture operation failed; output suppressed")
    return p

def sql(statement,ok=True):
    return docker("exec","-T","postgres","psql","-U","azums_local","-d","azums_local","-Atc",statement,ok=ok)

class Client:
    def __init__(self,key=None,base=None):
        self.jar=http.cookiejar.CookieJar()
        self.opener=urllib.request.build_opener(urllib.request.ProxyHandler({}),urllib.request.HTTPCookieProcessor(self.jar))
        self.key=key
        self.base=base or BASE
        self.last_headers=None
    def cookie(self):
        return next((c.value for c in self.jar if c.name in {"azums_session","azums_sandbox_session"}),"")
    def call(self,path,body=None,method=None,expected=200,headers=None):
        h={"Content-Type":"application/json","X-Azums-CSRF":"1"}
        if self.key:h["Authorization"]="Bearer "+self.key
        h.update(headers or {})
        req=urllib.request.Request(self.base+path,data=None if body is None else json.dumps(body).encode(),headers=h,method=method or ("GET" if body is None else "POST"))
        try:r=self.opener.open(req,timeout=20)
        except urllib.error.HTTPError as error:r=error
        with r:
            status=r.status;value=json.load(r);self.last_headers=r.headers
        # Several milestone suites share the same development peer's auth quota.
        # Wait only during synthetic account setup. Explicit quota tests and all
        # ordinary application requests retain their original response handling.
        waits=getattr(self,'bootstrap_quota_waits',None)
        if status==429 and expected!=429 and path.startswith('/v1/auth/') and waits is not None and waits<2:
            self.bootstrap_quota_waits=waits+1
            print('Fixture bootstrap reached auth quota; waiting for the next minute without changing server limits.',flush=True)
            time.sleep(60-time.time()%60+.2)
            return self.call(path,body,method,expected,headers)
        assert status==expected,f"{req.method} {path}: {status}, expected {expected} (body omitted)"
        rid=self.last_headers.get("x-request-id")
        assert rid and value.get("request_id")==rid
        if isinstance(value.get('secret'),str):SECRETS.append(value['secret'])
        if isinstance(value.get('recovery_codes'),list):SECRETS.extend(value['recovery_codes'])
        return value

def otp(seed,step=None):
    step=int(time.time()/30) if step is None else step
    digest=hmac.new(base64.b32decode(seed+'='*((-len(seed))%8)),struct.pack('>Q',step),hashlib.sha1).digest()
    offset=digest[-1]&15
    return str((struct.unpack('>I',digest[offset:offset+4])[0]&0x7fffffff)%1000000).zfill(6)

def mailbox(address):
    result=docker("exec","-T","api","azums-api","local-mailbox",address)
    message=json.loads(result.stdout.strip().splitlines()[-1])
    SECRETS.append(message["token"])
    return message

def signup(label):
    client=Client();address=f"{label}-{SUFFIX}@example.test";password="Fixture-"+uuid.uuid4().hex
    client.bootstrap_quota_waits=0
    SECRETS.append(password)
    data=client.call('/v1/auth/register',{'email':address,'password':password,'display_name':label.title()+' Builder'},expected=201)
    user=data['user_id'];before=client.cookie();SECRETS.append(before)
    assert 'HttpOnly' in client.last_headers['Set-Cookie'] and 'SameSite=Strict' in client.last_headers['Set-Cookie']
    client.call('/v1/organizations',{'name':'Blocked before verification'},expected=403)
    client.call('/v1/auth/mfa/enroll',{},expected=403)
    message=mailbox(address);assert message['kind']=='verify_email'
    client.call('/v1/auth/verify-email',{'token':message['token']})
    client.call('/v1/auth/verify-email',{'token':message['token']},expected=400)
    client.call('/v1/organizations',{'name':'Blocked before MFA'},expected=403)
    setup=client.call('/v1/auth/mfa/enroll',{});seed=setup['secret'];SECRETS.append(seed)
    code=otp(seed)
    verified=client.call('/v1/auth/mfa/confirm',{'code':code})
    recovery=verified['recovery_codes'];SECRETS.extend(recovery);SECRETS.append(client.cookie())
    assert before!=client.cookie() and len(recovery)==8
    Client().call('/v1/auth/me',expected=401,headers={'Cookie':'azums_session='+before})
    client.call('/v1/auth/mfa/enroll',{},expected=409)
    assert client.call('/v1/auth/me')['user']['mfa_verified']
    client.bootstrap_quota_waits=None
    return {'client':client,'email':address,'password':password,'user_id':user,'seed':seed,'last_code':code,'recovery':recovery}

def relogin(account):
    c=Client();c.call('/v1/auth/login',{'email':account['email'],'password':account['password']})
    assert c.call('/v1/auth/me')['organizations']==[]
    c.call('/v1/organizations',{'name':'Blocked until second factor'},expected=403)
    recovery=account['recovery'].pop(0)
    c.call('/v1/auth/mfa/verify',{'recovery_code':recovery});SECRETS.append(c.cookie())
    account['client']=c
    return c,recovery

def key(client,org,scopes=None):
    value=client.call(f'/v1/organizations/{org}/keys',{'name':'Fixture integration','scopes':scopes or ['organization:read','jobs:read','jobs:write'],'environment':'sandbox','expires_in_seconds':86400},expected=201)
    SECRETS.append(value['secret']);return value

def job(client,org,key_value=None):
    return client.call(f'/v1/organizations/{org}/sandbox/jobs',{'network':'solana','asset':'USDT','scenario':'success'},expected=202,headers={'Idempotency-Key':key_value or str(uuid.uuid4())})['job']

def check(name,fn):
    fn();CHECKS.append({'name':name,'status':'PASS'});print('PASS',name,flush=True)

def main():
    deadline=time.monotonic()+100
    while True:
        try:
            value=Client().call('/v1/system')
            assert value['milestone'] in {'M07','V2 M08','V2 M09','V2 M10','V2 M11','V2 M12','V2 M13','V2 M14','V2 M15','V2 M16','V2 M17','V2 M18','V2 M19','V2 M20','V2 M21','V2 M22','V2 M23','V2 M24','V2 M25','V2 M26','V2 M27','V2 M28','V2 M29','V2 M30'}
            assert value['name']=='Azums' and value['environment']=='local' and value['mainnet_enabled'] is False
            break
        except (OSError,AssertionError):
            if time.monotonic()>deadline:raise AssertionError('M07 API unavailable')
            time.sleep(1)
    a=signup('northstar')
    def mfa_replay():
        c=Client();c.call('/v1/auth/login',{'email':a['email'],'password':a['password']})
        c.call('/v1/auth/mfa/verify',{'code':a['last_code']},expected=401)
        recovery=a['recovery'].pop(0);c.call('/v1/auth/mfa/verify',{'recovery_code':recovery});a['client']=c;SECRETS.append(c.cookie())
        other=Client();other.call('/v1/auth/login',{'email':a['email'],'password':a['password']})
        other.call('/v1/auth/mfa/verify',{'recovery_code':recovery},expected=401)
    check('email verification, MFA gates, session rotation, OTP and recovery-code replay rejection',mfa_replay)
    b=signup('harbor')
    org_a=a['client'].call('/v1/organizations',{'name':'Northstar Payments '+SUFFIX},expected=201)['organization']['id']
    org_b=b['client'].call('/v1/organizations',{'name':'Harbor Finance '+SUFFIX},expected=201)['organization']['id']
    prefix=lambda org:'/v1/organizations/'+org
    def isolation():
        for client,foreign in [(a['client'],org_b),(b['client'],org_a)]:
            for suffix in ['', '/members','/keys','/audit','/sandbox/jobs']:
                client.call(prefix(foreign)+suffix,expected=404)
            client.call(prefix(foreign)+'/keys',{'name':'not allowed','scopes':['organization:read'],'environment':'sandbox','expires_in_seconds':60},expected=404)
            assert all(o['id']!=foreign for o in client.call('/v1/organizations')['organizations'])
    check('two organizations cannot read or mutate each otherâ€™s IAM data or job lists',isolation)
    def job_isolation():
        shared='same-key-'+SUFFIX
        one=job(a['client'],org_a,shared);two=job(b['client'],org_b,shared)
        assert one['id']!=two['id'] and one['organization_id']==org_a and two['organization_id']==org_b
        assert job(a['client'],org_a,shared)['id']==one['id']
        a['client'].call(prefix(org_a)+'/sandbox/jobs/'+two['id'],expected=404)
        b['client'].call(prefix(org_b)+'/sandbox/jobs/'+one['id'],expected=404)
        bootstrap=(ROOT/'.local/secrets/sandbox_token').read_text().strip()
        Client(bootstrap).call('/v1/sandbox/jobs/'+one['id'],expected=404)
        Client(bootstrap).call(prefix(org_a),expected=401)
        a['client'].call(prefix(org_a)+'/sandbox/jobs',{'network':'solana','asset':'USDT','scenario':'crash_once'},expected=403,headers={'Idempotency-Key':str(uuid.uuid4())})
        a['job_id']=one['id'];b['job_id']=two['id']
    check('tenant jobs and idempotency are isolated; operator bootstrap cannot access tenant data',job_isolation)
    accounts={'owner':a}
    for role in ['admin','developer','operator','finance','approver','auditor']:
        member=signup(role);accounts[role]=member
        a['client'].call(prefix(org_a)+'/invitations',{'email':member['email'],'role':role},expected=201)
        token=mailbox(member['email'])['token']
        b['client'].call('/v1/invitations/accept',{'token':token},expected=404)
        member['client'].call('/v1/invitations/accept',{'token':token})
        member['client'].call('/v1/invitations/accept',{'token':token},expected=404)
    check('six role-specific invitations require the verified recipient and are single use',lambda:None)
    def roles():
        for role,account in accounts.items():
            c=account['client'];c.call(prefix(org_a));c.call(prefix(org_a)+'/members');c.call(prefix(org_a)+'/sandbox/jobs')
            c.call(prefix(org_a)+'/audit',expected=200 if role in ['owner','admin','finance','auditor'] else 403)
            c.call(prefix(org_a)+'/keys',expected=200 if role in ['owner','admin','developer'] else 403)
            c.call(prefix(org_a)+'/keys',{'name':'Role fixture '+role,'scopes':['organization:read'],'environment':'sandbox','expires_in_seconds':60},expected=201 if role in ['owner','admin','developer'] else 403)
            c.call(prefix(org_a)+'/sandbox/jobs',{'network':'base','asset':'USDC','scenario':'success'},expected=202 if role in ['owner','admin','developer','operator'] else 403,headers={'Idempotency-Key':str(uuid.uuid4())})
        accounts['developer']['client'].call(prefix(org_a)+'/members/'+accounts['developer']['user_id'],{'role':'admin','active':True},method='PATCH',expected=403)
        accounts['admin']['client'].call(prefix(org_a)+'/members/'+accounts['developer']['user_id'],{'role':'admin','active':True},method='PATCH',expected=403)
        a['client'].call(prefix(org_a)+'/members/'+a['user_id'],{'role':'developer','active':False},method='PATCH',expected=409)
    check('all seven roles enforce positive and negative access rules; owner and admin escalation guarded',roles)
    def key_lifecycle():
        issued=key(a['client'],org_a,['organization:read']);a['key']=issued
        service=Client(issued['secret']);service.call(prefix(org_a));service.call(prefix(org_a)+'/sandbox/jobs',expected=403)
        service.call(prefix(org_b),expected=404)
        service.call(prefix(org_a),expected=403,headers={'X-Azums-Environment':'production'})
        a['client'].call(prefix(org_a)+'/keys',{'name':'Bad production credential','scopes':['organization:read'],'environment':'production','expires_in_seconds':60},expected=403)
        a['client'].call(prefix(org_a)+'/keys',{'name':'Escalated credential','scopes':['keys:write'],'environment':'sandbox','expires_in_seconds':60},expected=403)
        b['client'].call(prefix(org_b)+'/keys/'+issued['id']+'/rotate',{},expected=404)
        accounts['developer']['client'].call(prefix(org_a)+'/keys/'+issued['id']+'/rotate',{},expected=404)
        listing=a['client'].call(prefix(org_a)+'/keys');assert issued['secret'] not in json.dumps(listing)
        assert all(k['id']!=issued['id'] for k in accounts['developer']['client'].call(prefix(org_a)+'/keys')['keys'])
        rotated=a['client'].call(prefix(org_a)+'/keys/'+issued['id']+'/rotate',{},expected=201);SECRETS.append(rotated['secret'])
        service.call(prefix(org_a),expected=401);replacement=Client(rotated['secret']);replacement.call(prefix(org_a))
        a['client'].call(prefix(org_a)+'/keys/'+rotated['id'],{},method='DELETE');replacement.call(prefix(org_a),expected=401)
        expired=key(a['client'],org_a,['organization:read']);sql(f"UPDATE iam_api_keys SET expires_at=now()-interval '1 second' WHERE id='{uuid.UUID(expired['id'])}'")
        Client(expired['secret']).call(prefix(org_a),expected=401)
    check('scopes, ownership, shown-once secrets, production denial, rotation, revocation and expiry',key_lifecycle)
    def demotion():
        member=accounts['developer'];issued=key(member['client'],org_a);service=Client(issued['secret'])
        job(service,org_a)
        a['client'].call(prefix(org_a)+'/members/'+member['user_id'],{'role':'finance','active':True},method='PATCH')
        service.call(prefix(org_a)+'/sandbox/jobs',{'network':'solana','asset':'USDT','scenario':'success'},expected=403,headers={'Idempotency-Key':str(uuid.uuid4())})
        member['client'].call(prefix(org_a)+'/keys',expected=403)
        a['client'].call(prefix(org_a)+'/members/'+member['user_id'],{'role':'developer','active':False},method='PATCH')
        service.call(prefix(org_a),expected=401);member['client'].call(prefix(org_a),expected=404)
        a['client'].call(prefix(org_a)+'/members/'+member['user_id'],{'role':'developer','active':True},method='PATCH')
    check('role demotion and disabled membership immediately affect sessions and existing API keys',demotion)
    def sessions():
        old=b['client'].cookie();b['client'].call('/v1/auth/logout',{})
        Client().call('/v1/auth/me',expected=401,headers={'Cookie':'azums_session='+old})
        relogin(b)
        token=b['client'].cookie()
        sql(f"UPDATE iam_sessions SET expires_at=now()-interval '1 second' WHERE token_hash='{hashlib.sha256(token.encode()).hexdigest()}'")
        b['client'].call('/v1/auth/me',expected=401);relogin(b)
        a['client'].call(prefix(org_a)+'/invitations',{'email':'csrf-'+SUFFIX+'@example.test','role':'developer'},expected=403,headers={'Origin':'https://attacker.invalid'})
        a['client'].call(prefix(org_a)+'/invitations',{'email':'csrf-'+SUFFIX+'@example.test','role':'developer'},expected=403,headers={'X-Azums-CSRF':''})
        Client().call('/v1/auth/me',expected=401,headers={'Cookie':'azums_session='+'f'*64})
    check('logout, session expiry, forged cookies and cross-origin/CSRF attempts are rejected',sessions)
    def expired_challenges():
        c=Client();address='expiry-'+SUFFIX+'@example.test';password='Expiry-'+uuid.uuid4().hex;SECRETS.append(password)
        registered=c.call('/v1/auth/register',{'email':address,'password':password,'display_name':'Expiry Builder'},expected=201)
        user=str(uuid.UUID(registered['user_id']));token=mailbox(address)['token']
        sql(f"UPDATE iam_email_challenges SET expires_at=now()-interval '1 second' WHERE user_id='{user}'")
        c.call('/v1/auth/verify-email',{'token':token},expected=400)
        c.call('/v1/auth/resend-verification',{});c.call('/v1/auth/verify-email',{'token':mailbox(address)['token']})
        setup=c.call('/v1/auth/mfa/enroll',{})
        sql(f"UPDATE iam_users SET mfa_pending_until=now()-interval '1 second' WHERE id='{user}'")
        c.call('/v1/auth/mfa/confirm',{'code':otp(setup['secret'])},expected=400)
        setup=c.call('/v1/auth/mfa/enroll',{});c.call('/v1/auth/mfa/confirm',{'code':otp(setup['secret'])})
        invite=a['client'].call(prefix(org_a)+'/invitations',{'email':address,'role':'developer'},expected=201)
        token=mailbox(address)['token'];invitation=str(uuid.UUID(invite['invitation_id']))
        sql(f"UPDATE iam_invitations SET expires_at=now()-interval '1 second' WHERE id='{invitation}'")
        c.call('/v1/invitations/accept',{'token':token},expected=404)
    check('expired verification, MFA enrollment and invitation challenges cannot grant access',expired_challenges)
    def suspension():
        try:
            sql(f"UPDATE organizations SET status='suspended' WHERE id='{uuid.UUID(org_a)}'")
            a['client'].call(prefix(org_a)+'/sandbox/jobs')
            a['client'].call(prefix(org_a)+'/sandbox/jobs',{'network':'solana','asset':'USDC','scenario':'success'},expected=403,headers={'Idempotency-Key':str(uuid.uuid4())})
            a['client'].call(prefix(org_a)+'/sandbox/jobs/'+a['job_id'])
        finally:sql(f"UPDATE organizations SET status='active' WHERE id='{uuid.UUID(org_a)}'")
    check('organization suspension blocks new jobs while preserving existing records',suspension)
    def throttling():
        email='rate-'+SUFFIX+'@example.test'
        for _ in range(5):Client().call('/v1/auth/login',{'email':email,'password':'Not an account password'},expected=401)
        Client().call('/v1/auth/login',{'email':email,'password':'Not an account password'},expected=429)
        issued=key(a['client'],org_a,['organization:read'])
        if time.time()%60>55:time.sleep(60-time.time()%60+.2)
        def call(_):
            client=Client(issued['secret'])
            try:client.call(prefix(org_a));return 200
            except AssertionError as e:
                if ': 429, expected 200' in str(e):return 429
                raise
        with ThreadPoolExecutor(max_workers=8) as pool:statuses=list(pool.map(call,range(61)))
        assert statuses.count(200)==60 and statuses.count(429)==1
    check('persistent login and concurrent API-key quotas are enforced atomically',throttling)
    def audit_and_storage():
        events=a['client'].call(prefix(org_a)+'/audit')['events']
        assert {'organization.created','invitation.created','invitation.accepted','membership.changed','api_key.issued','api_key.rotated','api_key.revoked'}<=set(e['action'] for e in events)
        assert sql(f"UPDATE iam_audit SET action='tampered' WHERE organization_id='{uuid.UUID(org_a)}'",ok=False).returncode!=0
        assert sql(f"DELETE FROM iam_audit WHERE organization_id='{uuid.UUID(org_a)}'",ok=False).returncode!=0
        assert sql(f"UPDATE organizations SET production_enabled=true WHERE id='{uuid.UUID(org_a)}'",ok=False).returncode!=0
        a['client'].call(prefix(org_a)+'/production/activate',{},expected=403)
        dump=sql("SELECT row_to_json(u)::text FROM iam_users u UNION ALL SELECT row_to_json(k)::text FROM iam_api_keys k UNION ALL SELECT row_to_json(m)::text FROM iam_mail_outbox m UNION ALL SELECT row_to_json(s)::text FROM iam_sessions s UNION ALL SELECT row_to_json(r)::text FROM iam_recovery_codes r").stdout
        assert all(value not in dump for value in SECRETS if value)
        logs=docker('logs','--no-color','--no-log-prefix','api','worker').stdout
        assert all(value not in logs for value in SECRETS if value)
    check('audit events are attributable and append-only; production is database-blocked; stored secrets are hashed/encrypted and absent from logs',audit_and_storage)
    fixtures={}
    for label,account in [('owner_a',a),('owner_b',b),('auditor',accounts['auditor']),('developer',accounts['developer'])]:
        fixtures[label]={k:v for k,v in account.items() if k not in ['client','key']}
    fixtures['org_a']=org_a;fixtures['org_b']=org_b
    local=ROOT/'.local/m07-fixtures.json';local.write_text(json.dumps(fixtures,indent=2));local.chmod(0o600)
    out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/m07')).resolve()
    assert out.is_relative_to(ROOT),'evidence must remain inside workspace'
    out.mkdir(parents=True,exist_ok=True)
    report={'milestone':'M07','checked_at_utc':datetime.now(timezone.utc).isoformat(),'scope':'local PostgreSQL-backed identity and tenancy','delivery_mode':'local_fixture','mainnet_enabled':False,'checks':CHECKS,'fixture_secrets':'ignored .local directory; not included in this report','limitations':['Real SMTP delivery not configured','Future signer/billing/webhook resource isolation requires testing when those modules exist','Hosted CI, independent assessment and live activation remain open']}
    (out/'api-checks.json').write_text(json.dumps(report,indent=2)+'\n')
    print(f'M07 API: {len(CHECKS)} check groups PASS. Fixture credentials not printed.',flush=True)

if __name__=='__main__':main()
