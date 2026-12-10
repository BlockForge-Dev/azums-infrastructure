"""Build/export a verified candidate through BuildKit OCI, avoiding Docker save."""
from pathlib import Path
import argparse,io,json,shutil,subprocess,tarfile,time
from rsg02_release import ROOT,sha,write
from rsg02_build import NODE,RUST
def main(folder,kind):
    folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
    ident=json.loads((folder/'checkpoint.json').read_text());checkpoint=folder/'checkpoint'
    assert all(sha(checkpoint/n)==h for n,h in ident['checkpoint_files_sha256'].items())
    assert shutil.disk_usage(ROOT).free>8*2**30,'8 GiB local disk floor'
    archive=folder/(kind+'-oci.tar');assert not archive.exists(),'preserve existing verified/partial archive'
    tag='azums-rsg02-'+kind+':'+ident['checkpoint_commit'][:12]
    args=['docker','buildx','build','--network=none','--pull=false','--progress=plain','--platform=linux/amd64','--provenance=false','-t',tag,'--output','type=oci,dest='+str(archive),'--build-arg','ACCEPTED_SOURCE='+ident['accepted_source_sha256'],'--build-arg','CHECKPOINT_COMMIT='+ident['checkpoint_commit']]
    if kind=='backend':
        context=folder/'backend-oci-context';context.mkdir(exist_ok=False)
        # Only frozen inputs, never generated web caches/output or local secrets.
        for name,digest in ident['checkpoint_files_sha256'].items():
            dest=context/name;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(checkpoint/name,dest);assert sha(dest)==digest
        args+=['--build-context','cargo_vendor='+str(ROOT/'.local/rsg02/vendor'),'--build-arg','BUILD_BASE='+RUST,'--build-arg','BUILD_INPUTS='+ident['checkpoint_content_fingerprint']]
    else:
        context=folder/'presentation-context';assert context.is_dir()
        args+=['--build-arg','NODE_BASE='+NODE]
    args+=['-f',str(checkpoint/'infra/rsg02'/('Dockerfile.'+kind)),str(context)]
    start=time.perf_counter()
    with (folder/(kind+'-oci-export.log')).open('w',encoding='utf-8') as log:
        try:r=subprocess.run(args,stdout=log,stderr=log,timeout=3600);code=r.returncode
        except subprocess.TimeoutExpired:code=124
    result={'status':'FAIL_BUILD_OR_EXPORT' if code else 'EXPORTED_PENDING_READBACK','command':args,'elapsed_seconds':round(time.perf_counter()-start,3),'exit_code':code,'source_commit':ident['checkpoint_commit'],'provider_requests':0,'vps_used':False,'pushed':False,'log_sha256':sha(folder/(kind+'-oci-export.log'))}
    if code:
        write(folder/(kind+'-oci-validation.json'),result);print(json.dumps(result));raise SystemExit(code)
    with tarfile.open(archive,'r') as tar:
        index=json.load(tar.extractfile('index.json'));verified={}
        def blob(d):
            raw=tar.extractfile('blobs/sha256/'+d['digest'].split(':')[1]).read()
            assert 'sha256:'+__import__('hashlib').sha256(raw).hexdigest()==d['digest'] and len(raw)==d['size']
            verified[d['digest']]=len(raw);return raw
        manifest=json.loads(blob(index['manifests'][0]));config=json.loads(blob(manifest['config']))
        api_sha=None;unexpected=[]
        for layer in manifest['layers']:
            raw=blob(layer)
            if kind=='backend':
                with tarfile.open(fileobj=io.BytesIO(raw),mode='r:*') as fs:
                    for entry in fs:
                        name=entry.name.lstrip('./')
                        if entry.isfile() and name=='usr/local/bin/azums-api':api_sha=__import__('hashlib').sha256(fs.extractfile(entry).read()).hexdigest()
                        if entry.isfile() and Path(name).name in ['azums-worker','azums-indexer','azums-simulator','azums-lab','azums-signer-fixture']:unexpected.append(name)
        assert config['config']['Labels']['org.opencontainers.image.revision']==ident['checkpoint_commit']
        assert config['config']['Labels']['com.azums.accepted-source']==ident['accepted_source_sha256']
        assert config['config']['User'] not in ['', 'root','0']
        if kind=='backend':assert api_sha and not unexpected
    result.update(status='PASS_OCI_DESCRIPTOR_AND_BLOB_READBACK',archive_sha256=sha(archive),archive_bytes=archive.stat().st_size,oci_manifest_digest=index['manifests'][0]['digest'],oci_config_digest=manifest['config']['digest'],blobs_verified=len(verified),all_layer_digests_verified=True,backend_api_binary_sha256=api_sha,unexpected_fixture_binaries=unexpected)
    write(folder/(kind+'-oci-validation.json'),result)
    # Import the exact verified artifact into the local daemon for runtime tests.
    with (folder/(kind+'-oci-import.log')).open('w',encoding='utf-8') as log:
        subprocess.run(['docker','load','--input',str(archive)],stdout=log,stderr=log,check=True,timeout=180)
    inspect=json.loads(subprocess.check_output(['docker','image','inspect',tag],text=True,timeout=30))[0]
    write(folder/(kind+'-image.json'),{'status':'BUILT_FROM_VERIFIED_OCI_PENDING_RUNTIME','exit_code':0,'source_commit':ident['checkpoint_commit'],'image_id':inspect['Id'],'tag':tag,'archive_sha256':result['archive_sha256'],'oci_manifest_digest':result['oci_manifest_digest'],'size_bytes':inspect['Size'],'registry_published':False,'provider_requests':0,'vps_used':False,'pushed':False})
    assert all(sha(checkpoint/n)==h for n,h in ident['checkpoint_files_sha256'].items())
    print(json.dumps(result,indent=2),flush=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=Path);p.add_argument('kind',choices=['backend','frontend']);a=p.parse_args();main(a.folder,a.kind)
