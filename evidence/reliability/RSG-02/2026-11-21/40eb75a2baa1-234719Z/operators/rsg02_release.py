"""RSG-02 local source checkpoint. Never deploys, pushes or contacts providers."""
from pathlib import Path
import argparse,datetime,hashlib,io,json,os,re,shutil,subprocess,sys,tarfile,uuid,zipfile
ROOT=Path(__file__).resolve().parents[1]
ACCEPTED='56d13ddd2f251780e6374ea4fcada4b8ed8bcdab08aff2f04d57a30ce980faa0'
PACKET=ROOT/'evidence/reliability/RSG-01/2026-11-21'/ACCEPTED[:16]

def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def write(path,data):path.write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8')
def fingerprint(data):return hashlib.sha256(json.dumps(data,sort_keys=True,separators=(',',':')).encode()).hexdigest()

def capture():
    from rsg01_baseline import protect_private
    accepted=json.loads((PACKET/'source-hashes.json').read_text(encoding='utf-8'))
    report=json.loads((PACKET/'validation.json').read_text(encoding='utf-8'))
    index=json.loads((PACKET/'index.json').read_text(encoding='utf-8'))
    assert fingerprint(accepted)==ACCEPTED and len(accepted)==829
    assert report['status']=='PASS_SCOPED_LOCAL_CLOSURE'
    assert sha(PACKET/'index.json')==(PACKET/'index.sha256').read_text().split()[0]
    assert all(sha(PACKET/name)==digest for name,digest in index.items())
    assert all((ROOT/name).is_file() and sha(ROOT/name)==digest for name,digest in accepted.items()),'accepted source changed'
    archive=ROOT/report['source_archive'];assert sha(archive)==report['source_archive_sha256']
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None and all(hashlib.sha256(z.read(n)).hexdigest()==h for n,h in accepted.items())
    folder=ROOT/'.local/rsg02'/(datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%SZ')+'-'+uuid.uuid4().hex[:8])
    folder.mkdir(parents=True);protect_private(folder)
    checkpoint=folder/'checkpoint';checkpoint.mkdir()
    supplement={}
    for name in accepted:
        if not name.endswith('.rs'):continue
        text=(ROOT/name).read_text(encoding='utf-8')
        for m in re.finditer(r'include_(?:str|bytes)!\s*\(\s*"([^"]+)"',text):
            path=((ROOT/name).parent/m.group(1)).resolve();assert path.is_relative_to(ROOT)
            relative=path.relative_to(ROOT).as_posix();assert path.is_file(),relative
            if relative not in accepted:supplement[relative]=sha(path)
    controls={n:sha(ROOT/n) for n in ['infra/rsg02/Dockerfile.backend','infra/rsg02/Dockerfile.frontend','tools/rsg02_release.py','tools/rsg02_validate.py','tools/rsg02_build.py']}
    payload={**accepted,**supplement,**controls}
    for name,digest in payload.items():
        dest=checkpoint/name;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(ROOT/name,dest)
        assert sha(dest)==digest
    (checkpoint/'.gitignore').write_text('/target/\n/vendor/\n/private/\n**/node_modules/\n.output/\n.env*\n',encoding='utf-8')
    (checkpoint/'.dockerignore').write_text('.git\ntarget\n.local\nprivate\nvendor\n**/node_modules\n**/.nitro\n**/.tanstack\n.env*\n',encoding='utf-8')
    (checkpoint/'.gitattributes').write_text('* -text\n',encoding='utf-8')
    review={'status':'PASS_ACCEPTED_SOURCE_AND_LITERAL_BUILD_INPUT_REVIEW','accepted_source_sha256':ACCEPTED,'accepted_files_verified':829,'prior_packet_artifacts_verified':len(index),'base_commit':report['base_commit'],'application_changes':[],'supplemental_compile_time_inputs':supplement,'release_control_inputs':controls,'payload_sha256':payload,'payload_fingerprint':fingerprint(payload),'review':'Accepted application files byte-identical; literal embedded legacy assets separately recorded; SDK outputs already in accepted manifest. Packaging adds no signing, billing, custody, tenant or state-machine change.','reproducibility_limits':['Random Git checkpoint timestamp affects commit ID.','Literal includes are enumerated; Linux compiler/build and staged runtime checks remain required.','Image identity/compiled frontend output are measured; bit-for-bit multi-host reproducibility is not asserted.'],'deployment_authorized':False,'provider_requests':0,'pushed':False}
    write(checkpoint/'rsg02-release-inputs.json',review);write(folder/'source-review.json',review)
    with (folder/'working-tree-before.txt').open('w',encoding='utf-8') as log:subprocess.run(['git','status','--porcelain=v1','--untracked-files=all'],cwd=ROOT,stdout=log,check=True)
    subprocess.run(['git','init','--quiet'],cwd=checkpoint,check=True)
    subprocess.run(['git','config','core.autocrlf','false'],cwd=checkpoint,check=True)
    paths=[*payload,'.gitignore','.dockerignore','.gitattributes','rsg02-release-inputs.json']
    pathspec=folder/'checkpoint-paths';pathspec.write_bytes(b''.join(n.encode()+b'\0' for n in paths))
    with (folder/'checkpoint-add.log').open('w',encoding='utf-8') as log:subprocess.run(['git','add','-f','--pathspec-from-file='+str(pathspec),'--pathspec-file-nul'],cwd=checkpoint,stdout=log,stderr=log,check=True)
    with (folder/'checkpoint-secret-scan.log').open('w',encoding='utf-8') as log:subprocess.run([sys.executable,str(checkpoint/'tools/secret_scan.py')],cwd=checkpoint,stdout=log,stderr=log,check=True)
    with (folder/'checkpoint-review.diff').open('w',encoding='utf-8') as log:subprocess.run(['git','diff','--cached','--stat'],cwd=checkpoint,stdout=log,check=True)
    subprocess.run(['git','-c','user.name=Azums Local Release Checkpoint','-c','user.email=release-checkpoint@localhost.invalid','-c','commit.gpgsign=false','commit','--quiet','-m','RSG-02 checkpoint of accepted RSG-01 source with explicit build inputs'],cwd=checkpoint,check=True)
    commit=subprocess.check_output(['git','rev-parse','HEAD'],cwd=checkpoint,text=True).strip()
    assert not subprocess.check_output(['git','status','--porcelain'],cwd=checkpoint,text=True).strip()
    assert not subprocess.check_output(['git','remote'],cwd=checkpoint,text=True).strip()
    bundle=folder/'checkpoint.bundle';subprocess.run(['git','bundle','create',str(bundle),'HEAD'],cwd=checkpoint,check=True,capture_output=True)
    files={p.relative_to(checkpoint).as_posix():sha(p) for p in checkpoint.rglob('*') if p.is_file() and '.git' not in p.relative_to(checkpoint).parts}
    assert set(files)==set(paths)
    archive_bytes=subprocess.check_output(['git','archive','--format=tar','HEAD'],cwd=checkpoint)
    with tarfile.open(fileobj=io.BytesIO(archive_bytes),mode='r:') as tar:
        blobs={m.name:hashlib.sha256(tar.extractfile(m).read()).hexdigest() for m in tar if m.isfile()}
    assert blobs==files,'Git checkpoint differs from accepted bytes'
    subprocess.run(['git','bundle','verify',str(bundle)],cwd=checkpoint,check=True,capture_output=True)
    result={'status':'PASS_REVIEWED_LOCAL_CHECKPOINT','folder':str(folder.relative_to(ROOT)),'checkpoint_commit':commit,'checkpoint_bundle_sha256':sha(bundle),'git_archive_verified_files':len(blobs),'accepted_source_sha256':ACCEPTED,'accepted_source_files':829,'supplemental_compile_time_files':len(supplement),'checkpoint_files_sha256':files,'checkpoint_content_fingerprint':fingerprint(files),'images_built':False,'deployment_authorized':False,'provider_requests':0,'pushed':False}
    write(folder/'checkpoint.json',result)
    print(json.dumps({k:v for k,v in result.items() if k!='checkpoint_files_sha256'},indent=2),flush=True)
    return folder

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('operation',choices=['capture']);a=p.parse_args();capture()
