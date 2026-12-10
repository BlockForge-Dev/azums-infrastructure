"""Build only local images from an RSG-02 checkpoint; never deploys or pushes."""
from pathlib import Path
import argparse,json,os,shutil,subprocess,time
from rsg02_release import ROOT,ACCEPTED,sha,write,fingerprint
RUST='rust:1.94.1-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55'
NODE='node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9'
def main(folder,kind):
    folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
    checkpoint=folder/'checkpoint';ident=json.loads((folder/'checkpoint.json').read_text());files=ident['checkpoint_files_sha256']
    assert all(sha(checkpoint/n)==h for n,h in files.items()),'checkpoint changed'
    assert shutil.disk_usage(ROOT).free>8*2**30,'8 GiB free disk floor required'
    assert ident['git_archive_verified_files']==len(files)
    tag='azums-rsg02-'+kind+':'+ident['checkpoint_commit'][:12]
    args=['docker','buildx','build','--load','--network=none','--pull=false','--progress=plain','--platform=linux/amd64','-t',tag,'--build-arg','ACCEPTED_SOURCE='+ACCEPTED,'--build-arg','CHECKPOINT_COMMIT='+ident['checkpoint_commit']]
    if kind=='backend':
        vendor=ROOT/'.local/rsg02/vendor';assert (vendor/'ring/.cargo-checksum.json').is_file()
        checks={p.parent.name:sha(p) for p in sorted(vendor.glob('*/.cargo-checksum.json'))}
        write(folder/'cargo-vendor.json',{'checksums':checks,'fingerprint':fingerprint(checks),'cargo_lock_sha256':sha(checkpoint/'Cargo.lock'),'source':'Cargo.lock public registry; verified by Cargo; build network disabled'})
        args+=['--build-context','cargo_vendor='+str(vendor),'--build-arg','BUILD_BASE='+RUST,'--build-arg','BUILD_INPUTS='+ident['checkpoint_content_fingerprint'],'-f',str(checkpoint/'infra/rsg02/Dockerfile.backend'),str(checkpoint)]
    else:
        report=json.loads((folder/'frontend-artifact.json').read_text());assert report['source']==ident['checkpoint_commit']
        output=checkpoint/'.local/website-builds/rsg02/output'
        assert all(sha(output/n)==h for n,h in report['files'].items())
        context=folder/'presentation-context';context.mkdir(exist_ok=False);shutil.copytree(output,context/'output');(context/'tools').mkdir()
        for n in ['hosted-renderer.mjs','frontend-html-policy.mjs']:shutil.copyfile(checkpoint/'tools'/n,context/'tools'/n)
        args+=['--build-arg','NODE_BASE='+NODE,'-f',str(checkpoint/'infra/rsg02/Dockerfile.frontend'),str(context)]
    start=time.perf_counter()
    with (folder/(kind+'-image-build.log')).open('w',encoding='utf-8') as log:
        try:r=subprocess.run(args,stdout=log,stderr=log,timeout=2400);code=r.returncode
        except subprocess.TimeoutExpired:code=124
    result={'status':'BUILD_FAILED' if code else 'BUILT_PENDING_RUNTIME_VERIFICATION','command':args,'exit_code':code,'elapsed_seconds':round(time.perf_counter()-start,3),'source_commit':ident['checkpoint_commit'],'tag':tag,'dockerfile_sha256':sha(checkpoint/'infra/rsg02'/('Dockerfile.'+kind)),'build_network':'none','provider_requests':0,'vps_used':False,'pushed':False,'log_sha256':sha(folder/(kind+'-image-build.log'))}
    if not code:
        inspect=json.loads(subprocess.check_output(['docker','image','inspect',tag],text=True,timeout=30))[0]
        assert inspect['Config']['User'] not in ['', 'root', '0'], 'non-root runtime required'
        assert inspect['Os']=='linux' and inspect['Architecture']=='amd64'
        result.update(image_id=inspect['Id'],registry_digests=inspect.get('RepoDigests'),size_bytes=inspect['Size'],config={k:inspect['Config'].get(k) for k in ['User','Cmd','Entrypoint','Labels']})
        write(folder/(kind+'-image.json'),result)
        archive=folder/(kind+'-image.tar')
        try:
            subprocess.run(['docker','image','save','--platform','linux/amd64','--output',str(archive),tag],check=True,timeout=240)
            result.update(archive_status='PASS',archive_sha256=sha(archive),archive_bytes=archive.stat().st_size)
        except (subprocess.TimeoutExpired,subprocess.CalledProcessError):
            result.update(archive_status='FAIL_EXPORT_TIMEOUT_OR_ERROR',archive_sha256=None,archive_bytes=None)
    assert all(sha(checkpoint/n)==h for n,h in files.items()),'checkpoint changed'
    write(folder/(kind+'-image.json'),result);print(json.dumps(result),flush=True)
    if code:raise SystemExit(code)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=Path);p.add_argument('kind',choices=['backend','frontend']);a=p.parse_args();main(a.folder,a.kind)
