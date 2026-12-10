"""Prepare an isolated application renderer and existing Rust source for Hostinger.

No secrets, database contents, provider sessions or live credentials enter the archive.
Does not deploy, change DNS, or enable production.
"""
from pathlib import Path
from datetime import datetime, timezone
import hashlib
import json
import os
import shutil
import subprocess
import uuid
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    name = 'sandbox_' + datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ') + '_' + uuid.uuid4().hex[:8]
    folder = ROOT / '.local/website-builds' / name
    folder.mkdir(parents=True)
    output = folder / 'output'
    allowed = {'PATH','SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE'}
    env = {k:v for k,v in os.environ.items() if k.upper() in allowed}
    env.update(CI='true',AZUMS_WEB_OUTPUT_DIR=str(output),VITE_AZUMS_WEBSITE_ONLY='false',VITE_AZUMS_HOSTED_PILOT='true',VITE_AZUMS_PILOT_EMAIL='support@getazums.com')
    app = ROOT / 'apps/web'
    with (folder / 'build.log').open('w',encoding='utf-8') as log:
        subprocess.run(['node',str(app/'node_modules/vite/bin/vite.js'),'build'],cwd=app,env=env,stdout=log,stderr=log,check=True)
    assert (output/'server/index.mjs').is_file()
    package = folder/'release'
    renderer = package/'renderer'
    renderer.mkdir(parents=True)
    shutil.copytree(output,renderer/'output')
    (renderer/'tools').mkdir()
    for tool in ['hosted-renderer.mjs','frontend-html-policy.mjs']:
        shutil.copyfile(ROOT/'tools'/tool,renderer/'tools'/tool)
    shutil.copyfile(ROOT/'infra/website/Dockerfile',renderer/'Dockerfile')
    source = package/'source'
    files = subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','-z'],cwd=ROOT).decode().split('\0')
    prefixes = ('crates/','apps/api/','tests/fixtures/legacy-web/dashboard/','apps/worker/','apps/simulator/','apps/lab/','apps/indexer/','apps/signer-fixture/','tests/fixtures/legacy-web/website/','tests/fixtures/legacy-web/developer/','migrations/','docs/contracts/','sdk/typescript/')
    for relative in sorted(set(files)):
        if relative not in ['Cargo.toml','Cargo.lock','infra/Dockerfile'] and not relative.startswith(prefixes):
            continue
        path = ROOT/relative
        if path.is_symlink() or not path.is_file() or any(part in ['node_modules','.git','.local'] for part in path.parts):
            raise ValueError('Unexpected source input')
        target = source/relative
        target.parent.mkdir(parents=True,exist_ok=True)
        shutil.copyfile(path,target)
    for file in ['compose.yaml','Caddyfile']:
        shutil.copyfile(ROOT/'infra/hosted'/file,package/file)
    images = {'backend':'azums-sandbox:'+name.lower(),'renderer':'azums-app:'+name.lower()}
    (package/'.env').write_text(f'AZUMS_BACKEND_IMAGE={images["backend"]}\nAZUMS_APP_IMAGE={images["renderer"]}\n',encoding='utf-8')
    manifest = {file.relative_to(package).as_posix():hashlib.sha256(file.read_bytes()).hexdigest() for file in sorted(package.rglob('*')) if file.is_file()}
    report = {'release':name,'origin':'https://app.getazums.com','images':images,'environment':'sandbox','production_enabled':False,'files_sha256':manifest}
    (package/'release.json').write_text(json.dumps(report,indent=2)+'\n')
    archive = folder/(name+'.zip')
    with zipfile.ZipFile(archive,'x',zipfile.ZIP_DEFLATED) as out:
        for path in sorted(package.rglob('*')):
            if path.is_file():out.write(path,path.relative_to(package).as_posix())
    state = {'release':name,'directory':str(folder),'package':str(package),'archive':str(archive),'archive_sha256':hashlib.sha256(archive.read_bytes()).hexdigest(),'deployed':False}
    (ROOT/'.local/launch/hosted-release-latest.json').write_text(json.dumps(state,indent=2)+'\n')
    print(json.dumps(state,indent=2))


if __name__ == '__main__':
    main()
