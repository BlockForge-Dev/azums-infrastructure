"""One separately approved staging UI upload; no effects by default."""
import argparse,datetime,hashlib,json,pathlib,shlex,subprocess,threading
import foundation_execute as f
from recovery_install import LOADER
ROOT=f.ROOT;BASE=f.BASE;HERE=f.HERE
AUTH=ROOT/'docs/rsg02/wallet-ui-rollout-authorization.json'
REQUEST=ROOT/'docs/rsg02/WALLET-UI-ROLLOUT-APPROVAL.md'
INPUTS=ROOT/'docs/rsg02/wallet-ui-rollout-inputs.json'
ARTIFACT=BASE/'frontend-wallet-continuation/artifact-3bc69ac39e'
def verify():
    assert AUTH.is_file(),'Separate exact staging UI rollout approval required'
    a=json.loads(AUTH.read_text());assert a['status']=='APPROVED_EXACT_STAGING_UI_HANDOFF_ROLLOUT'
    assert f.sha(REQUEST)==a['request_sha256'] and f.sha(INPUTS)==a['inputs_manifest_sha256']
    inputs=json.loads(INPUTS.read_text());assert f.sha(INPUTS) in REQUEST.read_text()
    assert all(f.sha(ROOT/n)==h for n,h in inputs['controls'].items())
    assert f.fingerprint(f.sources())==f.adapter.SOURCE
    report=json.loads((ARTIFACT/'validation.json').read_text());assert report['status']=='PASS_LOCAL_ISOLATED_UI_BUILD_AND_IMAGE_STARTUP'
    assert f.sha(ARTIFACT/'ui-verified-oci.tar')==report['archive_sha256']
    expected=json.loads((ARTIFACT/'frontend-source-hashes.json').read_text())
    web=BASE/'frontend-wallet-continuation/web'
    assert f.fingerprint(expected)==report['frontend_source_sha256']
    assert all(f.sha(web/name)==digest for name,digest in expected.items())
    return a,report
def main(execute=False):
    if not execute:print(json.dumps({'status':'SEPARATE_STAGING_UI_APPROVAL_REQUIRED','ssh_sessions':0,'provider_requests':0}));return
    a,artifact=verify();remote=(HERE/'ui_service_spec.py').read_bytes()+b'\n'+(HERE/'ui_rollout_remote.py').read_bytes();compile(remote,'approved_two_service_ui_rollout','exec')
    folder=BASE/'ui-enrollment-staging-c78eaf2d3100';folder.mkdir();f.backup.protect_private(folder)
    f.controller.save(folder/'dispatch.json',{'status':'DISPATCHING_ONCE_NO_RETRY','approval_reference':a['approval_reference'],'request_sha256':a['request_sha256'],'maximum_ssh_sessions':1,'maximum_seconds':600,'provider_requests':0,'remote_sha256':hashlib.sha256(remote).hexdigest(),'frontend_source_sha256':artifact['frontend_source_sha256']})
    header={'source_sha256':artifact['frontend_source_sha256'],'archive_sha256':artifact['archive_sha256'],'archive_bytes':artifact['archive_bytes'],'image_manifest':artifact['manifest_digest']}
    p=subprocess.Popen(f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    out=[];err=[];caught=None
    def drain(stream,parts):
        for part in iter(lambda:stream.read(65536),b''):parts.append(part)
    threads=[threading.Thread(target=drain,args=(p.stdout,out),daemon=True),threading.Thread(target=drain,args=(p.stderr,err),daemon=True)]
    for thread in threads:thread.start()
    timer=threading.Timer(600,p.kill);timer.start()
    try:
        p.stdin.write(remote.hex().encode()+b'\n'+json.dumps(header).encode()+b'\n')
        with (ARTIFACT/'ui-verified-oci.tar').open('rb') as archive:
            for chunk in iter(lambda:archive.read(65536),b''):p.stdin.write(chunk)
        p.stdin.close();p.wait(timeout=600)
    except BaseException as error:caught=type(error).__name__
    finally:
        if p.poll() is None:p.kill();p.wait(timeout=5)
        timer.cancel()
        for thread in threads:thread.join(timeout=5)
        for stream in [p.stdin,p.stdout,p.stderr]:
            try:stream.close()
            except (BrokenPipeError,OSError):pass
        raw=b''.join(out);errors=b''.join(err)
        result={'status':'FAILED_OR_UNCERTAIN_NO_RETRY','exit_code':p.returncode,'failure_type':caught,'stdout_sha256':hashlib.sha256(raw).hexdigest(),'stderr_sha256':hashlib.sha256(errors).hexdigest(),'provider_requests':0}
        try:
            assert len(raw)<=100000;result['result']=json.loads(raw)
            if p.returncode==0 and result['result']['status']=='PASS_TWO_STAGING_UI_SERVICES_UPDATED':result['status']='PASS_APPROVED_STAGING_UI_HANDOFF_ROLLOUT'
        except (ValueError,TypeError,AssertionError):pass
        f.controller.save(folder/'result.json',result);print(json.dumps(result),flush=True)
    assert result['status']=='PASS_APPROVED_STAGING_UI_HANDOFF_ROLLOUT','No automatic retry; inspect the saved result'
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--execute',action='store_true');main(p.parse_args().execute)
