"""Actual subprocess watchdog, real paths and key cleanup; no provider/SSH."""
import datetime,hashlib,json,pathlib,subprocess,sys,time,uuid
import capsule_binding as binding

def main():
    base=binding.EXPECTED_BASE
    folder=base/('native-create-cleanup-proof-'+uuid.uuid4().hex[:10]);folder.mkdir()
    old=binding.ROOT/'.local/rsg02/20261121T222247Z-5e023960/unused-native-preparation-local/native-create-f304f991-ba19-400b-85e6-334f6a06808c/active-review.json'
    review=json.loads(old.read_text())
    epoch=int(time.time());body=json.loads(review['body']);body['timestampMs']=str(epoch*1000)
    review.update(window_id=str(uuid.uuid4()),nonce=uuid.uuid4().hex,issued_epoch=epoch,expires_epoch=epoch+900,
      body=json.dumps(body,separators=(',',':'),sort_keys=True),temporary_key_sha256=hashlib.sha256(b'isolated-not-a-provider-key').hexdigest())
    review['request_sha256']=hashlib.sha256(review['body'].encode()).hexdigest()
    key=folder/'temporary-creation-envelope-key.dpapi';key.write_bytes(b'isolated-not-a-provider-key')
    (folder/'synthetic-review.json').write_text(json.dumps(review),encoding='utf-8')
    program="import sys,json,pathlib;sys.path.insert(0,sys.argv[1]);from capsule_binding import capsule;folder=pathlib.Path(sys.argv[2]);review=json.loads((folder/'synthetic-review.json').read_text());print(json.dumps(capsule.run_cleanup_watchdog(folder,review)),flush=True)"
    with (folder/'process.log').open('xb') as log:
        child=subprocess.Popen([sys.executable,'-c',program,str(binding.HERE),str(folder)],stdout=log,stderr=log)
        deadline=time.monotonic()+10
        try:
            while not (folder/'cleanup-heartbeat.json').exists():
                assert child.poll() is None,'Actual cleanup process exited before its heartbeat'
                assert time.monotonic()<deadline,'Actual cleanup heartbeat deadline exceeded'
                time.sleep(.05)
            heartbeat=json.loads((folder/'cleanup-heartbeat.json').read_text())
            assert heartbeat['window_id']==review['window_id'] and heartbeat['nonce']==review['nonce']
            assert heartbeat['expires_epoch']==review['expires_epoch'] and abs(time.time()-heartbeat['observed_epoch'])<3
            # Exercise real cleanup in a separate process without sleeping six
            # minutes or adjusting the host clock. The guard's clock injection
            # is its existing isolated test interface, never a live CLI bypass.
            key.unlink();assert child.wait(timeout=5)==0
        finally:
            if child.poll() is None:child.terminate();child.wait(timeout=5)
    expired=base/('native-create-expiry-proof-'+uuid.uuid4().hex[:10]);expired.mkdir();(expired/'temporary-creation-envelope-key.dpapi').write_bytes(b'isolated-not-a-provider-key')
    result=binding.capsule.run_cleanup_watchdog(expired,review,clock=lambda:review['expires_epoch'])
    assert result['status']=='PASS_LOCAL_ENVELOPE_KEY_CLOSED' and not (expired/'temporary-creation-envelope-key.dpapi').exists()
    outside=base.parent/('native-create-wrong-root-proof-'+uuid.uuid4().hex[:10]);outside.mkdir()
    unrelated=outside/'temporary-creation-envelope-key.dpapi';unrelated.write_bytes(b'isolated-not-a-provider-key')
    try:
        try:binding.capsule.run_cleanup_watchdog(outside,review)
        except ValueError:pass
        else:raise AssertionError('Wrong private root must be rejected')
        assert unrelated.read_bytes()==b'isolated-not-a-provider-key'
    finally:unrelated.unlink();outside.rmdir()
    relay_case=base/('native-create-relay-proof-'+uuid.uuid4().hex[:10]);relay_case.mkdir()
    (relay_case/'temporary-creation-envelope-key.dpapi').write_bytes(b'isolated-not-a-provider-key')
    (relay_case/'creation-capsule.json').write_bytes(b'{}')
    calls=[]
    try:binding.capsule.relay(relay_case,review,lambda *args:calls.append(args),unprotect=lambda *args:b'not-a-real-private-key')
    except ValueError:pass
    else:raise AssertionError('Malformed local authorization cannot dispatch')
    assert not calls and not (relay_case/'temporary-creation-envelope-key.dpapi').exists()
    assert (relay_case/'relay-once.json').exists()
    try:binding.capsule.relay(relay_case,review,lambda *args:calls.append(args))
    except ValueError:pass
    else:raise AssertionError('Consumed local relay may not repeat')
    assert not calls
    from cryptography.hazmat.primitives.asymmetric import rsa
    from cryptography.hazmat.primitives.serialization import Encoding,PrivateFormat,NoEncryption
    keypair=rsa.generate_private_key(public_exponent=65537,key_size=2048)
    der=keypair.private_bytes(Encoding.DER,PrivateFormat.PKCS8,NoEncryption())
    protected=binding.capsule.dpapi(der,True);protected_path=folder/'isolated-dpapi-key.dpapi';protected_path.write_bytes(protected)
    public=keypair.public_key().public_numbers();expected=hashlib.sha256((str(public.n)+':'+str(public.e)).encode()).hexdigest()
    dpapi_program="import sys,pathlib,hashlib;sys.path.insert(0,sys.argv[1]);from capsule_binding import capsule;from cryptography.hazmat.primitives.serialization import load_der_private_key;p=load_der_private_key(capsule.dpapi(pathlib.Path(sys.argv[2]).read_bytes(),False),password=None).public_key().public_numbers();assert hashlib.sha256((str(p.n)+':'+str(p.e)).encode()).hexdigest()==sys.argv[3];print('PASS_ISOLATED_DPAPI_CHILD_PUBLIC_KEY_BINDING')"
    try:
        dpapi_result=subprocess.run([sys.executable,'-c',dpapi_program,str(binding.HERE),str(protected_path),expected],capture_output=True,timeout=10)
        assert dpapi_result.returncode==0 and dpapi_result.stdout.strip()==b'PASS_ISOLATED_DPAPI_CHILD_PUBLIC_KEY_BINDING'
    finally:protected_path.unlink(missing_ok=True)
    artifact={'status':'PASS_ACTUAL_PRIVATE_CASE_WATCHDOG_SUBPROCESS_AND_EXPIRY','real_subprocess_heartbeat':True,
      'child_detects_key_removal':True,'expiry_deletes_only_temporary_key':True,'scope_base':str(base),
      'wrong_root_refused_without_touching_key':True,'malformed_relay_never_calls_dispatch':True,'local_relay_repeat_refused':True,
      'real_dpapi_cross_process_public_key_binding':True,'isolated_dpapi_test_key_removed':True,
      'capsule_source_sha256':hashlib.sha256((binding.HERE/'native_create_capsule.py').read_bytes()).hexdigest(),
      'synthetic_fixture_only':True,'provider_queries':0,'ssh_sessions':0,'wallet_created':False}
    with (folder/'result.json').open('x') as out:json.dump(artifact,out,indent=2)
    print(json.dumps({'status':artifact['status'],'result':str(folder/'result.json')}))
    return artifact

if __name__=='__main__':main()
