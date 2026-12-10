"""Export/verify the exact local candidate as OCI; no upload or deployment."""
import argparse,hashlib,io,json,pathlib,subprocess,sys,tarfile,time
ROOT=pathlib.Path.cwd().resolve();sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources
from rsg02_release import fingerprint,sha,write

def main(folder,verify_existing=False):
 folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
 built=json.loads((folder/'build-result.json').read_text());assert built['status']=='BUILT_PENDING_RUNTIME_AND_FINAL_ACCEPTANCE' and built['source_unchanged']
 checkpoint=json.loads((folder/'checkpoint.json').read_text());assert sources()==checkpoint['source_hashes']
 assert all(sha(folder/'checkpoint'/n)==h for n,h in checkpoint['checkpoint_files_sha256'].items())
 archive=folder/'backend-verified-oci.tar';assert archive.exists()==verify_existing
 args=json.loads((folder/'build-started.json').read_text())['command'];args.remove('--load');args[3:3]=['--provenance=false','--output','type=oci,dest='+str(archive)]
 start=time.monotonic()
 if verify_existing:
  assert '#26 DONE' in (folder/'oci-export.log').read_text()
  code=0
 else:
  with (folder/'oci-export.log').open('w',encoding='utf-8') as log:
   try:p=subprocess.run(args,stdout=log,stderr=log,timeout=300);code=p.returncode
   except subprocess.TimeoutExpired:code=124
 if code:
  write(folder/'oci-export-failed.json',{'status':'FAIL_CACHED_LOCAL_OCI_EXPORT','exit_code':code,'source_sha256':built['source_sha256'],'provider_requests':0,'vps_used':False});raise SystemExit('Local export failed; preserve the partial archive')
 verified={};binary=None
 with tarfile.open(archive,'r') as tar:
  index=json.load(tar.extractfile('index.json'));assert len(index['manifests'])==1
  def blob(d):
   raw=tar.extractfile('blobs/sha256/'+d['digest'].split(':')[1]).read();assert len(raw)==d['size'] and 'sha256:'+hashlib.sha256(raw).hexdigest()==d['digest'];verified[d['digest']]=len(raw);return raw
  manifest=json.loads(blob(index['manifests'][0]));config=json.loads(blob(manifest['config']))
  assert config['os']=='linux' and config['architecture']=='amd64' and config['config']['User']=='10001:10001'
  assert config['config']['Labels']['com.azums.accepted-source']==built['source_sha256'] and config['config']['Labels']['org.opencontainers.image.revision']==built['checkpoint_commit']
  for layer in manifest['layers']:
   raw=blob(layer)
   with tarfile.open(fileobj=io.BytesIO(raw),mode='r:*') as fs:
    for item in fs:
     name=item.name.lstrip('./')
     if item.isfile() and name=='usr/local/bin/azums-api':binary=fs.extractfile(item).read()
     assert not (item.isfile() and pathlib.PurePosixPath(name).name in ['azums-worker','azums-indexer','azums-signer-fixture','azums-lab','azums-simulator'])
 assert binary and binary[:4]==b'\x7fELF'
 secrets=[]
 for path in (ROOT/'.local/provider-secrets').glob('*.json'):
  try:d=json.loads(path.read_text())
  except (ValueError,UnicodeError):continue
  for field in ['api_key','secret_key','private_key_pkcs8']:
   v=d.get(field)
   if isinstance(v,str) and len(v)>=20:secrets.append(v.encode())
 mail=ROOT/'.local/provider-secrets/zoho_sandbox_mailer_password'
 if mail.exists():secrets.append(mail.read_bytes().strip())
 assert secrets and not any(v and v in binary for v in secrets),'known provider/mail value in binary'
 subprocess.run(['docker','load','--input',str(archive)],capture_output=True,check=True,timeout=180)
 image=json.loads(subprocess.check_output(['docker','image','inspect',built['tag']],text=True,timeout=30))[0]
 # Docker's containerd store identifies the imported OCI image by its manifest,
 # whereas the classic store identifies the configuration. Bind either exactly,
 # and independently compare the runtime config and uncompressed layer IDs.
 assert image['Id'] in (index['manifests'][0]['digest'],manifest['config']['digest'])
 if image.get('Descriptor'):assert image['Descriptor']['digest']==index['manifests'][0]['digest']
 assert image['Config']==config['config'] and image['RootFS']['Layers']==config['rootfs']['diff_ids']
 assert image['Os']==config['os'] and image['Architecture']==config['architecture']
 assert sources()==checkpoint['source_hashes']
 report={**built,'status':'BUILT_PENDING_RUNTIME_AND_FINAL_ACCEPTANCE','image_id':image['Id'],'previous_load_image_id':built['image_id'],'archive':archive.relative_to(ROOT).as_posix(),'archive_sha256':sha(archive),'archive_bytes':archive.stat().st_size,'oci_manifest_digest':index['manifests'][0]['digest'],'oci_config_digest':manifest['config']['digest'],'all_oci_blobs_verified':len(verified),'linux_binary_sha256':hashlib.sha256(binary).hexdigest(),'known_provider_mail_secret_binary_scan':'PASS_LITERAL_KNOWN_VALUES_ONLY','export_elapsed_seconds':round(time.monotonic()-start,3),'export_command':args,'export_log_sha256':sha(folder/'oci-export.log'),'uploaded':False,'deployed':False,'provider_requests':0,'vps_used':False}
 write(folder/'release-image.json',report);print(json.dumps({k:v for k,v in report.items() if k not in ['export_command']},indent=2),flush=True)
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=pathlib.Path);p.add_argument('--verify-existing-export',action='store_true');a=p.parse_args();main(a.folder,a.verify_existing_export)
