"""Actual image/role gate with a prestarted, isolated HTTP probe client.

Preserves the checked application's 20-second startup window and one-second
HTTP deadline. Only Docker client-container setup moves outside that window.
"""
import argparse
import difflib
import json
import pathlib
import subprocess
import sys
import uuid
import finalization_release as release


CLIENT = r'''const fs=require('node:fs');let busy=false,last='';
setTimeout(()=>process.exit(0),18*60*1000);
setInterval(async()=>{if(busy)return;let input;try{input=JSON.parse(fs.readFileSync('/tmp/target.json','utf8'))}catch{return}
if(input.nonce===last)return;busy=true;last=input.nonce;
let value={nonce:input.nonce,status:0},start=performance.now();
try{if(!/^azums-linux-proof-api-[a-f0-9]{10}$/.test(input.host)||!/^[a-f0-9]{32}$/.test(input.nonce))throw Error('target');
const r=await fetch('http://'+input.host+':8080/health/ready',{signal:AbortSignal.timeout(1000),redirect:'error',cache:'no-store'});value.status=r.status}
catch{value.error='http_unavailable'}
value.http_elapsed_ms=Math.round(performance.now()-start);fs.writeFileSync('/tmp/result.tmp',JSON.stringify(value));fs.renameSync('/tmp/result.tmp','/tmp/result.json');busy=false;
},50);'''


def adapter():
    before = (release.BASE/'linux-runtime-adapter-v2/controller.py').read_text(encoding='utf-8')
    changed = before.replace('import argparse,hashlib,importlib.util,json,pathlib,shutil,subprocess,sys,uuid',
                             'import argparse,hashlib,importlib.util,json,pathlib,shutil,subprocess,sys,uuid,time')
    start = changed.index(' def local_readiness(url,timeout):\n')
    stop = changed.index(" status='FAIL';underlying=None", start)
    old = changed[start:stop]
    new = ''' probe_client='azums-linux-warm-probe-'+uuid.uuid4().hex[:10]
 probe_started=time.monotonic()
 original_run(['docker','run','--pull=never','-d','--name',probe_client,'--label','azums.test=linux-warm-http-probe','--network',network,'--user','10001:10001','--read-only','--tmpfs','/tmp:rw,nosuid,size=4m','--memory','128m','--cpus','1','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',node,'node','-e',CLIENT_SOURCE],check=True,capture_output=True,timeout=45)
 client_setup_seconds=round(time.monotonic()-probe_started,3);http_measurements=[]
 def local_readiness(url,timeout):
  parsed=urlsplit(url)
  assert timeout==1 and parsed.scheme=='http' and parsed.hostname=='127.0.0.1' and parsed.path=='/health/ready'
  assert launched and launched[-1]['mode']=='server'
  target={'host':launched[-1]['name'],'nonce':uuid.uuid4().hex}
  deadline=time.monotonic()+6
  sent=original_run(['docker','exec','-i',probe_client,'sh','-c','cat > /tmp/target.tmp && mv /tmp/target.tmp /tmp/target.json'],input=json.dumps(target).encode(),capture_output=True,timeout=5)
  if sent.returncode:raise OSError('isolated probe input unavailable')
  while time.monotonic()<deadline:
   answer=original_run(['docker','exec',probe_client,'cat','/tmp/result.json'],capture_output=True,timeout=3)
   if answer.returncode==0:
    value=json.loads(answer.stdout)
    if value['nonce']==target['nonce']:
     http_measurements.append(value)
     if value['status']==0:raise OSError('actual HTTP unavailable within one second')
     status=value['status']
     class Response:
      def __enter__(self):self.status=status;return self
      def __exit__(self,*args):return False
     return Response()
   time.sleep(.05)
  raise OSError('probe transport result unavailable; no cached response accepted')
'''
    changed = changed[:start] + new + changed[stop:]
    needle=' finally:\n  for name in names:\n'
    assert changed.count(needle)==1
    cleanup=''' finally:
  probe_item=json.loads(original_run(['docker','inspect',probe_client],capture_output=True,check=True,timeout=10).stdout)[0]
  assert probe_item['Config']['Labels']['azums.test']=='linux-warm-http-probe'
  original_run(['docker','stop','--time','2',probe_client],capture_output=True,check=True,timeout=10)
  original_run(['docker','rm',probe_client],capture_output=True,check=True,timeout=10)
  for name in names:
'''
    changed = changed.replace(needle,cleanup)
    needle="'adapter_sha256':sha(pathlib.Path(__file__)),"
    assert changed.count(needle)==1
    changed=changed.replace(needle,needle+"'probe_client_setup_seconds':client_setup_seconds,'http_probe_measurements':http_measurements,'application_startup_deadline_seconds':20,'actual_http_deadline_ms':1000,")
    changed='CLIENT_SOURCE='+repr(CLIENT)+'\n'+changed
    compile(changed,'warm_probe_linux_adapter','exec')
    return before,changed


def main(folder):
    folder=folder.resolve()
    assert folder.is_relative_to(release.BASE)
    image=json.loads((folder/'accepted-image.json').read_text())
    assert image['source_sha256']==release.helper.fingerprint(release.candidate.manifest())
    previous,source=adapter()
    run=folder/('runtime-recheck-'+uuid.uuid4().hex[:10]);run.mkdir()
    script=run/'controller.py';script.write_text(source,encoding='utf-8',newline='\n')
    (run/'adapter.diff').write_text(''.join(difflib.unified_diff(previous.splitlines(True),source.splitlines(True),fromfile='cold-container-probe',tofile='prestarted-probe-same-image-and-deadlines')),encoding='utf-8')
    with (run/'adapter.log').open('wb') as log:
        result=subprocess.run([sys.executable,str(script),str(folder/'oci-runtime-candidate')],cwd=release.ROOT,stdout=log,stderr=log,timeout=1100)
    assert result.returncode==0,'Retain failed runtime proof; do not deploy'
    values=[]
    for line in (run/'adapter.log').read_text(encoding='utf-8').splitlines():
        try:
            value=json.loads(line)
            if value.get('status')=='PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP':values.append(value)
        except (ValueError,AttributeError):pass
    assert len(values)==1
    proof=json.loads((release.ROOT/values[0]['result']).read_text())
    assert proof['source_sha256']==image['source_sha256'] and proof['image_id']==image['image_id']
    assert proof['application_startup_deadline_seconds']==20 and proof['actual_http_deadline_ms']==1000
    assert proof['underlying_check']['status']=='PASS_LOCAL_DATABASE_AUTHORITY_AND_ACTUAL_STARTUP'
    release.helper.controller.save(folder/'linux-runtime-result.json',proof)
    print(json.dumps({'status':proof['status'],'proof':values[0]['result'],
        'application_startup_deadline_seconds':20,'actual_http_deadline_ms':1000}),flush=True)


if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('folder',type=pathlib.Path)
    main(parser.parse_args().folder)
