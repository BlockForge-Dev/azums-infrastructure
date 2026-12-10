"""Checkpoint reviewed RSG-02 operators/reports on the local application checkpoint."""
from pathlib import Path
import argparse,hashlib,io,json,shutil,subprocess,sys,tarfile
from rsg02_release import ROOT,PACKET,sha,write,fingerprint
def main(folder):
    folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
    application=json.loads((folder/'checkpoint.json').read_text());source=folder/'checkpoint';dest=folder/'reviewed-handoff'
    assert all(sha(source/n)==h for n,h in application['checkpoint_files_sha256'].items())
    if not dest.exists():
        subprocess.run(['git','clone','--quiet','--no-hardlinks','--no-checkout',str(source),str(dest)],check=True,capture_output=True)
        subprocess.run(['git','config','core.autocrlf','false'],cwd=dest,check=True)
        subprocess.run(['git','checkout','--quiet',application['checkpoint_commit']],cwd=dest,check=True,capture_output=True)
        subprocess.run(['git','remote','remove','origin'],cwd=dest,check=True)
    else:
        assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=dest,text=True).strip()==application['checkpoint_commit'],'already committed handoff must remain unchanged'
        assert not subprocess.check_output(['git','remote'],cwd=dest,text=True).strip()
    overlays=[*sorted((ROOT/'tools').glob('rsg02_*.*')),*sorted((ROOT/'infra/rsg02').glob('*')),*sorted((ROOT/'docs/rsg02').glob('*.md'))]
    overlays=[p for p in overlays if p.is_file()]
    for p in overlays:
        target=dest/p.relative_to(ROOT);target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(p,target)
    accepted=json.loads((PACKET/'source-hashes.json').read_text());review=json.loads((folder/'source-review.json').read_text())
    inputs={**accepted,**review['supplemental_compile_time_inputs']}
    assert all(sha(dest/n)==h and sha(ROOT/n)==h for n,h in inputs.items()),'application/embedded input changed'
    paths=[p.relative_to(ROOT).as_posix() for p in overlays]
    pathspec=folder/'handoff-paths';pathspec.write_bytes(b''.join(n.encode()+b'\0' for n in paths))
    subprocess.run(['git','add','-f','--pathspec-from-file='+str(pathspec),'--pathspec-file-nul'],cwd=dest,check=True,capture_output=True)
    with (folder/'handoff-secret-scan.log').open('w',encoding='utf-8') as log:subprocess.run([sys.executable,str(dest/'tools/secret_scan.py')],cwd=dest,stdout=log,stderr=log,check=True)
    with (folder/'handoff-review-stat.txt').open('w',encoding='utf-8') as log:subprocess.run(['git','diff','--cached','--stat'],cwd=dest,stdout=log,check=True)
    subprocess.run(['git','-c','user.name=Azums Local Release Checkpoint','-c','user.email=release-checkpoint@localhost.invalid','-c','commit.gpgsign=false','commit','--quiet','-m','RSG-02 reviewed release operators and acceptance reports; application unchanged'],cwd=dest,check=True,capture_output=True)
    commit=subprocess.check_output(['git','rev-parse','HEAD'],cwd=dest,text=True).strip()
    assert subprocess.check_output(['git','rev-parse','HEAD^'],cwd=dest,text=True).strip()==application['checkpoint_commit']
    assert not subprocess.check_output(['git','status','--porcelain'],cwd=dest,text=True).strip()
    assert not subprocess.check_output(['git','remote'],cwd=dest,text=True).strip()
    raw=subprocess.check_output(['git','archive','HEAD'],cwd=dest)
    with tarfile.open(fileobj=io.BytesIO(raw),mode='r:') as tar:
        blobs={m.name:hashlib.sha256(tar.extractfile(m).read()).hexdigest() for m in tar if m.isfile()}
    assert all(sha(dest/n)==h for n,h in blobs.items())
    assert all(blobs[n]==h for n,h in inputs.items())
    bundle=folder/'reviewed-handoff.bundle';subprocess.run(['git','bundle','create',str(bundle),'HEAD'],cwd=dest,check=True,capture_output=True)
    subprocess.run(['git','bundle','verify',str(bundle)],cwd=dest,check=True,capture_output=True)
    result={'status':'PASS_REVIEWED_LOCAL_HANDOFF_CHECKPOINT','commit':commit,'parent_application_build_commit':application['checkpoint_commit'],'bundle_sha256':sha(bundle),'application_and_embedded_files_unchanged':len(inputs),'archive_verified_files':len(blobs),'files_sha256':blobs,'content_fingerprint':fingerprint(blobs),'scope':'Operator/test-harness/report changes only; images retain the actual application-build parent identity. Financial application source byte-identical.','source_root_git_modified':False,'remote_configured':False,'pushed':False,'provider_requests':0}
    write(folder/'handoff-checkpoint.json',result);print(json.dumps({k:v for k,v in result.items() if k!='files_sha256'},indent=2))
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=Path);main(p.parse_args().folder)
