"""Read-only native-stamp relay; default inert. No creation or policy endpoint.

Only one exact whoami request can be consumed. No API/provider credential is
created. The temporary RSA key decrypts a scope-bound authorization capsule;
it is unrelated to Turnkey or customer wallet key material.
"""
import argparse,base64,datetime,hashlib,http.client,json,os,pathlib,re,secrets,ssl,sys,time,uuid
ROOT=pathlib.Path(__file__).resolve().parents[4]
HERE=pathlib.Path(__file__).resolve().parent
BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local'
sys.path.insert(0,str(ROOT/'tools'))
from rsg02_encrypted_backup import dpapi
from rsg01_baseline import protect_private
PARENT='60d45888-5f74-48f4-bfcf-104c6ff09050'
ROOT_USER='97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
BODY=json.dumps({'organizationId':PARENT},separators=(',',':'))

def b64(raw):return base64.urlsafe_b64encode(raw).rstrip(b'=').decode()
def unb64(value):
    assert isinstance(value,str) and re.fullmatch(r'[A-Za-z0-9_-]+',value)
    return base64.b64decode(value+'='*(-len(value)%4),altchars=b'-_',validate=True)
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def save(path,value):
    with path.open('x',encoding='utf-8') as f:json.dump(value,f,indent=2);f.flush();os.fsync(f.fileno())

def make_source(folder,review,filename):
    import subprocess
    producer=r"""import fs from 'node:fs';import{pathToFileURL}from'node:url';import{createRequire}from'node:module';const require=createRequire(import.meta.url);const folder=process.argv[1];const acorn=require(process.argv[2]);const review=JSON.parse(process.argv[3]);const{installDetachedWhoami}=await import(pathToFileURL(folder+'/detached_whoami.mjs'));const original='('+installDetachedWhoami.toString()+')('+JSON.stringify(review)+')';const normalized=v=>Array.isArray(v)?v.map(normalized):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).filter(([k])=>!['start','end','loc','raw'].includes(k)).map(([k,x])=>[k,normalized(x)])):v;const ast=s=>JSON.stringify(normalized(acorn.parse(s,{ecmaVersion:'latest'})));const compact=[...acorn.tokenizer(original,{ecmaVersion:'latest'})].filter(t=>t.type.label!=='eof').map(t=>original.slice(t.start,t.end)).join(' ');if(ast(original)!==ast(compact)||compact.includes('\n'))throw Error('Native expression changed');fs.writeFileSync(folder+'/'+process.argv[4],compact,{flag:'wx'});"""
    assert filename=='prepared-source.js'
    p=subprocess.run(['node','--input-type=module','-e',producer,str(folder),str(ROOT/'.local/frontend-audit/bun-cache/acorn@8.18.0@@@1/dist/acorn.js'),json.dumps(review),filename],capture_output=True,timeout=20)
    assert p.returncode==0,'AST-equivalent source preparation failed; no browser action'

def decrypt_capsule(capsule,review,key,epoch):
    from cryptography.hazmat.primitives.asymmetric import padding
    from cryptography.hazmat.primitives import hashes
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM
    assert set(capsule)=={'version','nonce','key','iv','data'}
    assert capsule['version']==1 and capsule['nonce']==review['nonce']
    assert review['issued_epoch']<=epoch<review['expires_epoch'] and 0<review['expires_epoch']-review['issued_epoch']<=300
    assert len(json.dumps(capsule))<=16384
    aes=key.decrypt(unb64(capsule['key']),padding.OAEP(mgf=padding.MGF1(hashes.SHA256()),algorithm=hashes.SHA256(),label=None))
    iv=unb64(capsule['iv']);assert len(aes)==32 and len(iv)==12
    value=json.loads(AESGCM(aes).decrypt(iv,unb64(capsule['data']),('AZUMS-READ-ONLY-WHOAMI:'+review['nonce']).encode()))
    assert set(value)=={'nonce','body','stamp'} and value['nonce']==review['nonce'] and value['body']==BODY
    stamp=value['stamp'];assert set(stamp)=={'credentialId','authenticatorData','clientDataJson','signature'}
    assert stamp['credentialId'] in review['credentials']
    auth=unb64(stamp['authenticatorData']);assert len(auth)>=37 and len(auth)<=1024 and auth[:32]==hashlib.sha256(b'turnkey.com').digest() and auth[32]&5==5
    client=json.loads(unb64(stamp['clientDataJson']))
    expected=b64(hashlib.sha256(BODY.encode()).hexdigest().encode())
    assert client['type']=='webauthn.get' and client['origin']=='https://app.turnkey.com' and client['challenge']==expected
    assert client.get('crossOrigin',False) is False and client.get('topOrigin','https://app.turnkey.com')=='https://app.turnkey.com'
    signature=unb64(stamp['signature']);assert 8<=len(signature)<=1024
    return json.dumps(stamp,separators=(',',':'))

def prepare():
    from cryptography.hazmat.primitives.asymmetric import rsa
    from cryptography.hazmat.primitives.serialization import Encoding,PrivateFormat,NoEncryption
    folder=BASE/('detached-readproof-'+uuid.uuid4().hex[:10]);folder.mkdir();protect_private(folder)
    roots=json.loads((ROOT/'.local/launch/provider-acceptance-private/turnkey-root-public-credentials.json').read_text())
    assert roots['organization_id']==PARENT and roots['root_user_id']==ROOT_USER and len(roots['credential_ids'])==1
    key=rsa.generate_private_key(public_exponent=65537,key_size=2048)
    private=key.private_bytes(Encoding.DER,PrivateFormat.PKCS8,NoEncryption())
    (folder/'temporary-decryption-key.dpapi').write_bytes(dpapi(private,True))
    n=key.public_key().public_numbers()
    public={'kty':'RSA','alg':'RSA-OAEP-256','ext':True,'key_ops':['encrypt'],'n':b64(n.n.to_bytes(256,'big')),'e':b64(n.e.to_bytes(3,'big'))}
    template={'parent':PARENT,'credentials':roots['credential_ids'],'nonce':uuid.uuid4().hex,'public_key':public,'activation_pending':True}
    save(folder/'review-template.private.json',template)
    for name in ['detached_whoami.mjs','detached_whoami.test.mjs','detached_transport.py','test_detached_transport.py']:(folder/name).write_bytes((HERE/name).read_bytes())
    make_source(folder,template,'prepared-source.js')
    save(folder/'scope.json',{'status':'PREPARED_READ_ONLY_ENCRYPTED_NATIVE_HANDOFF','maximum_lifetime_seconds':300,'native_origin':'https://app.turnkey.com',
         'endpoint':'https://api.turnkey.com/public/v1/query/whoami','maximum_provider_queries':1,'browser_network_requests':0,
         'native_private_key_exported':False,'encrypted_one_query_authorization_exported':True,'provider_credentials_created':False,
         'wallet_creation':False,'policies_changed':False,'database_writes':False,'funds':False,
         'module_sha256':sha(folder/'detached_whoami.mjs'),'controller_sha256':sha(folder/'detached_transport.py'),
         'prepared_source_sha256':sha(folder/'prepared-source.js'),'prepared_without_timer':True,'semantic_ast_equal':True,
         'expected_incremental_cost_usd':0,'cost_independently_metered':False})
    (BASE/'current-detached-readproof.json').write_text(json.dumps({'folder':folder.relative_to(ROOT).as_posix(),'scope_sha256':sha(folder/'scope.json')},indent=2))
    print(json.dumps({'status':'PREPARED_READ_ONLY_ENCRYPTED_NATIVE_HANDOFF','folder':folder.relative_to(ROOT).as_posix(),'provider_calls':0}))

def activate(folder,decision_reference):
    folder=folder.resolve();assert folder.is_relative_to(BASE) and folder.name.startswith('detached-readproof-')
    assert isinstance(decision_reference,str) and 1<=len(decision_reference)<=1024
    scope=json.loads((folder/'scope.json').read_text())
    assert scope['controller_sha256']==sha(HERE/'detached_transport.py')
    assert scope['module_sha256']==sha(folder/'detached_whoami.mjs')==sha(HERE/'detached_whoami.mjs')
    assert not (folder/'active-review.private.json').exists(),'Never renew an existing proof'
    assert (folder/'installed-once.json').is_file(),'Install the unarmed card before starting any scope'
    ready=json.loads((folder/'card-ready.json').read_text());template=json.loads((folder/'review-template.private.json').read_text())
    assert ready['status']=='PREPARED_NO_TIMER_OR_NATIVE_REQUEST' and ready['nonce']==template['nonce']
    assert 0<=time.time()-ready['observed_epoch']<=30,'Refresh the visible prepared-card proof before starting the short scope'
    review=json.loads((folder/'review-template.private.json').read_text())
    issued=int(time.time());review.update(issued_epoch=issued,expires_epoch=issued+300,
        founder_decision_sha256=hashlib.sha256(decision_reference.encode()).hexdigest())
    save(folder/'active-review.private.json',review)
    save(folder/'decision.json',{'actual_user_response_reference':decision_reference,'issued_epoch':issued,'expires_epoch':issued+300,'wallet_creation':False})
    detail={k:review[k] for k in ('nonce','issued_epoch','expires_epoch','founder_decision_sha256')}
    expression="document.getElementById('azums-detached-whoami').dispatchEvent(new CustomEvent('azums-arm-detached-whoami',{detail:"+json.dumps(detail,separators=(',',':'))+"}))"
    with (folder/'active-source.js').open('x',encoding='utf-8') as f:f.write(expression)
    save(folder/'active-scope.json',{'status':'ACTIVE_EXACT_READ_ONLY_ENCRYPTED_PROOF','source_sha256':sha(folder/'active-source.js'),
        'scope_sha256':sha(folder/'scope.json'),'issued_epoch':issued,'expires_epoch':issued+300,
        'maximum_queries':1,'browser_network_requests':0,'wallet_creation':False,'semantic_ast_equal':True})
    print(json.dumps({'status':'ACTIVE_EXACT_READ_ONLY_ENCRYPTED_PROOF','expires_epoch':issued+300,'provider_requests':0}))

def consume(folder):
    from cryptography.hazmat.primitives.serialization import load_der_private_key
    folder=folder.resolve();assert folder.is_relative_to(BASE) and folder.name.startswith('detached-readproof-')
    assert not (folder/'dispatch-once.json').exists(),'Original read-only query is already consumed; no retry'
    assert sha(HERE/'detached_transport.py')==json.loads((folder/'scope.json').read_text())['controller_sha256']
    review=json.loads((folder/'active-review.private.json').read_text())
    raw=(folder/'capsule.json').read_bytes();assert len(raw)<=16384
    keypath=folder/'temporary-decryption-key.dpapi'
    key=load_der_private_key(dpapi(keypath.read_bytes(),False),password=None)
    stamp=decrypt_capsule(json.loads(raw),review,key,int(time.time()))
    save(folder/'dispatch-once.json',{'query':'whoami','capsule_sha256':hashlib.sha256(raw).hexdigest(),'request_sha256':hashlib.sha256(BODY.encode()).hexdigest(),'reserved_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'retries':0,'wallet_creation':False})
    result={'status':'READ_ONLY_RESULT_UNCERTAIN_NO_RETRY','provider_queries':1,'wallet_creation':False,'database_writes':False,'funds':False}
    remaining=review['expires_epoch']-time.time();assert remaining>0
    connection=http.client.HTTPSConnection('api.turnkey.com',timeout=min(12,remaining),context=ssl.create_default_context())
    try:
        connection.request('POST','/public/v1/query/whoami',body=BODY.encode(),headers={'Content-Type':'application/json','X-Stamp-Webauthn':stamp,'User-Agent':'Azums-scoped-native-read-proof/1'})
        response=connection.getresponse();data=response.read(32769);assert len(data)<=32768
        result['http_status']=response.status;result['response_sha256']=hashlib.sha256(data).hexdigest();result['provider_date']=response.getheader('Date')
        value=json.loads(data)
        if response.status==200:
            assert value.get('organizationId')==PARENT and value.get('userId')==ROOT_USER
            result.update(status='PASS_NATIVE_ORIGIN_AND_SERVER_TRANSPORT',root_identity_verified=True,native_origin='https://app.turnkey.com',browser_security_bypassed=False)
        else:
            message=str(value.get('message',''))[:700]
            message=re.sub(r'[a-fA-F0-9]{8}-[a-fA-F0-9-]{27,}','[id]',message)
            message=re.sub(r'[A-Za-z0-9_-]{35,}','[redacted]',message)
            code=value.get('code');code=code if isinstance(code,int) and not isinstance(code,bool) else None
            result.update(status='PROVIDER_REJECTED_READ_ONLY_STAMP',provider_error_code=code,provider_error_message=message)
    finally:
        connection.close()
        keypath.unlink()  # Only the temporary local envelope key created here.
        result['temporary_decryption_key_removed']=True
        result['observed_utc']=datetime.datetime.now(datetime.timezone.utc).isoformat()
        save(folder/'result.json',result);print(json.dumps(result),flush=True)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('action',nargs='?',default='scope',choices=['scope','prepare','activate','consume']);p.add_argument('folder',nargs='?',type=pathlib.Path);p.add_argument('--decision-reference');a=p.parse_args()
    if a.action=='prepare':prepare()
    elif a.action=='activate':assert a.folder and a.decision_reference;activate(a.folder,a.decision_reference)
    elif a.action=='consume':assert a.folder;consume(a.folder)
    else:print(json.dumps({'status':'INERT_READ_ONLY_DETACHED_NATIVE_TRANSPORT','provider_requests':0,'wallet_creation':False}))
