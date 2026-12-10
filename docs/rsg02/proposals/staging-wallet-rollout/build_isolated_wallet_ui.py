"""Build and test a credential-free local UI artifact; never uploads or deploys."""
import hashlib,json,os,pathlib,shutil,subprocess,sys,tarfile,time,uuid
import foundation_execute as f
from patch_isolated_wallet_ui import WEB
ROOT=f.ROOT;BASE=WEB.parent;NODE=f.clone.NODE
def write(path,value):
    with path.open('x',encoding='utf-8') as out:json.dump(value,out,indent=2);out.write('\n')
def inventory():
    files=[p for folder in ['src','public'] for p in (WEB/folder).rglob('*') if p.is_file()]
    files += [WEB/n for n in ['package.json','bun.lock','vite.config.ts','tsconfig.json']]
    return {p.relative_to(WEB).as_posix():f.sha(p) for p in files}
def main():
    assert f.fingerprint(f.sources())==f.adapter.SOURCE
    folder=BASE/('artifact-'+uuid.uuid4().hex[:10]);folder.mkdir();f.backup.protect_private(folder)
    before=inventory();source=f.fingerprint(before);write(folder/'frontend-source-hashes.json',before)
    allowed=['PATH','SYSTEMROOT','WINDIR','COMSPEC','PATHEXT','TEMP','TMP','USERPROFILE','APPDATA','LOCALAPPDATA','PROGRAMFILES','PROGRAMFILES(X86)','PROGRAMDATA']
    env={k:v for k,v in os.environ.items() if k.upper() in allowed};env.update(CI='true',NODE_ENV='production',NODE_OPTIONS='--max-old-space-size=2048')
    status='FAIL';name=None;started=time.monotonic()
    try:
        with (folder/'vite-build.log').open('wb') as log:
            build=subprocess.run(['node','node_modules/vite/bin/vite.js','build'],cwd=WEB,env=env,stdout=log,stderr=log,timeout=600)
        assert build.returncode==0,'Isolated Vite build failed; inspect private build log'
        assert inventory()==before,'Frontend source changed during build; repeat source-bound acceptance'
        output=WEB/'.output';assert (output/'server/index.mjs').is_file()
        output_files={p.relative_to(output).as_posix():f.sha(p) for p in output.rglob('*') if p.is_file()}
        assert all(not p.is_symlink() or p.resolve().is_relative_to(output) for p in output.rglob('*'))
        write(folder/'compiled-output-hashes.json',output_files)
        context=folder/'context';context.mkdir();shutil.copytree(output,context/'output');(context/'tools').mkdir()
        for name_tool in ['hosted-renderer.mjs','frontend-html-policy.mjs']:shutil.copyfile(ROOT/'tools'/name_tool,context/'tools'/name_tool)
        archive=folder/'ui-verified-oci.tar';tag='azums-wallet-ui:'+source[:12]
        args=['docker','buildx','build','--platform','linux/amd64','--network=none','--pull=false','--provenance=false','--output','type=oci,dest='+str(archive),'-t',tag,'--build-arg','NODE_BASE='+NODE,'--build-arg','ACCEPTED_SOURCE='+source,'--build-arg','CHECKPOINT_COMMIT=local-wallet-ui-'+source[:16],'-f',str(ROOT/'infra/rsg02/Dockerfile.frontend'),str(context)]
        with (folder/'image-build.log').open('wb') as log:built=subprocess.run(args,stdout=log,stderr=log,timeout=600)
        assert built.returncode==0,'Local UI image build failed; no upload'
        with tarfile.open(archive) as tar:
            blobs={m.name:tar.extractfile(m).read() for m in tar.getmembers() if m.isfile()}
        for key,value in blobs.items():
            if key.startswith('blobs/sha256/'):assert hashlib.sha256(value).hexdigest()==key.rsplit('/',1)[1]
        index=json.loads(blobs['index.json']);descriptor=index['manifests'][0]
        manifest_digest=descriptor['digest'];manifest=json.loads(blobs['blobs/sha256/'+manifest_digest.split(':')[1]])
        config_digest=manifest['config']['digest'];config=json.loads(blobs['blobs/sha256/'+config_digest.split(':')[1]])
        assert config['config']['User']=='node' and config['config']['Labels']['com.azums.accepted-source']==source
        subprocess.run(['docker','load','--input',str(archive)],capture_output=True,check=True,timeout=180)
        inspected=json.loads(subprocess.check_output(['docker','image','inspect',tag],timeout=30))[0]
        assert inspected['Id'] in [manifest_digest,config_digest]
        name='azums-wallet-ui-proof-'+uuid.uuid4().hex[:10]
        subprocess.run(['docker','run','--pull=never','-d','--name',name,'--label','azums.test=wallet-ui-artifact','--network','none','--read-only','--memory','256m','--cpus','0.5','--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=16m',inspected['Id']],capture_output=True,check=True,timeout=30)
        script="for(let i=0;i<60;i++){try{let r=await fetch('http://127.0.0.1:3000/app/wallets');let s=await r.text();if(r.status===200&&s.includes('<html')){console.log('PASS_LOCAL_UI_HTTP');process.exit(0)}}catch{}await new Promise(r=>setTimeout(r,250))}process.exit(1)"
        p=subprocess.run(['docker','run','--rm','--pull=never','--network','container:'+name,'--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',NODE,'node','--input-type=module','-e',script],capture_output=True,timeout=60)
        assert p.returncode==0 and p.stdout.strip()==b'PASS_LOCAL_UI_HTTP'
        assert f.fingerprint(f.sources())==f.adapter.SOURCE and inventory()==before
        report={'status':'PASS_LOCAL_ISOLATED_UI_BUILD_AND_IMAGE_STARTUP','frontend_source_sha256':source,'backend_source_unchanged':f.adapter.SOURCE,'manifest_digest':manifest_digest,'config_digest':config_digest,'tag':tag,'archive_sha256':f.sha(archive),'archive_bytes':archive.stat().st_size,'runtime_user':'node','local_http_status':200,'build_environment':'whitelisted public Windows runtime variables; no provider/billing variables','docker_build_network':'none','runtime_network':'none','no_credentials_mounted':True,'compiled_files':len(output_files),'source_unchanged':True,'provider_requests':0,'uploaded':False,'deployed':False,'pushed':False,'elapsed_seconds':round(time.monotonic()-started,3),'limits':['Anonymous local presentation startup only; no authenticated customer or real provider acceptance.','Local content revision is a source digest, not a Git commit.']}
        write(folder/'validation.json',report);status='PASS';print(json.dumps({'status':report['status'],'folder':str(folder.relative_to(ROOT)),'manifest_digest':manifest_digest,'frontend_source_sha256':source}),flush=True)
    finally:
        if name:
            p=subprocess.run(['docker','inspect',name],capture_output=True,timeout=10)
            if p.returncode==0 and json.loads(p.stdout)[0]['Config']['Labels'].get('azums.test')=='wallet-ui-artifact':
                subprocess.run(['docker','stop','--time','3',name],capture_output=True,check=True,timeout=15);subprocess.run(['docker','rm',name],capture_output=True,check=True,timeout=15)
        if status!='PASS':write(folder/'failure.json',{'status':'FAIL_NOT_DEPLOYABLE','failure_type':type(sys.exc_info()[1]).__name__,'provider_requests':0,'uploaded':False})
if __name__=='__main__':main()
