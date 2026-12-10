"""Portable Node presentation assembly and isolated Linux proof; no deployment."""
from pathlib import Path
import argparse,hashlib,io,json,re,subprocess,tarfile,uuid
import remote_candidate as candidate
from image_identity import verify_loaded

def package(base_archive,context,destination,tag,source):
    artifact=json.loads((context/'artifact.json').read_text());assert artifact['source_fingerprint']==source and artifact['schema_version']==76
    for name,digest in artifact['files_sha256'].items():assert candidate.sha(context/name)==digest
    assert not destination.exists()
    with tarfile.open(base_archive,'r:*') as old:
        manifests=json.load(old.extractfile('manifest.json'));assert len(manifests)==1
        manifest=manifests[0];config=json.load(old.extractfile(manifest['Config']))
        assert config['os']=='linux' and config['architecture']=='amd64' and len(config['rootfs']['diff_ids'])==len(manifest['Layers'])
        stream=io.BytesIO()
        with tarfile.open(fileobj=stream,mode='w') as layer:
            # Hide obsolete presentation files in the merged filesystem. The
            # immutable old image remains untouched and available for rollback.
            for name in ['app/.output/.wh..wh..opq','app/tools/.wh..wh..opq']:candidate.tar_entry(layer,name,b'')
            for name in sorted(artifact['files_sha256']):
                if name.startswith('output/'):target='app/.output/'+name[len('output/'):]
                elif name in ('tools/hosted-renderer.mjs','tools/frontend-html-policy.mjs'):target='app/'+name
                else:continue
                path=context/name;assert path.is_file() and not path.is_symlink() and path.stat().st_size<64*2**20
                candidate.tar_entry(layer,target,path.read_bytes())
        raw_layer=stream.getvalue();layer_sha=hashlib.sha256(raw_layer).hexdigest();layer_name=layer_sha+'/layer.tar'
        config['config']={'User':'node','WorkingDir':'/app','Env':['PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin','NODE_ENV=production','HOST=0.0.0.0','PORT=3000','NITRO_HOST=0.0.0.0','NITRO_PORT=3000'],'Cmd':['node','.output/server/index.mjs'],'Labels':{'com.azums.source-sha256':source,'com.azums.frontend-source':source,'com.azums.schema':'76','com.azums.role':'credential-free-presentation'}}
        config.pop('container_config',None);config['rootfs']['diff_ids'].append('sha256:'+layer_sha);config.setdefault('history',[]).append({'created':'2026-11-24T00:00:00Z','created_by':'verified credential-free Lovable presentation artifact'})
        raw=json.dumps(config,sort_keys=True,separators=(',',':')).encode();digest=hashlib.sha256(raw).hexdigest();config_name=digest+'.json'
        with tarfile.open(destination,'x') as output:
            for name in manifest['Layers']:output.addfile(old.getmember(name),old.extractfile(name))
            candidate.tar_entry(output,layer_name,raw_layer);candidate.tar_entry(output,config_name,raw)
            candidate.tar_entry(output,'manifest.json',json.dumps([{'Config':config_name,'RepoTags':[tag],'Layers':[*manifest['Layers'],layer_name]}]).encode())
    return {'archive':str(destination),'archive_sha256':candidate.sha(destination),'archive_bytes':destination.stat().st_size,'config_digest':'sha256:'+digest,'tag':tag,'source_fingerprint':source}

def run(folder,context,base_image):
    accepted=candidate.validate(folder);candidate.client_config(folder);source=accepted['source_fingerprint'];context=context.resolve()
    assert context.is_relative_to(Path('/opt/azums/rsg02/browser-wallet-rollout/incoming')) and not context.is_symlink()
    assert re.fullmatch(r'sha256:[a-f0-9]{64}',base_image),'fresh reviewed immutable Node runtime image required'
    base=candidate.metadata(base_image);assert base['Os']=='linux' and base['Architecture']=='amd64'
    work=folder/('frontend-linux-'+uuid.uuid4().hex[:10]);work.mkdir(mode=0o700);base_tar=work/'node-runtime-base.tar'
    candidate.command(['docker','image','save','--output',str(base_tar),base_image],timeout=180)
    tag='azums-browser-wallet76-ui:'+source[:16];artifact=package(base_tar,context,work/'frontend-image.tar',tag,source)
    candidate.command(['docker','image','load','--input',artifact['archive']],timeout=180)
    identity=verify_loaded(candidate,Path(artifact['archive']),tag,work,source,'credential-free-presentation','node')
    assert identity['config_digest']==artifact['config_digest'];artifact.update(identity)
    image=candidate.metadata(identity['image_id'])
    name='azums-browser76-ui-proof-'+uuid.uuid4().hex[:10];label='com.azums.browser76.frontend';status='FAIL_LINUX_FRONTEND_RUNTIME';cleanup=None
    try:
        args=['docker','run','--pull=never','--name',name,'--label',label+'='+source,'--network','none','--user','node','--memory','512m','--memory-swap','512m','--cpus','0.5','--pids-limit','128','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:rw,size=32m,mode=1777','--mount','type=bind,source='+str(context/'runtime-smoke.mjs')+',target=/tmp/runtime-smoke.mjs,readonly',image['Id'],'node','/tmp/runtime-smoke.mjs']
        result=candidate.command(args,timeout=90);proof=json.loads(result.stdout)
        assert proof['status']=='PASS_ISOLATED_LINUX_PRESENTATION_RUNTIME'
        info=json.loads(candidate.command(['docker','inspect',name]).stdout)[0]
        assert info['HostConfig']['NetworkMode']=='none' and info['HostConfig']['Memory']==512*2**20 and not info['State']['OOMKilled']
        candidate.save(work/'runtime-proof.json',proof);assert candidate.validate(folder)==accepted
        status='PASS_PORTABLE_FRONTEND_AND_ACTUAL_LINUX_RUNTIME'
    finally:
        try:
            actual=json.loads(candidate.command(['docker','inspect',name]).stdout)[0];assert actual['Config']['Labels'].get(label)==source
            candidate.command(['docker','rm','--force','--volumes',name]);cleanup=0
        except subprocess.CalledProcessError:cleanup='container_absent_or_cleanup_failed'
        record={**artifact,'status':status,'image_id':image['Id'],'base_image_id':base['Id'],'cleanup':cleanup,'provider_requests':0,'service_changes':0,'pushed':False,'deployed':False}
        candidate.save(work/'result.json',record);print(json.dumps(record),flush=True)
    assert status.startswith('PASS_') and cleanup==0

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--execute',action='store_true');parser.add_argument('--folder',type=Path);parser.add_argument('--context',type=Path);parser.add_argument('--base-image');args=parser.parse_args()
    if not args.execute:print(json.dumps({'status':'INERT_PORTABLE_FRONTEND_LINUX_PROOF','provider_requests':0,'service_changes':0}))
    else:
        assert args.folder and args.context and args.base_image;run(args.folder,args.context,args.base_image)
