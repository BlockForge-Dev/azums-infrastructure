"""Package exact committed source and credential-free app/site builds for the VPS."""
from pathlib import Path
from datetime import datetime, timezone
import hashlib, io, json, os, shutil, subprocess, tarfile, zipfile
ROOT=Path(__file__).resolve().parents[1]

def main():
    assert subprocess.check_output(['git','branch','--show-current'],cwd=ROOT,text=True).strip() in ['staging','main']
    assert not subprocess.check_output(['git','status','--porcelain'],cwd=ROOT,text=True).strip(),'Commit validated source before packaging'
    commit=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
    name='real_'+datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')+'_'+commit[:8]
    folder=ROOT/'.local/real-releases'/name;folder.mkdir(parents=True)
    package=folder/'release';package.mkdir()
    allowed={'PATH','SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE'}
    for kind in ['renderer','website']:
        output=ROOT/'.local/website-builds'/(name+'_'+kind)/'output'
        output.parent.mkdir(parents=True)
        env={k:v for k,v in os.environ.items() if k.upper() in allowed}
        env.update(CI='true',AZUMS_WEB_OUTPUT_DIR=str(output),VITE_AZUMS_WEBSITE_ONLY=str(kind=='website').lower(),VITE_AZUMS_HOSTED_PILOT='false',VITE_AZUMS_PILOT_EMAIL='support@getazums.com',VITE_AZUMS_SANDBOX_URL='https://app.getazums.com/app')
        app=ROOT/'apps/web'
        with (folder/(kind+'-build.log')).open('w',encoding='utf-8') as log:
            subprocess.run(['node',str(app/'node_modules/vite/bin/vite.js'),'build'],cwd=app,env=env,stdout=log,stderr=log,check=True)
        assert (output/'server/index.mjs').is_file()
        if kind=='website':
            public=output/'public';public.mkdir(exist_ok=True)
            shutil.copyfile(ROOT/'docs/contracts/real-service.openapi.json',public/'openapi.json')
            (public/'sdk').mkdir(exist_ok=True)
            shutil.copyfile(ROOT/'sdk/typescript/azums-sdk.zip',public/'sdk/azums-sdk.zip')
        target=package/kind;target.mkdir();shutil.copytree(output,target/'output');(target/'tools').mkdir()
        for tool in ['frontend-html-policy.mjs','hosted-renderer.mjs' if kind=='renderer' else 'website-server.mjs']:
            shutil.copyfile(ROOT/'tools'/tool,target/'tools'/tool)
        shutil.copyfile(ROOT/'infra/website/Dockerfile',target/'Dockerfile')
        if kind=='website':
            for item in ['compose.yaml','Caddyfile']:shutil.copyfile(ROOT/'infra/website'/item,target/item)
            (target/'.env').write_text(f'AZUMS_DOMAIN=getazums.com\nAZUMS_ACME_EMAIL=support@getazums.com\nAZUMS_WEBSITE_IMAGE=azums-website:{name}\n')
    prefixes=('crates/','apps/api/','tests/fixtures/legacy-web/dashboard/','apps/worker/','apps/simulator/','apps/lab/','apps/indexer/','apps/signer-fixture/','tests/fixtures/legacy-web/website/','tests/fixtures/legacy-web/developer/','migrations/','docs/contracts/','sdk/typescript/')
    paths=['Cargo.toml','Cargo.lock','infra/Dockerfile',*[p.rstrip('/') for p in prefixes]]
    archive=subprocess.check_output(['git','archive','--format=tar',commit,*paths],cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(archive)) as source:
        for item in source:
            if item.isdir():continue
            assert item.isfile(),'Only committed regular source files are packaged'
            target=(package/'source'/item.name).resolve();assert target.is_relative_to(package/'source')
            target.parent.mkdir(parents=True,exist_ok=True)
            target.write_bytes(source.extractfile(item).read())
    for item in ['compose.yaml','Caddyfile','paystack.override.yaml','providers.staging.override.yaml','native-wallets.staging.override.yaml','workflows.staging.override.yaml','anchain.staging.override.yaml','observability.staging.override.yaml','manual-wallet.staging.override.yaml','oneoff-watchdog.py','azums-staging-oneoff-watchdog.service','azums-staging-oneoff-watchdog.timer']:shutil.copyfile(ROOT/'infra/real'/item,package/item)
    manifest={p.relative_to(package).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(package.rglob('*')) if p.is_file()}
    report={'release':name,'source_commit':commit,'images':{'backend':'azums-real:'+name,'renderer':'azums-app:'+name,'website':'azums-website:'+name},'files_sha256':manifest,'paystack_enabled':False,'fixture_services':False}
    (package/'release.json').write_text(json.dumps(report,indent=2)+'\n')
    archive=folder/(name+'.zip')
    with zipfile.ZipFile(archive,'x',zipfile.ZIP_DEFLATED) as out:
        for p in sorted(package.rglob('*')):
            if p.is_file():out.write(p,p.relative_to(package).as_posix())
    state={'release':name,'source_commit':commit,'archive':str(archive),'archive_sha256':hashlib.sha256(archive.read_bytes()).hexdigest(),'directory':str(folder)}
    (ROOT/'.local/launch/real-release-latest.json').write_text(json.dumps(state,indent=2)+'\n');print(json.dumps(state,indent=2))

if __name__=='__main__':main()
