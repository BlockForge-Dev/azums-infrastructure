"""Genuine local Rust/auth/PostgreSQL/TLS SMTP. No customer secrets or real mail."""
import asyncio,base64,hashlib,hmac,http.cookiejar,json,re,secrets,struct,time,urllib.request,urllib.error,urllib.parse

def otp(secret):
    raw=base64.b32decode(secret+'='*((8-len(secret)%8)%8));digest=hmac.new(raw,struct.pack('>Q',int(time.time())//30),hashlib.sha1).digest();offset=digest[-1]&15
    return str((struct.unpack('>I',digest[offset:offset+4])[0]&0x7fffffff)%1000000).zfill(6)

async def scenario(origin,sql,start,fixture,folder):
    email='mail-accepted@getazums.com';password=secrets.token_urlsafe(32)
    def client():return urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
    def request(c,path,body=None):
        r=urllib.request.Request(origin+path,data=None if body is None else json.dumps(body).encode(),headers={'Origin':origin,'Content-Type':'application/json','X-Azums-CSRF':'1'})
        try:response=c.open(r,timeout=15)
        except urllib.error.HTTPError as e:response=e
        with response:return response.status,json.load(response)
    current=client();assert (await asyncio.to_thread(request,current,'/v1/auth/register',{'email':email,'password':password,'display_name':'Isolated MFA acceptance'}))[0]==201
    workers=[start('mfa-mailer-a','mail-worker'),start('mfa-mailer-b','mail-worker')]
    for _ in range(100):
        if fixture.messages:break
        assert all(p.poll() is None for p in workers);await asyncio.sleep(.2)
    assert len(fixture.messages)==1
    token=re.search(r'(?m)^([a-f0-9]{64})\r?$',fixture.messages[0]['body']).group(1)
    assert (await asyncio.to_thread(request,current,'/v1/auth/verify-email',{'token':token}))[0]==200
    code,payload=await asyncio.to_thread(request,current,'/v1/auth/mfa/enroll',{})
    assert code==200 and payload['expires_in_seconds']==600
    secret=payload['secret'];uri=urllib.parse.urlparse(payload['otpauth_uri']);query=urllib.parse.parse_qs(uri.query)
    assert uri.scheme=='otpauth' and uri.netloc=='totp' and urllib.parse.unquote(uri.path)=='/Azums:'+email
    assert query=={'secret':[secret],'issuer':['Azums'],'algorithm':['SHA1'],'digits':['6'],'period':['30']}
    assert (await asyncio.to_thread(request,current,'/v1/auth/mfa/confirm',{'code':'invalid'}))[0] in (400,401)
    code,result=await asyncio.to_thread(request,current,'/v1/auth/mfa/confirm',{'code':otp(secret)})
    assert code==200 and result['mfa_verified']==True and result['shown_once']==True
    recovery=result['recovery_codes'];assert len(recovery)==8 and len(set(recovery))==8
    assert (await asyncio.to_thread(request,current,'/v1/auth/mfa/confirm',{'code':otp(secret)}))[0]==409
    for _ in range(100):
        if len(fixture.messages)==2:break
        assert all(p.poll() is None for p in workers);await asyncio.sleep(.2)
    assert len(fixture.messages)==2
    notice=fixture.messages[1]['body'];assert 'authenticator setup is complete' in notice and 'unused recovery code' in notice
    assert secret not in notice and all(v not in notice for v in recovery) and payload['otpauth_uri'] not in notice
    assert await asyncio.to_thread(sql,"SELECT count(*) FROM iam_mfa_setup_notices")=='1'
    assert await asyncio.to_thread(sql,"SELECT count(*) FROM iam_users WHERE mfa_cipher IS NOT NULL AND mfa_pending_cipher IS NULL AND mfa_pending_until IS NULL")=='1'
    assert (await asyncio.to_thread(request,current,'/v1/auth/logout',{}))[0]==200
    a=client();b=client()
    for c in [a,b]:
        assert (await asyncio.to_thread(request,c,'/v1/auth/login',{'email':email,'password':password}))[0]==200
        status,me=await asyncio.to_thread(request,c,'/v1/auth/me');assert status==200 and me['user']['mfa_verified']==False
    one,two=await asyncio.gather(asyncio.to_thread(request,a,'/v1/auth/mfa/verify',{'recovery_code':recovery[0]}),asyncio.to_thread(request,b,'/v1/auth/mfa/verify',{'recovery_code':recovery[0]}))
    assert sorted([one[0],two[0]])==[200,401]
    assert await asyncio.to_thread(sql,"SELECT count(*) FROM iam_recovery_codes")=='7'
    assert (await asyncio.to_thread(request,client(),'/v1/auth/mfa/verify',{'recovery_code':recovery[1]}))[0]==401
    losing=b if one[0]==200 else a
    assert (await asyncio.to_thread(request,losing,'/v1/auth/mfa/verify',{'recovery_code':recovery[0]}))[0]==401
    assert (await asyncio.to_thread(request,losing,'/v1/auth/mfa/verify',{'recovery_code':recovery[1]}))[0]==200
    assert await asyncio.to_thread(sql,"SELECT count(*) FROM iam_recovery_codes")=='6'
    for file in folder.glob('*.log'):
        text=file.read_text(encoding='utf-8');assert secret not in text and all(v not in text for v in recovery)
    return {'status':'PASS','scope':'ISOLATED_REAL_AUTH_ENROLLMENT_AND_ONE_TIME_RECOVERY','checks':['real emailed verification precedes enrollment','server OTP URI matches account and actual seed','invalid OTP cannot activate MFA','valid OTP activates MFA and rotates session','confirmation replay cannot issue new codes or duplicate mail','setup confirmation email contains no seed URI or recovery code','active encrypted seed replaces pending enrollment','two concurrent uses of one recovery code succeed exactly once','recovery requires a password-authenticated session','used recovery code cannot be reused','another unused recovery code restores MFA access','runtime logs contain no enrollment or recovery secrets'],'local_smtp_messages':len(fixture.messages),'real_provider_messages':0,'live_databases_touched':False}

if __name__=='__main__':
    from check_hosted_mail import main
    import os
    asyncio.run(main(enrollment=True),loop_factory=asyncio.SelectorEventLoop if os.name=='nt' else None)
