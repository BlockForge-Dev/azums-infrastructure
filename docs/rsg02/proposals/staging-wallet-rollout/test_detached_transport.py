"""Real local envelope crypto; simulated assertions/HTTP, zero external calls."""
import copy,hashlib,json,pathlib,tempfile,time,unittest
from unittest.mock import patch
from cryptography.hazmat.primitives.asymmetric import rsa,padding
from cryptography.hazmat.primitives.serialization import Encoding,PrivateFormat,NoEncryption
from cryptography.hazmat.primitives.ciphers.aead import AESGCM
from cryptography.hazmat.primitives import hashes
from cryptography.exceptions import InvalidTag
import detached_transport as transport


class Detached(unittest.TestCase):
    @classmethod
    def setUpClass(cls):cls.key=rsa.generate_private_key(public_exponent=65537,key_size=2048)
    def review(self):return {'parent':transport.PARENT,'credentials':['YQ'*16],'nonce':'a'*32,'issued_epoch':1000,'expires_epoch':1300}
    def envelope(self,change=None,review=None):
        review=review or self.review()
        client={'type':'webauthn.get','origin':'https://app.turnkey.com','challenge':transport.b64(hashlib.sha256(transport.BODY.encode()).hexdigest().encode())}
        auth=hashlib.sha256(b'turnkey.com').digest()+b'\x05'+b'\0'*4
        stamp={'credentialId':review['credentials'][0],'authenticatorData':transport.b64(auth),'clientDataJson':transport.b64(json.dumps(client).encode()),'signature':transport.b64(b'isolated-simulated-signature')}
        payload={'nonce':review['nonce'],'body':transport.BODY,'stamp':stamp}
        if change:change(payload)
        key=b'x'*32;iv=b'i'*12
        wrapped=self.key.public_key().encrypt(key,padding.OAEP(mgf=padding.MGF1(hashes.SHA256()),algorithm=hashes.SHA256(),label=None))
        data=AESGCM(key).encrypt(iv,json.dumps(payload).encode(),('AZUMS-READ-ONLY-WHOAMI:'+review['nonce']).encode())
        return {'version':1,'nonce':review['nonce'],'key':transport.b64(wrapped),'iv':transport.b64(iv),'data':transport.b64(data)}
    def test_envelope_roundtrip_is_exact_read_only_and_local(self):
        stamp=json.loads(transport.decrypt_capsule(self.envelope(),self.review(),self.key,1100))
        self.assertEqual(set(stamp),{'credentialId','authenticatorData','clientDataJson','signature'})
    def test_tampered_ciphertext_and_wrong_nonce_are_denied(self):
        value=self.envelope();raw=bytearray(transport.unb64(value['data']));raw[0]^=1;value['data']=transport.b64(raw)
        with self.assertRaises(InvalidTag):transport.decrypt_capsule(value,self.review(),self.key,1100)
        value=self.envelope();value['nonce']='b'*32
        with self.assertRaises(AssertionError):transport.decrypt_capsule(value,self.review(),self.key,1100)
    def test_wrong_decryption_key_is_denied(self):
        other=rsa.generate_private_key(public_exponent=65537,key_size=2048)
        with self.assertRaises(ValueError):transport.decrypt_capsule(self.envelope(),self.review(),other,1100)
    def test_expired_future_and_extended_scope_are_denied(self):
        for epoch in [999,1300]:
            with self.assertRaises(AssertionError):transport.decrypt_capsule(self.envelope(),self.review(),self.key,epoch)
        review=self.review();review['expires_epoch']=1301
        with self.assertRaises(AssertionError):transport.decrypt_capsule(self.envelope(review=review),review,self.key,1100)
    def test_other_query_mutation_or_body_cannot_leave_operator(self):
        for body in ['{}',json.dumps({'organizationId':'other'}),transport.BODY+' ',json.dumps({'type':'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'})]:
            with self.assertRaises(AssertionError):transport.decrypt_capsule(self.envelope(lambda p:p.update(body=body)),self.review(),self.key,1100)
    def test_other_credential_and_missing_uv_are_denied(self):
        for field,value in [('credentialId','b'*40),('authenticatorData',transport.b64(hashlib.sha256(b'turnkey.com').digest()+b'\x01'+b'\0'*4))]:
            with self.assertRaises(AssertionError):transport.decrypt_capsule(self.envelope(lambda p:p['stamp'].update({field:value})),self.review(),self.key,1100)
    def test_wrong_native_origin_challenge_and_cross_origin_denied(self):
        for field,value in [('origin','https://api.turnkey.com'),('challenge','other'),('crossOrigin',True),('topOrigin','https://other.invalid'),('type','webauthn.create')]:
            def change(payload):
                client=json.loads(transport.unb64(payload['stamp']['clientDataJson']));client[field]=value
                payload['stamp']['clientDataJson']=transport.b64(json.dumps(client).encode())
            with self.assertRaises(AssertionError):transport.decrypt_capsule(self.envelope(change),self.review(),self.key,1100)
    def test_oversize_or_extra_capsule_fields_are_denied(self):
        value=self.envelope();value['extra']='field'
        with self.assertRaises(AssertionError):transport.decrypt_capsule(value,self.review(),self.key,1100)
        value=self.envelope();value['data']='x'*20000
        with self.assertRaises(AssertionError):transport.decrypt_capsule(value,self.review(),self.key,1100)
    def test_private_key_dpapi_roundtrip_does_not_expose_wallet_key(self):
        private=self.key.private_bytes(Encoding.DER,PrivateFormat.PKCS8,NoEncryption())
        sealed=transport.dpapi(private,True);self.assertNotEqual(sealed,private);self.assertEqual(transport.dpapi(sealed,False),private)
    def consume_case(self,status=200,identity=None):
        with tempfile.TemporaryDirectory(prefix='azums-local-detached-') as tmp:
            base=pathlib.Path(tmp);folder=base/'detached-readproof-fixture';folder.mkdir()
            review=self.review();review.update(issued_epoch=int(time.time())-1,expires_epoch=int(time.time())+299)
            (folder/'active-review.private.json').write_text(json.dumps(review));(folder/'capsule.json').write_text(json.dumps(self.envelope(review=review)))
            (folder/'scope.json').write_text(json.dumps({'controller_sha256':transport.sha(pathlib.Path(transport.__file__))}))
            private=self.key.private_bytes(Encoding.DER,PrivateFormat.PKCS8,NoEncryption());(folder/'temporary-decryption-key.dpapi').write_bytes(transport.dpapi(private,True))
            calls=[]
            class Reply:
                def read(self,limit):return json.dumps(identity or {'organizationId':transport.PARENT,'userId':transport.ROOT_USER}).encode()
                def getheader(self,name):return 'Mon, 23 Nov 2026 14:00:00 GMT'
            reply=Reply();reply.status=status
            class Connection:
                def __init__(self,host,**kwargs):assert host=='api.turnkey.com'
                def request(self,method,path,body,headers):
                    assert (folder/'dispatch-once.json').is_file()
                    assert method=='POST' and path=='/public/v1/query/whoami' and body==transport.BODY.encode()
                    calls.append(path)
                def getresponse(self):return reply
                def close(self):pass
            with patch.object(transport,'BASE',base),patch.object(transport.http.client,'HTTPSConnection',Connection):
                if identity and status==200:
                    with self.assertRaises(AssertionError):transport.consume(folder)
                else:transport.consume(folder)
                self.assertEqual(len(calls),1)
                with self.assertRaises(AssertionError):transport.consume(folder)
                self.assertEqual(len(calls),1)
            self.assertFalse((folder/'temporary-decryption-key.dpapi').exists())
            return json.loads((folder/'result.json').read_text())
    def test_one_exact_query_durable_reservation_and_key_cleanup(self):
        result=self.consume_case();self.assertEqual(result['status'],'PASS_NATIVE_ORIGIN_AND_SERVER_TRANSPORT')
    def test_provider_error_safe_message_is_retained_without_retry(self):
        result=self.consume_case(403,{'code':7,'message':'origin rejected '+('A'*90)})
        self.assertEqual(result['provider_error_code'],7);self.assertNotIn('A'*90,result['provider_error_message'])
    def test_different_provider_identity_never_passes_and_still_destroys_temporary_key(self):
        result=self.consume_case(200,{'organizationId':transport.PARENT,'userId':'different'})
        self.assertNotEqual(result['status'],'PASS_NATIVE_ORIGIN_AND_SERVER_TRANSPORT')


if __name__=='__main__':unittest.main()
