"""Actual local authenticated encryption; simulated transport, no provider calls."""
import base64,copy,hashlib,json,tempfile,time,unittest
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric import rsa,padding
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.serialization import Encoding,PrivateFormat,NoEncryption
from cryptography.hazmat.primitives.ciphers.aead import AESGCM
import native_create_capsule as gate

def b64(b):return base64.urlsafe_b64encode(b).rstrip(b'=').decode()
class CapsuleTests(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.key=rsa.generate_private_key(public_exponent=65537,key_size=2048)
  cls.der=cls.key.private_bytes(Encoding.DER,PrivateFormat.PKCS8,NoEncryption())
  plan=gate.BASE.parent/'accepted-passkey-finalization-local/device-control/existing-frozen-plan.json'
  cls.parameters=json.loads(plan.read_text())['parameters']
 def fixture(self):
  epoch=int(time.time());issued=epoch-1;credential='isolated-root-credential'
  body=json.dumps({'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','organizationId':gate.PARENT,'timestampMs':str(issued*1000),'parameters':self.parameters},sort_keys=True,separators=(',',':'),ensure_ascii=False)
  review={'environment':'staging','native_origin':gate.ORIGIN,'attempt_id':gate.ATTEMPT,'window_id':'00000000-0000-4000-8000-000000000111','nonce':'a'*32,'issued_epoch':issued,'expires_epoch':issued+900,'body':body,'request_sha256':gate.digest(body),'root_credential_sha256':gate.digest(credential),'founder_decision_sha256':'b'*64,'reviewed_policy_sha256':'c'*64,'transport_evidence_sha256':'d'*64,'encrypted_native_handoff_approved':True,'one_unfunded_creation_only':True,'temporary_key_sha256':hashlib.sha256(self.der).hexdigest()}
  client={'type':'webauthn.get','origin':gate.ORIGIN,'challenge':b64(gate.digest(body).encode())}
  stamp={'credentialId':credential,'authenticatorData':b64(hashlib.sha256(b'turnkey.com').digest()+bytes([5,0,0,0,0])),'clientDataJson':b64(json.dumps(client).encode()),'signature':b64(b'isolated-native-signature')}
  payload={'nonce':review['nonce'],'window_id':review['window_id'],'body':body,'stamp':stamp}
  return review,payload,epoch
 def encrypt(self,review,payload,aad=None):
  aes=b'k'*32;iv=b'i'*12
  aad=aad or ('AZUMS-ONE-UNFUNDED-CREATE:'+review['window_id']+':'+review['nonce']).encode()
  wrapped=self.key.public_key().encrypt(aes,padding.OAEP(mgf=padding.MGF1(hashes.SHA256()),algorithm=hashes.SHA256(),label=None))
  return json.dumps({'version':1,'nonce':review['nonce'],'window_id':review['window_id'],'key':b64(wrapped),'iv':b64(iv),'data':b64(AESGCM(aes).encrypt(iv,json.dumps(payload).encode(),aad))}).encode()
 def test_exact_payload_decrypts_only_to_bounded_rust_stdin(self):
  r,p,e=self.fixture();value=json.loads(gate.decrypt_capsule(self.encrypt(r,p),r,self.key,e));self.assertEqual(value['body'],r['body']);self.assertEqual(set(value),{'body','stamp'})
 def test_read_only_aad_wrong_key_tampering_and_other_scope_fail(self):
  r,p,e=self.fixture()
  for raw in [self.encrypt(r,p,b'AZUMS-READ-ONLY-WHOAMI:'+r['nonce'].encode()),self.encrypt(r,{**p,'window_id':'other'}),self.encrypt(r,{**p,'body':'changed'})]:
   with self.assertRaises(Exception):gate.decrypt_capsule(raw,r,self.key,e)
  value=json.loads(self.encrypt(r,p));value['nonce']='b'*32
  with self.assertRaises(Exception):gate.decrypt_capsule(json.dumps(value).encode(),r,self.key,e)
 def test_expired_future_overlong_unapproved_and_wrong_environment_fail(self):
  r,p,e=self.fixture();raw=self.encrypt(r,p)
  for change in [{'issued_epoch':e+1},{'expires_epoch':e+300},{'expires_epoch':e+1000},{'encrypted_native_handoff_approved':False},{'one_unfunded_creation_only':False},{'environment':'production'},{'root_credential_sha256':'0'*64}]:
   with self.subTest(change=change),self.assertRaises(Exception):gate.decrypt_capsule(raw,{**r,**change},self.key,e)
 def test_forged_origin_uv_challenge_and_credential_fail(self):
  for change in ['origin','uv','challenge','credential']:
   r,p,e=self.fixture()
   if change=='uv':p['stamp']['authenticatorData']=b64(hashlib.sha256(b'turnkey.com').digest()+bytes([1,0,0,0,0]))
   elif change=='credential':p['stamp']['credentialId']='other'
   else:
    v=json.loads(base64.urlsafe_b64decode(p['stamp']['clientDataJson']+'='*(-len(p['stamp']['clientDataJson'])%4)));v[change]='wrong';p['stamp']['clientDataJson']=b64(json.dumps(v).encode())
   with self.subTest(change=change),self.assertRaises(Exception):gate.decrypt_capsule(self.encrypt(r,p),r,self.key,e)
 def case(self,r,p):
  d=tempfile.TemporaryDirectory(prefix='native-create-unit-',dir=gate.BASE);folder=Path(d.name)
  (folder/'temporary-creation-envelope-key.dpapi').write_bytes(self.der)
  (folder/'creation-capsule.json').write_bytes(self.encrypt(r,p))
  return d,folder
 def test_single_callback_key_removal_and_no_plaintext_file(self):
  r,p,e=self.fixture();d,f=self.case(r,p);calls=[]
  def submit(window,stdin):
   calls.append(window);self.assertEqual(json.loads(stdin)['body'],r['body']);return {'window_id':window,'provider_submissions':1,'wallet_accepted':False,'http_status':200,'provider_activity':'simulated-only','response_sha256':'0'*64}
  try:
   result=gate.relay(f,r,submit,epoch=e,unprotect=lambda b,_:b);self.assertFalse(result['wallet_accepted']);self.assertEqual(len(calls),1);self.assertFalse((f/'temporary-creation-envelope-key.dpapi').exists())
   with self.assertRaises(Exception):gate.relay(f,r,submit,epoch=e,unprotect=lambda b,_:b)
   self.assertEqual(len(calls),1)
   for path in f.iterdir():self.assertNotIn('clientDataJson',path.read_text());self.assertNotIn('isolated-root-credential',path.read_text())
  finally:d.cleanup()
 def test_uncertain_transport_never_retries_and_removes_key(self):
  r,p,e=self.fixture();d,f=self.case(r,p);calls=[]
  def failed(window,stdin):calls.append(window);raise TimeoutError('simulated uncertain transport')
  try:
   with self.assertRaises(TimeoutError):gate.relay(f,r,failed,epoch=e,unprotect=lambda b,_:b)
   self.assertTrue((f/'relay-once.json').exists());self.assertFalse((f/'temporary-creation-envelope-key.dpapi').exists())
   with self.assertRaises(Exception):gate.relay(f,r,failed,epoch=e,unprotect=lambda b,_:b)
   self.assertEqual(len(calls),1);self.assertFalse(json.loads((f/'relay-result.json').read_text())['wallet_accepted'])
  finally:d.cleanup()
 def test_competing_relays_cannot_submit_twice_or_remove_winner_key(self):
  import concurrent.futures,threading
  r,p,e=self.fixture();d,f=self.case(r,p);entered=threading.Event();release=threading.Event();calls=[]
  def submit(window,stdin):
   calls.append(window);entered.set();self.assertTrue(release.wait(5));return {'window_id':window,'provider_submissions':1,'wallet_accepted':False}
  try:
   with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
    first=pool.submit(gate.relay,f,r,submit,epoch=e,unprotect=lambda b,_:b);self.assertTrue(entered.wait(5))
    second=pool.submit(gate.relay,f,r,submit,epoch=e,unprotect=lambda b,_:b)
    with self.assertRaises(Exception):second.result(timeout=5)
    self.assertTrue((f/'temporary-creation-envelope-key.dpapi').exists());release.set();self.assertFalse(first.result(timeout=5)['wallet_accepted'])
   self.assertEqual(len(calls),1)
  finally:release.set();d.cleanup()
 def test_independent_expiry_removes_only_the_matching_temporary_key(self):
  r,p,e=self.fixture();d,f=self.case(r,p)
  try:
   self.assertFalse(gate.expire_envelope(f,r,r['expires_epoch']-361));self.assertTrue((f/'temporary-creation-envelope-key.dpapi').exists())
   self.assertTrue(gate.expire_envelope(f,r,r['expires_epoch']-360));self.assertFalse((f/'temporary-creation-envelope-key.dpapi').exists());self.assertEqual(json.loads((f/'envelope-expiry.json').read_text())['provider_requests'],0)
  finally:d.cleanup()
 def test_cleanup_worker_handles_timeout_without_provider_or_rust_callbacks(self):
  r,p,e=self.fixture();d,f=self.case(r,p)
  try:
   result=gate.run_cleanup_watchdog(f,r,clock=lambda:r['expires_epoch'],poll_seconds=.01);self.assertEqual(result['provider_requests'],0);self.assertFalse((f/'temporary-creation-envelope-key.dpapi').exists());self.assertEqual(json.loads((f/'cleanup-heartbeat.json').read_text())['window_id'],r['window_id'])
  finally:d.cleanup()
 def test_invalid_capsule_never_reaches_transport(self):
  r,p,e=self.fixture();d,f=self.case(r,p);calls=[];(f/'creation-capsule.json').write_text('{}')
  try:
   with self.assertRaises(Exception):gate.relay(f,r,lambda *a:calls.append(a),epoch=e,unprotect=lambda b,_:b)
   self.assertEqual(calls,[]);self.assertFalse((f/'temporary-creation-envelope-key.dpapi').exists())
  finally:d.cleanup()
if __name__=='__main__':unittest.main(verbosity=2)
