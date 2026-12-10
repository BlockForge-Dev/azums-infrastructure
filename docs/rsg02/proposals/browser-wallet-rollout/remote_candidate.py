"""Candidate-only Linux compile/portable packaging; never changes services.

Run this reviewed file on the approved staging host only through the root's
bounded pinned transport. Import/default execution is inert. No provider setting,
live database, compose operation, purchase, image pull or push is available here.
"""
from pathlib import Path
import argparse, hashlib, io, json, os, re, shutil, subprocess, sys, tarfile, time, uuid
from image_identity import verify_loaded

RUST='rust:1.94.1-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55'
DEBIAN='debian:bookworm-slim@sha256:99c0b25c46d0214d5a2091092e7908907dcaecd6a962cde0ac700acee222b6f3'
LIMITS={'cpus':'1','memory':'3g','memory_swap':'3g','pids_limit':'256','timeout_seconds':2400}
CLIENT_CONFIG=None
PUBLIC_IMAGES={RUST,DEBIAN,'node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9','postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'}
def sha(path):
    h=hashlib.sha256()
    with Path(path).open('rb') as source:
        for data in iter(lambda:source.read(1048576),b''):h.update(data)
    return h.hexdigest()
def canonical(value):return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(',',':')).encode()).hexdigest()
def save(path,value):
    with Path(path).open('x',encoding='utf-8') as stream:json.dump(value,stream,indent=2);stream.write('\n')
def command(args,**kwargs):
    # No ambient Docker remote context or application/provider credential enters.
    environment={k:v for k,v in os.environ.items() if k.upper() in {'PATH','HOME','LANG','LC_ALL','TMPDIR'}}
    environment.update(DOCKER_HOST='unix:///var/run/docker.sock')
    if CLIENT_CONFIG is not None:environment['DOCKER_CONFIG']=str(CLIENT_CONFIG)
    return subprocess.run(args,env=environment,capture_output=True,check=True,timeout=kwargs.pop('timeout',60),**kwargs)
def metadata(image):return json.loads(command(['docker','image','inspect',image]).stdout)[0]
def validate(folder):
    folder=folder.resolve();base=Path('/opt/azums/rsg02/browser-wallet-rollout')
    assert folder.is_relative_to(base) and folder!=base and not folder.is_symlink(),'exact new candidate root required'
    value=json.loads((folder/'manifest.json').read_text());assert value['schema_version']==76
    assert canonical(value['files_sha256'])==value['source_fingerprint']
    for name,digest in value['files_sha256'].items():
        path=folder/'source'/name
        assert path.resolve().is_relative_to(folder/'source') and not path.is_symlink() and sha(path)==digest,name
    actual=set()
    for path in (folder/'source').rglob('*'):
        if '__pycache__' in path.relative_to(folder/'source').parts:continue
        assert not path.is_symlink(),'unlisted source link denied'
        if path.is_file():actual.add(path.relative_to(folder/'source').as_posix())
    assert actual==set(value['files_sha256']),'unlisted/missing frozen source input'
    return value
def client_config(folder):
    global CLIENT_CONFIG
    CLIENT_CONFIG=folder/'docker-client';CLIENT_CONFIG.mkdir(mode=0o700,exist_ok=True)
    assert not any(CLIENT_CONFIG.iterdir()),'anonymous release-only Docker configuration required'
def cache_images(folder,images):
    """Public digest-only downloads; never logs in, purchases, or runs images."""
    folder=folder.resolve();base=Path('/opt/azums/rsg02/browser-wallet-rollout');assert folder.is_relative_to(base) and folder!=base and base.resolve()==base
    folder.mkdir(mode=0o700,parents=True,exist_ok=True);client_config(folder);facts=[]
    assert all(image in PUBLIC_IMAGES for image in images)
    for image in images:
        assert shutil.disk_usage(folder).free>8*2**30,'public image download storage floor'
        try:actual=metadata(image);cached=True
        except subprocess.CalledProcessError:
            log=folder/('public-image-pull-'+uuid.uuid4().hex[:8]+'.log')
            environment={k:v for k,v in os.environ.items() if k.upper() in {'PATH','HOME','LANG','LC_ALL','TMPDIR'}}
            environment.update(DOCKER_HOST='unix:///var/run/docker.sock',DOCKER_CONFIG=str(CLIENT_CONFIG))
            with log.open('xb') as output:
                result=subprocess.run(['docker','image','pull','--platform','linux/amd64',image],env=environment,stdout=output,stderr=subprocess.STDOUT,timeout=600)
            assert result.returncode==0,'pinned public image download failed; no automatic retry'
            actual=metadata(image);cached=False
        assert actual['Os']=='linux' and actual['Architecture']=='amd64'
        facts.append({'image':image,'image_id':actual['Id'],'already_cached':cached,'disk_free_bytes':shutil.disk_usage(folder).free})
    record={'status':'PASS_PINNED_PUBLIC_BUILD_IMAGE_CACHE','facts':facts,'provider_requests':0,'paid_purchases':0,'service_changes':0}
    save(folder/('image-cache-'+uuid.uuid4().hex[:8]+'.json'),record);print(json.dumps(record),flush=True)
def tar_entry(archive,name,data,mode=0o644):
    item=tarfile.TarInfo(name);item.size=len(data);item.mode=mode;item.uid=item.gid=10001;item.mtime=0
    archive.addfile(item,io.BytesIO(data))
def package_binary(base_archive,binary,destination,tag,source,role):
    """Pure Docker-save assembly. Never assumes OCI descriptor IDs are runnable."""
    assert not destination.exists() and binary.stat().st_size<128*2**20
    with tarfile.open(base_archive,'r:*') as old:
        manifests=json.load(old.extractfile('manifest.json'));assert len(manifests)==1
        manifest=manifests[0];config=json.load(old.extractfile(manifest['Config']))
        assert config['os']=='linux' and config['architecture']=='amd64'
        assert len(config['rootfs']['diff_ids'])==len(manifest['Layers'])
        layer_stream=io.BytesIO()
        with tarfile.open(fileobj=layer_stream,mode='w') as layer:
            tar_entry(layer,'usr/local/bin/azums-api',binary.read_bytes(),0o755)
        layer=layer_stream.getvalue();layer_sha=hashlib.sha256(layer).hexdigest();layer_name=layer_sha+'/layer.tar'
        flags=['AZUMS_NATIVE_WALLETS_ENABLED=false','AZUMS_BROWSER_WALLET_KEYS_ENABLED=false','AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED=false','AZUMS_PAYSTACK_ENABLED=false','AZUMS_LAB_ENABLED=false','AZUMS_SIGNER_FIXTURE_ENABLED=false']
        # Build config is fresh: preserve only immutable filesystem layers, not
        # inherited credentials, entrypoints, healthchecks, volumes or labels.
        config['config']={'User':'10001:10001','Env':['PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin',*flags],'Cmd':['azums-api'],'WorkingDir':'/','Labels':{'com.azums.source-sha256':source,'com.azums.schema':'76','com.azums.role':role}}
        config.pop('container_config',None);config['rootfs']['diff_ids'].append('sha256:'+layer_sha)
        config.setdefault('history',[]).append({'created':'2026-11-24T00:00:00Z','created_by':'verified schema76 API artifact; closed defaults'})
        raw=json.dumps(config,sort_keys=True,separators=(',',':')).encode();config_sha=hashlib.sha256(raw).hexdigest();config_name=config_sha+'.json'
        fresh={'Config':config_name,'RepoTags':[tag],'Layers':[*manifest['Layers'],layer_name]}
        with tarfile.open(destination,'x') as output:
            for name in manifest['Layers']:
                entry=old.getmember(name);assert entry.isfile()
                output.addfile(entry,old.extractfile(entry))
            tar_entry(output,layer_name,layer)
            tar_entry(output,config_name,raw)
            tar_entry(output,'manifest.json',json.dumps([fresh]).encode())
    return {'archive':str(destination),'archive_sha256':sha(destination),'archive_bytes':destination.stat().st_size,'config_digest':'sha256:'+config_sha,'api_binary_sha256':sha(binary),'source_fingerprint':source,'tag':tag,'role':role}
def build(folder,vendor,runtime_base):
    accepted=validate(folder);source=accepted['source_fingerprint'];vendor=vendor.resolve()
    client_config(folder)
    assert vendor.is_absolute() and (vendor/'ring/.cargo-checksum.json').is_file(),'curated public Cargo vendor required'
    assert not vendor.is_symlink() and not any(p.is_symlink() for p in vendor.rglob('*')),'vendor links denied'
    if vendor.is_relative_to(folder):
        vendor.chmod(0o755)
        for path in vendor.rglob('*'):path.chmod(0o755 if path.is_dir() else 0o644)
    assert re.fullmatch(r'sha256:[a-f0-9]{64}',runtime_base) or runtime_base==DEBIAN,'immutable reviewed runtime image required'
    rust_meta=metadata(RUST);base_meta=metadata(runtime_base)
    assert rust_meta['Os']==base_meta['Os']=='linux' and rust_meta['Architecture']==base_meta['Architecture']=='amd64'
    assert shutil.disk_usage(folder).free>8*2**30,'eight GiB candidate storage floor'
    work=folder/('backend-'+uuid.uuid4().hex[:10]);work.mkdir(mode=0o700)
    target=work/'target';target.mkdir();os.chown(target,10001,10001)
    # Source is a private newly uploaded copy, never a live application tree.
    for path in (folder/'source').rglob('*'):
        assert not path.is_symlink()
        path.chmod(0o755 if path.is_dir() else 0o644)
    (folder/'source').chmod(0o755)
    for path in [folder,folder.parent]:assert path.is_dir()
    name='azums-browser76-build-'+uuid.uuid4().hex[:10];label='com.azums.browser76.build'
    config=['--config','source.crates-io.replace-with="vendored-sources"','--config','source.vendored-sources.directory="/vendor"']
    common=['--release','--locked','--offline','-j','1','--config','profile.release.package.azums-identity.opt-level=1','--config','profile.release.package.azums-api.opt-level=1',*config]
    import shlex
    script='set -eu\nrustc --version\ncargo --version\n'+shlex.join(['cargo','test','-p','azums-providers','-p','azums-identity','--lib',*common])+'\n'+shlex.join(['cargo','tree','-p','azums-api','--edges','normal,build,features','--locked','--offline',*config])+' > /target/normal-features.txt\n! grep -q local-lab /target/normal-features.txt\n'+shlex.join(['cargo','build','-p','azums-api',*common])+'\n'
    args=['docker','run','--pull=never','--name',name,'--label',label+'='+source,'--network','none','--cpus','1','--memory','3g','--memory-swap','3g','--pids-limit','256','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--user','10001:10001','--tmpfs','/tmp:rw,size=256m,mode=1777','--mount','type=bind,source='+str(folder/'source')+',target=/source,readonly','--mount','type=bind,source='+str(vendor)+',target=/vendor,readonly','--mount','type=bind,source='+str(target)+',target=/target','-w','/source','-e','CARGO_HOME=/tmp/cargo','-e','CARGO_TARGET_DIR=/target','-e','CARGO_NET_OFFLINE=true','-e','RUST_MIN_STACK=33554432',RUST,'sh','-c',script]
    started=time.monotonic();status='FAIL_CANDIDATE_BUILD';result={'status':status,'limits':LIMITS,'provider_requests':0,'service_changes':0,'source_fingerprint':source};cleanup=None
    try:
        with (work/'build.log').open('xb') as log:
            completed=subprocess.run(args,stdout=log,stderr=subprocess.STDOUT,timeout=2400,env={**{k:v for k,v in os.environ.items() if k.upper() in {'PATH','HOME','LANG','LC_ALL','TMPDIR'}},'DOCKER_HOST':'unix:///var/run/docker.sock','DOCKER_CONFIG':str(CLIENT_CONFIG)})
        assert completed.returncode==0,'candidate compile/tests failed; private build log retained'
        identity=json.loads(command(['docker','inspect',name]).stdout)[0]
        host=identity['HostConfig'];assert host['Memory']==3*2**30 and host['NanoCpus']==1000000000 and host['NetworkMode']=='none' and host['ReadonlyRootfs']
        assert identity['State']['ExitCode']==0 and not identity['State']['OOMKilled']
        binary=target/'release/azums-api';assert binary.is_file()
        with binary.open('rb') as stream:header=stream.read(20)
        assert header[:6]==b'\x7fELF\x02\x01' and header[18:20]==b'\x3e\x00','actual x86_64 Linux ELF required'
        base_tar=work/'runtime-base.tar';command(['docker','image','save','--output',str(base_tar),runtime_base],timeout=180)
        artifacts=[]
        for role,tag in [('staging-browser-wallet','azums-browser-wallet76:'+source[:16]),('schema-compatible-closed-recovery','azums-browser-wallet76-closed:'+source[:16])]:
            destination=work/('closed-image.tar' if 'closed' in role else 'backend-image.tar')
            artifact=package_binary(base_tar,binary,destination,tag,source,role)
            command(['docker','image','load','--input',str(destination)],timeout=180)
            identity_dir=work/('identity-'+role);identity_dir.mkdir(mode=0o700)
            identity=verify_loaded(sys.modules[__name__],destination,tag,identity_dir,source,role,'10001:10001')
            assert identity['config_digest']==artifact['config_digest']
            artifact.update(identity);artifacts.append(artifact)
        assert validate(folder)==accepted
        result.update(status='PASS_CANDIDATE_LINUX_COMPILE_AND_PORTABLE_LOAD_PENDING_RUNTIME',artifacts=artifacts,runtime_base_image_id=base_meta['Id'],rust_image_id=rust_meta['Id'],vendor_checksums_sha256=canonical({str(p.relative_to(vendor)):sha(p) for p in sorted(vendor.glob('*/.cargo-checksum.json'))}),runtime_tested=False)
    finally:
        try:
            info=json.loads(command(['docker','inspect',name],timeout=15).stdout)[0]
            assert info['Config']['Labels'].get(label)==source
            command(['docker','rm','--force','--volumes',name],timeout=30);cleanup=0
        except subprocess.CalledProcessError:cleanup='container_absent_or_cleanup_failed'
        result.update(elapsed_seconds=round(time.monotonic()-started,3),cleanup=cleanup,build_log_sha256=sha(work/'build.log') if (work/'build.log').exists() else None)
        save(work/'result.json',result);print(json.dumps({'status':result['status'],'result':str(work/'result.json'),'provider_requests':0,'service_changes':0}),flush=True)
    assert result['status'].startswith('PASS_') and cleanup==0
    return result

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--execute',action='store_true');parser.add_argument('--folder',type=Path);parser.add_argument('--vendor',type=Path);parser.add_argument('--runtime-base',default=DEBIAN);parser.add_argument('--cache-public-images',action='store_true');args=parser.parse_args()
    if not args.execute:print(json.dumps({'status':'INERT_CANDIDATE_ONLY_LINUX_BUILD','limits':LIMITS,'provider_requests':0,'service_changes':0}))
    else:
        assert args.folder
        if args.cache_public_images:cache_images(args.folder,[RUST])
        else:
            assert args.vendor
            build(args.folder,args.vendor,args.runtime_base)
