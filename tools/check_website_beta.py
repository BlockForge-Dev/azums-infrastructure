"""Real local Rust/API/PostgreSQL/encrypted outbox/TLS SMTP test. No external mail."""
import asyncio,json,os,uuid,urllib.request,urllib.error

async def scenario(origin,sql,start,fixture,folder):
    key=str(uuid.uuid4())
    body={'businessName':'Website integration QA','workEmail':'applicant@example.test','website':'https://example.test','useCase':'Wallets','monthlyVolume':'Not sure yet','message':'A private local website delivery verification. No real applicant is involved.','consent':True,'companyFax':''}
    def request(body,key=key,headers=None):
        req=urllib.request.Request(origin+'/v1/public/beta-requests',data=json.dumps(body).encode(),headers=headers or {'Origin':origin,'Content-Type':'application/json','X-Azums-CSRF':'1','Idempotency-Key':key})
        try: response=urllib.request.urlopen(req,timeout=10)
        except urllib.error.HTTPError as error: response=error
        with response:return response.status,json.loads(response.read())
    # Rejections before admission must not consume identifiers or create messages.
    assert (await asyncio.to_thread(request,body,headers={'Origin':'https://wrong.example','Content-Type':'application/json','X-Azums-CSRF':'1','Idempotency-Key':key}))[0]==403
    assert (await asyncio.to_thread(request,body,headers={'Origin':origin,'Content-Type':'application/json','Idempotency-Key':key}))[0]==403
    left,right=await asyncio.gather(asyncio.to_thread(request,body),asyncio.to_thread(request,body))
    assert sorted([left[0],right[0]])==[200,202] and left[1]['id']==right[1]['id']
    receipt=left[1]['id'];uuid.UUID(receipt)
    assert (await asyncio.to_thread(request,{**body,'message':body['message']+' Changed intent.'}))[0]==409
    assert (await asyncio.to_thread(request,{**body,'consent':False},str(uuid.uuid4())))[0]==400
    assert await asyncio.to_thread(sql,'SELECT count(*) FROM website_beta_requests')=='1'
    assert await asyncio.to_thread(sql,"SELECT count(*) FROM iam_users")=='0'
    assert await asyncio.to_thread(sql,"SELECT count(*) FROM commercial_checkouts")=='0'
    # The database contains ciphertext; public input is not a plaintext mail queue.
    cipher=await asyncio.to_thread(sql,"SELECT encode(payload_cipher,'hex') FROM website_beta_requests")
    assert body['workEmail'].encode().hex() not in cipher and body['message'].encode().hex() not in cipher
    workers=[start('website-mailer-one','mail-worker'),start('website-mailer-two','mail-worker')]
    async def state(id,expected,table="website_beta_requests"):
        for _ in range(160):
            assert all(p.poll() is None for p in workers),'website worker stopped'
            value=await asyncio.to_thread(sql,f"SELECT state FROM {table} WHERE id='{uuid.UUID(id)}'")
            if value==expected:return
            await asyncio.sleep(.2)
        raise AssertionError('Website outbox did not reach '+expected)
    await state(receipt,'accepted')
    await state(receipt,'accepted','website_beta_confirmations')
    assert len(fixture.messages)==2
    mail=next(m for m in fixture.messages if m['recipient']=='support@getazums.com')
    confirmation=next(m for m in fixture.messages if m['recipient']=='applicant@example.test')
    assert confirmation['reply_to']=='support@getazums.com' and confirmation['tls']
    assert body['businessName'] in confirmation['body'] and receipt in confirmation['body']
    assert body['message'] not in confirmation['body']
    assert confirmation['id']==f'<azums.beta.confirmation.{receipt}@getazums.com>'
    assert mail['recipient']=='support@getazums.com' and mail['reply_to']=='applicant@example.test' and mail['tls']
    assert body['message'] in mail['body'] and receipt in mail['body']
    assert mail['id']==f'<azums.beta.{receipt}@getazums.com>'
    applicant=next(m for m in fixture.messages if m['recipient']=='applicant@example.test')
    assert applicant['reply_to']=='support@getazums.com' and applicant['tls']
    assert body['businessName'] in applicant['body'] and receipt in applicant['body']
    assert body['message'] not in applicant['body']
    assert applicant['id']==f'<azums.beta.confirmation.{receipt}@getazums.com>'
    assert (await asyncio.to_thread(request,body))[0]==200
    await asyncio.sleep(3)
    assert len(fixture.messages)==2,'Retry sent a duplicate notification'
    # Reset only this disposable database's counters; the previous checks can span
    # a wall-clock minute during slow Windows startup.
    await asyncio.to_thread(sql,'DELETE FROM iam_rate_limits')
    codes=[(await asyncio.to_thread(request,body))[0] for _ in range(6)]
    assert codes==[200]*5+[429],codes
    # Consume no real provider request: lose the isolated SMTP final ACK.
    await asyncio.to_thread(sql,'DELETE FROM iam_rate_limits')
    fixture.drop_ack=True
    code,second=await asyncio.to_thread(request,{**body,'businessName':'Uncertain delivery QA'},str(uuid.uuid4()))
    assert code==202
    # The fixture drops exactly one final ACK. The other independent email must succeed.
    for _ in range(160):
        outcomes=await asyncio.to_thread(sql,f"SELECT string_agg(state,',' ORDER BY state) FROM (SELECT state FROM website_beta_requests WHERE id='{uuid.UUID(second['id'])}' UNION ALL SELECT state FROM website_beta_confirmations WHERE id='{uuid.UUID(second['id'])}') deliveries")
        if outcomes=='accepted,unknown':break
        await asyncio.sleep(.2)
    assert outcomes=='accepted,unknown',outcomes
    await asyncio.sleep(4)
    assert len(fixture.messages)==4,'Uncertain SMTP result was retried'
    attempts=await asyncio.to_thread(sql,f"SELECT attempts FROM website_beta_requests WHERE id='{uuid.UUID(second['id'])}'")
    assert attempts=='1'
    return {'status':'PASS','scope':'ISOLATED_REAL_RUST_HTTP_POSTGRES_TLS_SMTP_WEBSITE_FLOW','checks':['wrong Origin and missing CSRF rejected','concurrent original requests create one encrypted record and one receipt','changed intent conflicts','privacy consent enforced','no account or commercial payment created','owned fixed inbox and verified Reply-To','genuine TLS SMTP fixture receives all original form fields','concurrent workers deliver support and applicant emails independently once','applicant name and original reference included without echoing message','accepted replay does not send again','one lost final SMTP acknowledgement remains unknown while the independent email succeeds without duplicate resend'],'smtp_fixture_messages':len(fixture.messages),'real_provider_messages':0,'live_database_touched':False}

if __name__=='__main__':
    from check_hosted_mail import main
    asyncio.run(main(website=True),loop_factory=asyncio.SelectorEventLoop if os.name=='nt' else None)
