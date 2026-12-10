"""Synthetic, provider-free envelope tests; no real native assertion is produced."""
import base64, copy, hashlib, importlib.util, json, os, subprocess, threading, time, unittest, uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import rsa

HERE=Path(__file__).resolve().parent
spec=importlib.util.spec_from_file_location('browser_native_capsule',HERE/'native_capsule.py');m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
EPOCH=1795500000
PUBLIC='046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5'
CREDENTIAL=m.b64(bytes([7])*32)

def fixture():
    enrollment=str(uuid.uuid4());body=m.canonical({'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','organizationId':m.PARENT,'timestampMs':str(EPOCH*1000),'parameters':m.parameters(enrollment,PUBLIC)})
    scope={'scope_id':str(uuid.uuid4()),'enrollment_id':enrollment,'body':body,'browser_public_key':PUBLIC,'root_credential_sha256':m.digest(CREDENTIAL),'issued_epoch':EPOCH,'expires_epoch':EPOCH+900,'request_sha256':m.digest(body),'new_provider_permission':False,'financial_authority':False}
    key=rsa.generate_private_key(public_exponent=65537,key_size=2048);jwk=m.public_jwk(key)
    config={'version':1,'purpose':m.PURPOSE,'scope':scope,'nonce':'a'*32,'root_credential_ids':[CREDENTIAL],'envelope_public_jwk':jwk,'envelope_public_key_sha256':m.digest(m.canonical(jwk))}
    auth=hashlib.sha256(b'turnkey.com').digest()+bytes([5,0,0,0,0])
    stamp={'credentialId':CREDENTIAL,'authenticatorData':m.b64(auth),'clientDataJson':m.b64(json.dumps({'type':'webauthn.get','origin':m.ORIGIN,'challenge':m.b64(scope['request_sha256'].encode()),'crossOrigin':False}).encode()),'signature':m.b64(bytes([1])*64)}
    return scope,key,config,stamp

def encrypt_in_node(config,stamp):
    # stdin contains a synthetic context fixture, never a real native response.
    script='import {encryptEnvelope} from '+json.dumps((HERE/'native_device.mjs').as_uri())+';let raw="";for await(const part of process.stdin)raw+=part;const v=JSON.parse(raw);console.log(JSON.stringify(await encryptEnvelope(v.config,{body:v.config.scope.body,stamp:v.stamp},v.epoch)));'
    allowed={'PATH','SYSTEMROOT','WINDIR','COMSPEC','PATHEXT','TEMP','TMP','USERPROFILE','APPDATA','LOCALAPPDATA'}
    env={k:v for k,v in os.environ.items() if k.upper() in allowed}
    result=subprocess.run(['node','--input-type=module','-e',script],input=json.dumps({'config':config,'stamp':stamp,'epoch':EPOCH}).encode(),capture_output=True,check=True,timeout=20,env=env)
    return result.stdout.strip()

class CapsuleTests(unittest.TestCase):
    def setUp(self):self.scope,self.key,self.config,self.stamp=fixture()

    def test_cross_language_webcrypto_to_python_roundtrip(self):
        raw=encrypt_in_node(self.config,self.stamp)
        result=m.loads(m.decrypt_capsule(raw,self.config,self.key,EPOCH))
        self.assertEqual(result,{'body':self.scope['body'],'stamp':self.stamp})
        self.assertNotIn(self.stamp['signature'].encode(),raw)

    def test_ciphertext_scope_nonce_and_key_substitution_rejected(self):
        raw=encrypt_in_node(self.config,self.stamp);capsule=json.loads(raw)
        data=bytearray(m.unb64(capsule['ciphertext'],45000));data[0]^=1;changed=copy.deepcopy(capsule);changed['ciphertext']=m.b64(data)
        with self.assertRaises(InvalidTag):m.decrypt_capsule(json.dumps(changed).encode(),self.config,self.key,EPOCH)
        for field,value in [('scope_id',str(uuid.uuid4())),('nonce','b'*32),('request_sha256','b'*64)]:
            changed=copy.deepcopy(capsule);changed[field]=value
            with self.assertRaises(ValueError):m.decrypt_capsule(json.dumps(changed).encode(),self.config,self.key,EPOCH)
        changed=copy.deepcopy(self.config);changed['nonce']='b'*32;capsule['nonce']='b'*32
        with self.assertRaises(InvalidTag):m.decrypt_capsule(json.dumps(capsule).encode(),changed,self.key,EPOCH)
        other=rsa.generate_private_key(public_exponent=65537,key_size=2048)
        with self.assertRaises(ValueError):m.decrypt_capsule(raw,self.config,other,EPOCH)

    def test_expired_future_extended_or_changed_body_scope_rejected(self):
        raw=encrypt_in_node(self.config,self.stamp)
        for epoch in [EPOCH-1,EPOCH+840,EPOCH+900]:
            with self.assertRaises(ValueError):m.decrypt_capsule(raw,self.config,self.key,epoch)
        for field,value in [('expires_epoch',EPOCH+901),('browser_public_key','04'+'0'*128),('financial_authority',True),('new_provider_permission',True),('root_credential_sha256','0'*64)]:
            changed=copy.deepcopy(self.config);changed['scope'][field]=value
            with self.assertRaises(ValueError):m.decrypt_capsule(raw,changed,self.key,EPOCH)
        changed=copy.deepcopy(self.scope);changed['body']+=' ';changed['request_sha256']=m.digest(changed['body'])
        with self.assertRaises(ValueError):m.checked_scope(changed,EPOCH)

    def test_sole_key_root_and_original_account_paths_cannot_be_changed(self):
        for mutate in [lambda b:b.update(organizationId=str(uuid.uuid4())),lambda b:b.update(type='ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2'),lambda b:b['parameters'].update(disableEmailRecovery=False),lambda b:b['parameters']['rootUsers'][0]['authenticators'].append({}),lambda b:b['parameters']['rootUsers'][0]['apiKeys'].append({}),lambda b:b['parameters']['wallet']['accounts'][0].update(path='m/0')]:
            scope=copy.deepcopy(self.scope);body=json.loads(scope['body']);mutate(body);scope['body']=m.canonical(body);scope['request_sha256']=m.digest(scope['body'])
            with self.assertRaises(ValueError):m.checked_scope(scope,EPOCH)
        body=self.scope['body'].replace('{','{"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8",',1)
        with self.assertRaises(ValueError):m.loads(body)

    def test_native_context_origin_rp_challenge_and_root_pin_are_exact(self):
        for field,value in [('origin','https://api.turnkey.com'),('challenge',m.b64(bytes(32))),('crossOrigin',True),('topOrigin','https://other.invalid')]:
            stamp=copy.deepcopy(self.stamp);client=json.loads(m.unb64(stamp['clientDataJson'],4096));client[field]=value;stamp['clientDataJson']=m.b64(json.dumps(client).encode())
            with self.assertRaises(ValueError):m.checked_stamp(self.scope,stamp)
        for index in [0,32]:
            stamp=copy.deepcopy(self.stamp);auth=bytearray(m.unb64(stamp['authenticatorData'],2048));auth[index]=0;stamp['authenticatorData']=m.b64(auth)
            with self.assertRaises(ValueError):m.checked_stamp(self.scope,stamp)

    @unittest.skipUnless(os.name=='nt','DPAPI is intentionally Windows-only')
    def test_current_user_dpapi_roundtrip_has_no_plaintext_fallback(self):
        raw=b'synthetic envelope protection proof';protected=m.dpapi(raw,True)
        self.assertNotEqual(raw,protected);self.assertEqual(m.dpapi(protected,False),raw)

    def prepared(self):
        value=m.prepare(self.scope,[CREDENTIAL],epoch=EPOCH)
        folder=Path(value['folder']);_,review=m.read_case(folder);config=review['config']
        (folder/'capsule.json').write_bytes(encrypt_in_node(config,self.stamp))
        (folder/'cleanup-heartbeat.json').write_text(json.dumps({'scope_id':self.scope['scope_id'],'nonce':config['nonce'],'observed_epoch':EPOCH,'effective_expiry_epoch':EPOCH+840,'provider_requests':0}),encoding='utf-8')
        self.addCleanup(lambda:m.close_key(folder,review,'closed'))
        return folder,review

    @unittest.skipUnless(os.name=='nt','real private-key preparation requires DPAPI')
    def test_prepare_is_unarmed_and_relay_is_one_shot_then_removes_key(self):
        folder,review=self.prepared();key=folder/'temporary-native-envelope.dpapi';protected=key.read_bytes()
        with self.assertRaises(ValueError):serialization.load_der_private_key(protected,password=None)
        calls=[]
        def submit(scope,raw):
            calls.append(scope);self.assertEqual(m.loads(raw),{'body':self.scope['body'],'stamp':self.stamp})
            return {'scope_id':scope,'provider_submissions':1,'wallet_accepted':False,'provider_activity':str(uuid.uuid4()),'http_status':200,'response_sha256':'c'*64}
        result=m.relay(folder,submit,epoch=EPOCH);self.assertEqual(len(calls),1);self.assertTrue(result['temporary_key_removed']);self.assertFalse(key.exists())
        with self.assertRaises(FileExistsError):m.relay(folder,submit,epoch=EPOCH)
        self.assertEqual(len(calls),1)
        for name in ['review.json','public-card.json','install-unarmed.js','relay-once.json','relay-result.json']:
            text=(folder/name).read_text(encoding='utf-8');self.assertNotIn(self.stamp['signature'],text);self.assertNotIn(self.stamp['clientDataJson'],text)

    @unittest.skipUnless(os.name=='nt','real private-key preparation requires DPAPI')
    def test_missing_cleanup_heartbeat_prevents_dispatch_and_closes_key(self):
        folder,_=self.prepared();(folder/'cleanup-heartbeat.json').unlink();calls=[]
        with self.assertRaises(FileNotFoundError):m.relay(folder,lambda *args:calls.append(args),epoch=EPOCH)
        self.assertEqual(calls,[]);self.assertFalse((folder/'temporary-native-envelope.dpapi').exists())

    @unittest.skipUnless(os.name=='nt','real private-key preparation requires DPAPI')
    def test_uncertain_relay_never_retries_and_removes_key(self):
        folder,_=self.prepared();calls=[]
        def uncertain(scope,raw):calls.append(scope);raise TimeoutError('synthetic uncertain callback')
        with self.assertRaises(TimeoutError):m.relay(folder,uncertain,epoch=EPOCH)
        self.assertFalse((folder/'temporary-native-envelope.dpapi').exists())
        with self.assertRaises(FileExistsError):m.relay(folder,uncertain,epoch=EPOCH)
        self.assertEqual(len(calls),1);self.assertEqual(json.loads((folder/'relay-result.json').read_text())['status'],'LOCAL_RELAY_UNCERTAIN_RECONCILE_WITHOUT_RETRY')

    @unittest.skipUnless(os.name=='nt','real private-key preparation requires DPAPI')
    def test_parallel_relays_have_one_winner_and_loser_does_not_delete_key(self):
        folder,_=self.prepared();release=threading.Event();entered=threading.Event();calls=[]
        def submit(scope,raw):calls.append(scope);entered.set();release.wait(3);self.assertTrue((folder/'temporary-native-envelope.dpapi').exists());return {'scope_id':scope,'provider_submissions':1,'wallet_accepted':False}
        with ThreadPoolExecutor(max_workers=2) as executor:
            winner=executor.submit(m.relay,folder,submit,epoch=EPOCH);self.assertTrue(entered.wait(3));loser=executor.submit(m.relay,folder,submit,epoch=EPOCH)
            with self.assertRaises(FileExistsError):loser.result(timeout=3)
            self.assertTrue((folder/'temporary-native-envelope.dpapi').exists());release.set();self.assertTrue(winner.result(timeout=3)['temporary_key_removed'])
        self.assertEqual(len(calls),1)

    @unittest.skipUnless(os.name=='nt','real private-key preparation requires DPAPI')
    def test_watchdog_closes_on_monotonic_bound_after_backward_clock_jump(self):
        folder,_=self.prepared();ticks=iter([0,901])
        result=m.run_cleanup_watchdog(folder,clock=lambda:EPOCH-10000,monotonic=lambda:next(ticks),sleep=lambda _:None)
        self.assertTrue(result['temporary_key_removed']);self.assertFalse((folder/'temporary-native-envelope.dpapi').exists())

if __name__=='__main__':unittest.main(verbosity=2)
