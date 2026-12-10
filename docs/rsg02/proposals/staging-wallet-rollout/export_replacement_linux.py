"""Export and verify the already-built local candidate, without network use."""
import hashlib,io,json,subprocess,tarfile,time
from pathlib import Path
import validate_replacement_local as gate

def main(folder):
    folder=folder.resolve();assert folder.is_relative_to(gate.BASE)
    result=json.loads((folder/'result.json').read_text());checkpoint=json.loads((folder/'checkpoint.json').read_text())
    assert result['status']=='BUILT_PENDING_RUNTIME_REVIEW' and result['source_unchanged']
    assert result['source_sha256']==gate.approved.f.fingerprint(gate.manifest())
    assert all(gate.approved.f.sha(folder/'checkpoint'/name)==digest for name,digest in checkpoint['build_inputs'].items())
    archive=folder/'backend-verified-oci.tar';assert not archive.exists()
    args=['docker','buildx','build','--provenance=false','--output','type=oci,dest='+str(archive),
        '--network=none','--pull=false','--progress=plain','--platform=linux/amd64','-t',result['tag'],
        '--build-context','cargo_vendor='+str(gate.ROOT/'.local/rsg02/vendor'),
        '--build-arg','BUILD_BASE=rust:1.94.1-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55',
        '--build-arg','ACCEPTED_SOURCE='+result['source_sha256'],'--build-arg','CHECKPOINT_COMMIT='+result['checkpoint_commit'],
        '--build-arg','BUILD_INPUTS='+gate.approved.f.fingerprint(checkpoint['build_inputs']),
        '-f',str(folder/'checkpoint/infra/rsg02/Dockerfile.backend'),str(folder/'checkpoint')]
    gate.approved.f.controller.save(folder/'export-dispatch.json',{'provider_requests':0,'network':'none','source_sha256':result['source_sha256']})
    with (folder/'export.log').open('wb') as log:
        exported=subprocess.run(args,stdout=log,stderr=log,timeout=300)
    assert exported.returncode==0,'preserve failed export, never upload a partial archive'
    verified={};binary=None
    with tarfile.open(archive) as tar:
        index=json.load(tar.extractfile('index.json'));assert len(index['manifests'])==1
        def blob(entry):
            data=tar.extractfile('blobs/sha256/'+entry['digest'].split(':')[1]).read()
            assert len(data)==entry['size'] and 'sha256:'+hashlib.sha256(data).hexdigest()==entry['digest']
            verified[entry['digest']]=len(data);return data
        manifest=json.loads(blob(index['manifests'][0]));config=json.loads(blob(manifest['config']))
        assert config['os']=='linux' and config['architecture']=='amd64' and config['config']['User']=='10001:10001'
        assert config['config']['Labels']['com.azums.accepted-source']==result['source_sha256']
        assert config['config']['Labels']['org.opencontainers.image.revision']==result['checkpoint_commit']
        for layer in manifest['layers']:
            with tarfile.open(fileobj=io.BytesIO(blob(layer))) as files:
                for entry in files:
                    if entry.name.removeprefix('./')=='usr/local/bin/azums-api' and entry.isfile():binary=files.extractfile(entry).read()
    assert binary and binary[:4]==b'\x7fELF'
    # Verify the local runtime load against the separately verified OCI config.
    image=json.loads(subprocess.check_output(['docker','image','inspect',result['image_id']],timeout=30))[0]
    assert image['Config']['Labels']['com.azums.accepted-source']==result['source_sha256']
    assert image['RootFS']['Layers']==config['rootfs']['diff_ids']
    report={**result,'status':'BUILT_PENDING_RUNTIME_AND_FINAL_ACCEPTANCE',
        'archive':archive.relative_to(gate.ROOT).as_posix(),'archive_sha256':gate.approved.f.sha(archive),
        'archive_bytes':archive.stat().st_size,'oci_manifest_digest':index['manifests'][0]['digest'],
        'oci_config_digest':manifest['config']['digest'],'verified_oci_blobs':len(verified),
        'linux_binary_sha256':hashlib.sha256(binary).hexdigest(),'uploaded':False,'deployed':False,
        'provider_requests':0,'ssh_sessions':0}
    gate.approved.f.controller.save(folder/'release-image.json',report)
    print(json.dumps(report),flush=True)

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser();parser.add_argument('folder',type=Path);main(parser.parse_args().folder)
