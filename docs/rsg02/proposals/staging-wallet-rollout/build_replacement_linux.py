"""Prepare a source-bound Linux artifact locally; no uploads or providers."""
import hashlib,io,json,re,shutil,subprocess,tarfile,time,uuid
import validate_replacement_local as gate

def main():
    root,base,source=gate.ROOT,gate.BASE,gate.SOURCE
    manifest=gate.manifest();fingerprint=gate.approved.f.fingerprint(manifest)
    accepted=json.loads((root/'docs/rsg02/preparation-replacement-local-result.json').read_text())
    assert accepted['status']=='PASS_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY' and accepted['source_sha256']==fingerprint
    assert shutil.disk_usage(root).free>8*2**30,'8 GiB local storage floor required'
    prior=base/('linux-'+fingerprint[:12])
    if prior.is_dir() and not any(prior.iterdir()):
        gate.approved.f.controller.save(prior/'resource-preflight-failed.json',{'status':'STOPPED_BEFORE_BUILD_DISPATCH',
            'reason':'less than 8 GiB free local storage','provider_requests':0,'ssh_sessions':0,'build_started':False})
    assert not any(json.loads(p.read_text()).get('status')=='BUILT_PENDING_RUNTIME_REVIEW' for p in base.glob('linux-*/result.json')),'Review an existing built artifact rather than rebuild'
    folder=base/('linux-'+fingerprint[:12]+'-'+uuid.uuid4().hex[:8]);folder.mkdir(exist_ok=False);gate.approved.f.backup.protect_private(folder)
    checkpoint=folder/'checkpoint';checkpoint.mkdir()
    for relative,digest in manifest.items():
        target=checkpoint/relative;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(source/relative,target)
        assert gate.approved.f.sha(target)==digest
    for name,text in {'.gitignore':'/target/\n/vendor/\n/private/\n**/node_modules/\n.output/\n.env*\n',
        '.dockerignore':'.git\ntarget\n.local\nprivate\nvendor\n**/node_modules\n**/.nitro\n**/.tanstack\n.env*\n',
        '.gitattributes':'* -text\n'}.items():(checkpoint/name).write_text(text,encoding='utf-8')
    def run(args,**kwargs):return subprocess.run(args,check=True,capture_output=True,timeout=kwargs.pop('timeout',120),**kwargs)
    for args in [['git','init','--quiet'],['git','config','core.autocrlf','false'],['git','add','-f','.']]:run(args,cwd=checkpoint)
    with (folder/'secret-scan.log').open('wb') as log:
        scan=subprocess.run(['python',str(checkpoint/'tools/secret_scan.py')],cwd=checkpoint,stdout=log,stderr=log,timeout=120)
    assert scan.returncode==0,'candidate secret scan failed; no artifact may be uploaded'
    run(['git','-c','user.name=Azums Local Candidate','-c','user.email=candidate@localhost.invalid','-c','commit.gpgsign=false',
        'commit','--quiet','-m','Local preparation-replacement release candidate; no deployment authority'],cwd=checkpoint)
    commit=run(['git','rev-parse','HEAD'],cwd=checkpoint).stdout.decode().strip()
    assert not run(['git','remote'],cwd=checkpoint).stdout.strip()
    raw=run(['git','archive','--format=tar','HEAD'],cwd=checkpoint).stdout
    with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
        archived={item.name:hashlib.sha256(archive.extractfile(item).read()).hexdigest() for item in archive if item.isfile()}
    assert all(archived[name]==digest for name,digest in manifest.items())
    gate.approved.f.controller.save(folder/'checkpoint.json',{'source_sha256':fingerprint,'source_hashes':manifest,
        'checkpoint_commit':commit,'build_inputs':archived,'root_git_changed':False,'no_remote':True})
    vendor=root/'.local/rsg02/vendor';assert (vendor/'ring/.cargo-checksum.json').is_file()
    rust='rust:1.94.1-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55'
    runtime='debian:bookworm-slim@sha256:99c0b25c46d0214d5a2091092e7908907dcaecd6a962cde0ac700acee222b6f3'
    for image in (rust,runtime):run(['docker','image','inspect',image],timeout=30)
    tag='azums-preparation-replacement:'+fingerprint[:12]
    args=['docker','buildx','build','--load','--network=none','--pull=false','--progress=plain','--platform=linux/amd64','-t',tag,
        '--build-context','cargo_vendor='+str(vendor),'--build-arg','BUILD_BASE='+rust,'--build-arg','ACCEPTED_SOURCE='+fingerprint,
        '--build-arg','CHECKPOINT_COMMIT='+commit,'--build-arg','BUILD_INPUTS='+gate.approved.f.fingerprint(archived),
        '-f',str(checkpoint/'infra/rsg02/Dockerfile.backend'),str(checkpoint)]
    gate.approved.f.controller.save(folder/'dispatch.json',{'status':'LOCAL_LINUX_BUILD_ONLY','source_sha256':fingerprint,
        'network':'none','provider_requests':0,'ssh_sessions':0,'deployed':False,'timeout_seconds':2400})
    print(json.dumps({'status':'LOCAL_LINUX_BUILD_STARTED','folder':str(folder)}),flush=True)
    start=time.monotonic()
    with (folder/'build.log').open('wb') as log:
        try:build=subprocess.run(args,cwd=root,stdout=log,stderr=log,timeout=2400);code=build.returncode
        except subprocess.TimeoutExpired:code=124
    result={'status':'BUILT_PENDING_RUNTIME_REVIEW' if code==0 else 'FAIL_LOCAL_LINUX_BUILD','exit_code':code,
        'source_sha256':fingerprint,'checkpoint_commit':commit,'seconds':round(time.monotonic()-start,3),
        'log_sha256':gate.approved.f.sha(folder/'build.log'),'provider_requests':0,'ssh_sessions':0,'deployed':False,
        'source_unchanged':gate.manifest()==manifest}
    if code==0:
        image=json.loads(run(['docker','image','inspect',tag],timeout=30).stdout)[0]
        assert image['Os']=='linux' and image['Architecture']=='amd64' and image['Config']['User']=='10001:10001'
        assert image['Config']['Labels']['com.azums.accepted-source']==fingerprint
        result.update(image_id=image['Id'],runtime_user=image['Config']['User'],tag=tag)
    gate.approved.f.controller.save(folder/'result.json',result)
    print(json.dumps(result),flush=True)
    assert code==0 and result['source_unchanged']

if __name__=='__main__':main()
