"""Freeze complete schema76 release inputs locally; never builds/deploys."""
import argparse, datetime, json, re, shutil, subprocess, sys, uuid
from pathlib import Path
from common import ROOT,HERE,SCHEMA,sha,save,fingerprint,private

SKIP={'.git','.local','node_modules','target','.output','.nitro','.tanstack','__pycache__','.pytest_cache'}
SECRET={'private','secrets','.aws','.codex','.agents'}
ROOT_FILES=('Cargo.toml','Cargo.lock','.dockerignore')
TREES=('crates','apps','sdk','migrations','docs/contracts','infra/rsg02','tests/fixtures/legacy-web','docs/rsg02/proposals/browser-wallet-rollout','docs/rsg02/proposals/browser-wallet-operator')

def allowed(relative):
    parts=Path(relative).parts
    return not any(p in SKIP or p in SECRET or p.startswith('.env') for p in parts) and Path(relative).suffix.lower() not in {'.pem','.key','.pfx','.p12','.dump','.azenc','.dpapi','.log'}

def inventory():
    names=set(ROOT_FILES)
    for tree in TREES:
        for path in (ROOT/tree).rglob('*'):
            name=path.relative_to(ROOT).as_posix()
            if not allowed(name):continue
            assert not path.is_symlink(),'symbolic source input denied: '+name
            if path.is_file():names.add(name)
    for tool in ['secret_scan.py','hosted-renderer.mjs','frontend-html-policy.mjs','rsg02_frontend_runtime.mjs','rsg02_encrypted_backup.py','rsg01_baseline.py','rsg02_release.py']:
        names.add('tools/'+tool)
    # Close literal compile-time includes, including assets outside broad trees.
    changed=True
    while changed:
        changed=False
        for name in list(names):
            if not name.endswith('.rs'):continue
            text=(ROOT/name).read_text(encoding='utf-8')
            for match in re.finditer(r'include_(?:str|bytes)!\s*\(\s*"([^"]+)"',text):
                path=((ROOT/name).parent/match[1]).resolve()
                assert path.is_relative_to(ROOT) and path.is_file() and not path.is_symlink()
                child=path.relative_to(ROOT).as_posix();assert allowed(child),'secret/excluded literal include: '+child
                if child not in names:names.add(child);changed=True
    for name in names:assert (ROOT/name).is_file() and allowed(name),name
    required=['apps/api/src/main.rs','apps/worker/src/main.rs','apps/web/package.json','apps/web/bun.lock','tools/hosted-renderer.mjs','tools/frontend-html-policy.mjs']
    assert all(name in names for name in required),'incomplete workspace/frontend input capture'
    migrations=sorted(n for n in names if n.startswith('migrations/') and n.endswith('.sql'))
    assert [int(Path(n).name.split('_')[0]) for n in migrations]==list(range(1,SCHEMA+1)),'schema76 source not ready'
    assert any('76,' in line for line in (ROOT/'crates/platform/src/lib.rs').read_text(encoding='utf-8').splitlines()),'schema76 not registered'
    return {name:sha(ROOT/name) for name in sorted(names)}

def main(execute=False):
    if not execute:
        print(json.dumps({'status':'INERT_LOCAL_SOURCE_CAPTURE','schema_expected':SCHEMA,'provider_requests':0,'vps_sessions':0}));return
    files=inventory();folder=ROOT/'.local/rsg02'/('browser-wallet-rollout-'+datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%SZ')+'-'+uuid.uuid4().hex[:8])
    folder.mkdir();private(folder);source=folder/'source';source.mkdir()
    for name,digest in files.items():
        target=source/name;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(ROOT/name,target);assert sha(target)==digest
    assert inventory()==files,'source changed while freezing; discard no evidence, capture a new candidate'
    subprocess.run(['git','init','--quiet'],cwd=source,check=True,capture_output=True,timeout=20)
    subprocess.run(['git','config','core.autocrlf','false'],cwd=source,check=True,capture_output=True,timeout=10)
    (source/'.git/info/attributes').write_text('* -text -filter\n',encoding='utf-8')
    paths=folder/'source-paths.nul';paths.write_bytes(b''.join(name.encode()+b'\0' for name in files))
    subprocess.run(['git','add','-f','--pathspec-from-file='+str(paths),'--pathspec-file-nul'],cwd=source,check=True,capture_output=True,timeout=60)
    with (folder/'secret-scan.log').open('xb') as log:
        scan=subprocess.run([sys.executable,str(source/'tools/secret_scan.py')],cwd=source,stdout=log,stderr=subprocess.STDOUT,timeout=90)
    assert scan.returncode==0,'frozen source secret scan failed; private diagnostics retained, no deployable manifest'
    assert all(sha(source/name)==digest for name,digest in files.items())
    value={'status':'FROZEN_LOCAL_SCHEMA76_SOURCE','schema_version':SCHEMA,'files_sha256':files,'source_fingerprint':fingerprint(files),'source_files':len(files),'provider_requests':0,'vps_sessions':0,'deployed':False,'pushed':False,'secret_scan_passed':True,'secret_scan_log_sha256':sha(folder/'secret-scan.log'),'secrets_captured':False}
    save(folder/'manifest.json',value);print(json.dumps({'status':value['status'],'folder':str(folder),'source_files':len(files),'source_fingerprint':value['source_fingerprint']}))

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--execute',action='store_true');main(parser.parse_args().execute)
