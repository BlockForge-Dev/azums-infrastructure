"""Local parent-device envelope preparation and one-shot in-memory relay.

No HTTP, SSH, database or browser client exists here. A reviewed caller supplies
submit_once(scope_id, exact_envelope_bytes); that callback must not log stdin or
retry an uncertain result. The Rust operator retains financial dispatch fencing.
"""
from __future__ import annotations
import argparse, base64, ctypes, hashlib, json, os, re, secrets, subprocess, time, uuid
from ctypes import wintypes
from pathlib import Path
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec, padding, rsa
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
BASE = ROOT / '.local/rsg02/browser-wallet-native'
PARENT = '60d45888-5f74-48f4-bfcf-104c6ff09050'
PARENT_ROOT = '97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
ORIGIN = 'https://app.turnkey.com'
PURPOSE = 'AZUMS_BROWSER_ONEOFF_NATIVE_CAPSULE_V1'
SCOPE_KEYS = {'scope_id','enrollment_id','body','root_credential_sha256','browser_public_key','issued_epoch','expires_epoch','request_sha256','new_provider_permission','financial_authority'}
CONFIG_KEYS = {'version','purpose','scope','nonce','root_credential_ids','envelope_public_jwk','envelope_public_key_sha256'}

def require(ok, message):
    if not ok: raise ValueError(message)

def canonical(value): return json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=False)
def digest(value): return hashlib.sha256(value.encode() if isinstance(value,str) else value).hexdigest()
def b64(value): return base64.urlsafe_b64encode(value).decode().rstrip('=')
def unb64(value, limit):
    require(isinstance(value,str) and len(value)<=limit*2 and re.fullmatch(r'[A-Za-z0-9_-]+',value),'bounded canonical encoding required')
    raw=base64.b64decode(value+'='*(-len(value)%4),altchars=b'-_',validate=True)
    require(0<len(raw)<=limit and b64(raw)==value,'invalid encoded field length or form')
    return raw

def exact(value, keys): require(type(value) is dict and set(value)==keys,'unexpected envelope fields')
def pairs_unique(pairs):
    result={}
    for key,value in pairs:
        require(key not in result,'duplicate JSON key rejected');result[key]=value
    return result
def loads(raw): return json.loads(raw,object_pairs_hook=pairs_unique)
def identifier(value):
    require(isinstance(value,str) and str(uuid.UUID(value))==value and uuid.UUID(value).int!=0,'canonical nonzero UUID required')

def parameters(enrollment, public):
    identifier(enrollment)
    require(isinstance(public,str) and re.fullmatch(r'04[a-f0-9]{128}',public),'canonical customer P256 key required')
    key=ec.EllipticCurvePublicKey.from_encoded_point(ec.SECP256R1(),bytes.fromhex(public))
    compressed=key.public_bytes(serialization.Encoding.X962,serialization.PublicFormat.CompressedPoint).hex()
    return {'subOrganizationName':'Azums browser '+enrollment,'rootQuorumThreshold':1,
      'rootUsers':[{'userName':'Customer wallet owner','apiKeys':[{'apiKeyName':'Customer browser key','publicKey':compressed,'curveType':'API_KEY_CURVE_P256'}],'authenticators':[],'oauthProviders':[]}],
      'disableEmailRecovery':True,'disableEmailAuth':True,'disableSmsAuth':True,'disableOtpEmailAuth':True,
      'wallet':{'walletName':'Customer wallets','accounts':[
        {'curve':'CURVE_ED25519','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/501'/0'/0'",'addressFormat':'ADDRESS_FORMAT_SOLANA'},
        {'curve':'CURVE_SECP256K1','pathFormat':'PATH_FORMAT_BIP32','path':"m/44'/60'/0'/0/0",'addressFormat':'ADDRESS_FORMAT_ETHEREUM'}]}}

def checked_scope(scope, epoch):
    exact(scope,SCOPE_KEYS);identifier(scope['scope_id']);identifier(scope['enrollment_id'])
    require(scope['scope_id']!=scope['enrollment_id'],'separate scope identity required')
    issued,expires=scope['issued_epoch'],scope['expires_epoch']
    require(type(epoch) is int and type(issued) is int and type(expires) is int and 0<issued<=epoch<expires-60 and 60<expires-issued<=900,'scope expired, future or exceeds fifteen minutes')
    require(scope['new_provider_permission'] is False and scope['financial_authority'] is False,'no reusable or financial authority permitted')
    for field in ['root_credential_sha256','request_sha256']:
        require(isinstance(scope[field],str) and re.fullmatch(r'[a-f0-9]{64}',scope[field]),'exact public scope digest required')
    body=scope['body']
    require(isinstance(body,str) and len(body.encode())<=32768 and digest(body)==scope['request_sha256'],'original body digest differs')
    request=loads(body)
    expected={'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','organizationId':PARENT,'timestampMs':str(issued*1000),'parameters':parameters(scope['enrollment_id'],scope['browser_public_key'])}
    require(request==expected and canonical(expected)==body,'only the exact original sole-customer-key creation is accepted')
    return scope

def public_jwk(key):
    numbers=key.public_key().public_numbers() if isinstance(key,rsa.RSAPrivateKey) else key.public_numbers()
    require(numbers.e==65537 and numbers.n.bit_length()==2048,'RSA2048 envelope required')
    return {'kty':'RSA','n':b64(numbers.n.to_bytes(256,'big')),'e':'AQAB','alg':'RSA-OAEP-256','ext':True,'key_ops':['encrypt']}

def checked_config(config, epoch):
    exact(config,CONFIG_KEYS);require(type(config['version']) is int and config['version']==1 and config['purpose']==PURPOSE,'exact handoff version required')
    scope=checked_scope(config['scope'],epoch)
    require(isinstance(config['nonce'],str) and re.fullmatch(r'[a-f0-9]{32}',config['nonce']),'exact nonce required')
    credentials=config['root_credential_ids'];require(type(credentials) is list and len(credentials)==1,'one pinned native parent credential required')
    unb64(credentials[0],2048);require(digest(credentials[0])==scope['root_credential_sha256'],'parent credential differs from reviewed pin')
    jwk=config['envelope_public_jwk'];exact(jwk,{'kty','n','e','alg','ext','key_ops'})
    require(jwk['kty']=='RSA' and jwk['e']=='AQAB' and jwk['alg']=='RSA-OAEP-256' and jwk['ext'] is True and jwk['key_ops']==['encrypt'],'exact RSA-OAEP public envelope key required')
    n=unb64(jwk['n'],256);require(len(n)==256 and n[0]&128,'RSA2048 public envelope key required')
    require(digest(canonical(jwk))==config['envelope_public_key_sha256'],'envelope key fingerprint differs')
    return scope

def checked_stamp(scope, stamp):
    exact(stamp,{'credentialId','authenticatorData','clientDataJson','signature'})
    unb64(stamp['credentialId'],2048);require(digest(stamp['credentialId'])==scope['root_credential_sha256'],'unexpected native root credential')
    auth=unb64(stamp['authenticatorData'],2048)
    require(len(auth)>=37 and auth[:32]==hashlib.sha256(b'turnkey.com').digest() and auth[32]&5==5,'verified native RP context required')
    client=loads(unb64(stamp['clientDataJson'],4096))
    require(client['type']=='webauthn.get' and client['origin']==ORIGIN and client['challenge']==b64(scope['request_sha256'].encode()) and client.get('crossOrigin',False) is False and client.get('topOrigin',ORIGIN)==ORIGIN,'native context differs from exact origin/body challenge')
    require(len(unb64(stamp['signature'],1024))>=8,'native assertion signature required')

def aad(config):
    return (PURPOSE+':'+config['scope']['scope_id']+':'+config['nonce']+':'+config['scope']['request_sha256']+':'+config['envelope_public_key_sha256']).encode()

def decrypt_capsule(raw, config, key, epoch):
    scope=checked_config(config,epoch)
    require(isinstance(raw,bytes) and len(raw)<=65536,'bounded encrypted capsule required')
    value=loads(raw);exact(value,{'version','purpose','scope_id','nonce','request_sha256','envelope_public_key_sha256','wrapped_key','iv','ciphertext'})
    require(type(value['version']) is int and value['version']==1 and value['purpose']==PURPOSE and value['scope_id']==scope['scope_id'] and value['nonce']==config['nonce'] and value['request_sha256']==scope['request_sha256'] and value['envelope_public_key_sha256']==config['envelope_public_key_sha256'],'capsule belongs to another exact scope')
    require(isinstance(key,rsa.RSAPrivateKey) and public_jwk(key)==config['envelope_public_jwk'],'original private envelope key required')
    wrapped=unb64(value['wrapped_key'],256);require(len(wrapped)==256,'RSA2048 wrapped key required')
    aes=key.decrypt(wrapped,padding.OAEP(mgf=padding.MGF1(hashes.SHA256()),algorithm=hashes.SHA256(),label=None))
    iv=unb64(value['iv'],12);require(len(aes)==32 and len(iv)==12,'AES256-GCM parameters required')
    payload=loads(AESGCM(aes).decrypt(iv,unb64(value['ciphertext'],45000),aad(config)))
    exact(payload,{'body','stamp'});require(payload['body']==scope['body'],'encrypted original body differs')
    checked_stamp(scope,payload['stamp'])
    # Returned only to the one-shot stdin callback; never written or printed.
    return json.dumps(payload,separators=(',',':')).encode()

class Blob(ctypes.Structure):
    _fields_=[('length',wintypes.DWORD),('pointer',ctypes.POINTER(ctypes.c_ubyte))]

def dpapi(value, protect):
    require(os.name=='nt','current-user Windows DPAPI required; no plaintext fallback')
    buffer=ctypes.create_string_buffer(value);source=Blob(len(value),ctypes.cast(buffer,ctypes.POINTER(ctypes.c_ubyte)));target=Blob()
    api=ctypes.WinDLL('crypt32',use_last_error=True);kernel=ctypes.WinDLL('kernel32',use_last_error=True)
    kernel.LocalFree.argtypes=[ctypes.c_void_p];kernel.LocalFree.restype=ctypes.c_void_p
    if protect:
        fn=api.CryptProtectData;fn.argtypes=[ctypes.POINTER(Blob),wintypes.LPCWSTR,ctypes.POINTER(Blob),ctypes.c_void_p,ctypes.c_void_p,wintypes.DWORD,ctypes.POINTER(Blob)]
        ok=fn(ctypes.byref(source),'Azums browser native one-shot envelope',None,None,None,1,ctypes.byref(target))
    else:
        fn=api.CryptUnprotectData;fn.argtypes=[ctypes.POINTER(Blob),ctypes.c_void_p,ctypes.POINTER(Blob),ctypes.c_void_p,ctypes.c_void_p,wintypes.DWORD,ctypes.POINTER(Blob)]
        ok=fn(ctypes.byref(source),None,None,None,None,1,ctypes.byref(target))
    require(ok,'current-user envelope protection failed; secret omitted')
    try:return ctypes.string_at(target.pointer,target.length)
    finally:kernel.LocalFree(ctypes.cast(target.pointer,ctypes.c_void_p))

def write(path, value):
    with Path(path).open('x',encoding='utf-8') as out:json.dump(value,out,indent=2);out.flush();os.fsync(out.fileno())

def case_folder(folder):
    folder=Path(folder).resolve(strict=True)
    require(folder.is_relative_to(BASE.resolve()) and folder.name.startswith('native-') and not folder.is_symlink(),'exact private native case required')
    return folder

def read_case(folder):
    folder=case_folder(folder);review=loads((folder/'review.json').read_bytes())
    exact(review,{'config','temporary_key_sha256'});return folder,review

def prepare(export, root_credential_ids, *, folder=None, epoch=None, protect=dpapi):
    epoch=int(time.time()) if epoch is None else epoch;checked_scope(export,epoch)
    require(type(root_credential_ids) is list,'public native credential allowlist required')
    matched=[value for value in root_credential_ids if isinstance(value,str) and digest(value)==export['root_credential_sha256']]
    require(len(matched)==1,'exact parent native credential must be selected before preparation')
    key=rsa.generate_private_key(public_exponent=65537,key_size=2048);jwk=public_jwk(key)
    config={'version':1,'purpose':PURPOSE,'scope':export,'nonce':secrets.token_hex(16),'root_credential_ids':matched,'envelope_public_jwk':jwk,'envelope_public_key_sha256':digest(canonical(jwk))}
    checked_config(config,epoch)
    raw=key.private_bytes(serialization.Encoding.DER,serialization.PrivateFormat.PKCS8,serialization.NoEncryption())
    protected=protect(raw,True)
    require(isinstance(protected,bytes) and protected and protected!=raw,'DPAPI protection required; no raw RSA key file')
    BASE.mkdir(parents=True,exist_ok=True)
    destination=BASE/('native-'+uuid.uuid4().hex) if folder is None else Path(folder)
    require(destination.resolve().is_relative_to(BASE.resolve()) and destination.name.startswith('native-') and not destination.exists(),'fresh private case required')
    destination.mkdir()
    if os.name=='nt':
        owner=subprocess.check_output(['whoami'],text=True,timeout=10).strip()
        subprocess.run(['icacls',str(destination),'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F'],check=True,capture_output=True,timeout=15)
    key_path=destination/'temporary-native-envelope.dpapi'
    with key_path.open('xb') as out:out.write(protected);out.flush();os.fsync(out.fileno())
    write(destination/'review.json',{'config':config,'temporary_key_sha256':digest(protected)})
    write(destination/'public-card.json',config)
    script=(HERE/'native_device.mjs').read_text(encoding='utf-8')
    script=re.sub(r'^export ','',script,flags=re.MULTILINE)
    with (destination/'install-unarmed.js').open('x',encoding='utf-8') as out:out.write('(async()=>{\n'+script+'\nreturn installUnarmedCard('+json.dumps(config,separators=(',',':'))+');\n})()')
    return {'status':'PREPARED_UNARMED_LOCAL_NATIVE_HANDOFF','folder':str(destination),'scope_id':export['scope_id'],'request_sha256':export['request_sha256'],'effective_expiry_epoch':export['expires_epoch']-60,'provider_requests':0,'native_prompt_requested':False,'plaintext_authorization_written':False,'requires_cleanup_watchdog_before_arming':True}

def close_key(folder, review, reason):
    folder=case_folder(folder);require(reason in {'completed_relay','failed_relay','expired','closed'},'known envelope closure reason required')
    key=folder/'temporary-native-envelope.dpapi'
    if key.exists():
        require(not key.is_symlink() and digest(key.read_bytes())==review['temporary_key_sha256'],'unexpected key file; no unrelated deletion')
        key.unlink()
    receipt=folder/'envelope-key-closed.json'
    if not receipt.exists():write(receipt,{'scope_id':review['config']['scope']['scope_id'],'closed_epoch':int(time.time()),'reason':reason,'temporary_key_removed':not key.exists(),'provider_requests':0})
    return {'scope_id':review['config']['scope']['scope_id'],'temporary_key_removed':not key.exists(),'provider_requests':0}

def run_cleanup_watchdog(folder, *, clock=time.time, monotonic=time.monotonic, sleep=time.sleep):
    folder,review=read_case(folder);scope=review['config']['scope'];epoch=int(clock())
    checked_config(review['config'],scope['issued_epoch'])
    stop=monotonic()+max(0,min(900,scope['expires_epoch']-60-epoch))
    while True:
        epoch=int(clock())
        if epoch>=scope['expires_epoch']-60 or monotonic()>=stop or not (folder/'temporary-native-envelope.dpapi').exists():
            return close_key(folder,review,'expired')
        part=folder/('heartbeat-'+uuid.uuid4().hex+'.tmp')
        write(part,{'scope_id':scope['scope_id'],'nonce':review['config']['nonce'],'observed_epoch':epoch,'effective_expiry_epoch':scope['expires_epoch']-60,'provider_requests':0})
        os.replace(part,folder/'cleanup-heartbeat.json');sleep(.25)

def checked_heartbeat(folder, config, epoch):
    value=loads((folder/'cleanup-heartbeat.json').read_bytes())
    exact(value,{'scope_id','nonce','observed_epoch','effective_expiry_epoch','provider_requests'})
    require(value['scope_id']==config['scope']['scope_id'] and value['nonce']==config['nonce'] and type(value['observed_epoch']) is int and abs(epoch-value['observed_epoch'])<=3 and value['effective_expiry_epoch']==config['scope']['expires_epoch']-60 and type(value['provider_requests']) is int and value['provider_requests']==0,'fresh matching independent cleanup heartbeat required')

def relay(folder, submit_once, *, epoch=None, unprotect=dpapi):
    folder,review=read_case(folder);config=review['config'];scope=config['scope'];key_path=folder/'temporary-native-envelope.dpapi'
    marker=folder/'relay-once.json';claimed=False;result={'status':'LOCAL_RELAY_UNCERTAIN_RECONCILE_WITHOUT_RETRY','scope_id':scope['scope_id'],'wallet_accepted':False}
    try:
        # Claim durably before opening a request-specific authorization. No retry
        # follows invalid input, an uncertain callback, a crash or a timeout.
        with marker.open('x',encoding='utf-8') as out:
            claimed=True;json.dump({'scope_id':scope['scope_id'],'request_sha256':scope['request_sha256'],'retries':0},out);out.flush();os.fsync(out.fileno())
        checked_heartbeat(folder,config,int(time.time()) if epoch is None else epoch)
        protected=key_path.read_bytes();require(not key_path.is_symlink() and digest(protected)==review['temporary_key_sha256'],'original temporary envelope key required')
        key=serialization.load_der_private_key(unprotect(protected,False),password=None)
        envelope=decrypt_capsule((folder/'capsule.json').read_bytes(),config,key,int(time.time()) if epoch is None else epoch)
        response=submit_once(scope['scope_id'],envelope)
        require(type(response) is dict and response.get('scope_id')==scope['scope_id'] and response.get('provider_submissions')==1 and response.get('wallet_accepted') is False,'redacted single Rust dispatch result required')
        result.update(status='RUST_DISPATCH_REPORTED_RECONCILIATION_REQUIRED',provider_submissions_reported=1,provider_activity=response.get('provider_activity'),http_status=response.get('http_status'),response_sha256=response.get('response_sha256'))
        return result
    finally:
        if claimed:
            result.update(close_key(folder,review,'completed_relay' if result['status']=='RUST_DISPATCH_REPORTED_RECONCILIATION_REQUIRED' else 'failed_relay'))
            write(folder/'relay-result.json',result)

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('operation',nargs='?',default='scope',choices=['scope','prepare','watchdog','close']);parser.add_argument('--execute',action='store_true');parser.add_argument('--export',type=Path);parser.add_argument('--credentials',type=Path);parser.add_argument('--folder',type=Path);args=parser.parse_args()
    if not args.execute or args.operation=='scope':print(json.dumps({'status':'INERT_LOCAL_NATIVE_HANDOFF','provider_requests':0,'native_prompt_requested':False}));return
    if args.operation=='prepare':
        require(args.export and args.credentials,'private export and public credential file required')
        values=loads(args.credentials.read_bytes());values=values.get('credentials',values.get('root_credential_ids')) if type(values) is dict else values
        result=prepare(loads(args.export.read_bytes()),values,folder=args.folder)
    else:
        require(args.folder,'private prepared folder required')
        if args.operation=='watchdog':result=run_cleanup_watchdog(args.folder)
        else:
            folder,review=read_case(args.folder);result=close_key(folder,review,'closed')
    print(json.dumps(result))

if __name__=='__main__':main()
