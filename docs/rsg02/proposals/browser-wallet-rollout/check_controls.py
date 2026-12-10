"""Synthetic packaging guards; no Docker/provider/VPS calls."""
from pathlib import Path
import importlib.util,io,json,hashlib,tarfile,tempfile,uuid
from common import ROOT,HERE,save
import receive_extract as receiver
import remote_candidate as backend
from grants import combined

def main():
    folder=ROOT/'.local/rsg02'/('browser-rollout-control-guards-'+uuid.uuid4().hex[:10]);folder.mkdir()
    facts=[]
    def fact(label):facts.append({'check':label,'status':'PASS'})
    def member(name,kind=tarfile.REGTYPE,size=0):
        value=tarfile.TarInfo(name);value.type=kind;value.size=size;return value
    for name,kind in [('../escape',tarfile.REGTYPE),('/etc/passwd',tarfile.REGTYPE),('C:/escape',tarfile.REGTYPE),('source/link',tarfile.SYMTYPE),('source/hard',tarfile.LNKTYPE),('source/device',tarfile.CHRTYPE)]:
        try:receiver.safe_member(member(name,kind));raise RuntimeError('unsafe member accepted')
        except AssertionError:fact('reject_'+name.replace('/','_')+'_'+str(kind))
    archive=folder/'duplicate.tar'
    with tarfile.open(archive,'x') as output:
        for _ in range(2):output.addfile(member('source/repeated'))
    try:receiver.extract(archive,folder/'duplicate-output',2);raise RuntimeError('duplicate tar accepted')
    except AssertionError:fact('duplicate_archive_entries_rejected_before_file_write')
    safe=folder/'safe.tar'
    with tarfile.open(safe,'x') as output:
        entry=member('source/safe.txt',size=4);output.addfile(entry,io.BytesIO(b'safe'))
    assert receiver.extract(safe,folder/'safe-output',1)=={'source/safe.txt'} and (folder/'safe-output/source/safe.txt').read_bytes()==b'safe';fact('safe_regular_entry_extracts_inside_owned_root')
    original_base=receiver.BASE;receiver.BASE=(folder/'existing-adapter').resolve();incoming=receiver.BASE/'incoming';incoming.mkdir(parents=True)
    owned=incoming/'owned-new-upload';owned.mkdir();uploaded=owned/'payload.tar.gz';data=b'public vendor fixture';vendor_doc={'kind':'public_cargo_vendor','packages':1,'cargo_lock_sha256':'a'*64,'files_sha256':{'vendor/fixture/source.txt':hashlib.sha256(data).hexdigest()}}
    with tarfile.open(uploaded,'x') as output:
        entry=member('vendor/fixture/source.txt',size=len(data));output.addfile(entry,io.BytesIO(data));raw=json.dumps(vendor_doc).encode();entry=member('vendor-manifest.json',size=len(raw));output.addfile(entry,io.BytesIO(raw))
    spec={'action':'receive_vendor','archive_sha256':backend.sha(uploaded),'archive_bytes':uploaded.stat().st_size,'file_count':2}
    try:
        assert receiver.receive_existing(spec,uploaded)['status']=='PASS_VERIFIED_PUBLIC_VENDOR_RECEIVED';fact('existing_file_adapter_reuses_manifest_checks_without_stdin_retransfer')
        try:receiver.receive_existing({**spec,'archive_sha256':'b'*64},uploaded);raise RuntimeError('bad existing digest accepted')
        except AssertionError:fact('existing_file_digest_mismatch_rejected')
        try:receiver.receive_existing(spec,safe.resolve());raise RuntimeError('outside owned incoming accepted')
        except AssertionError:fact('existing_file_outside_fixed_owned_incoming_rejected')
    finally:receiver.BASE=original_base
    base=folder/'base.tar';layer=io.BytesIO()
    with tarfile.open(fileobj=layer,mode='w') as output:backend.tar_entry(output,'base.txt',b'public base')
    raw_layer=layer.getvalue();base_config={'os':'linux','architecture':'amd64','rootfs':{'type':'layers','diff_ids':['sha256:'+hashlib.sha256(raw_layer).hexdigest()]},'config':{'User':'root','Env':['AWS_SECRET_ACCESS_KEY=synthetic-must-not-survive'],'Entrypoint':['unsafe-old-entry']},'history':[]}
    with tarfile.open(base,'x') as output:
        backend.tar_entry(output,'layer.tar',raw_layer);backend.tar_entry(output,'config.json',json.dumps(base_config).encode());backend.tar_entry(output,'manifest.json',json.dumps([{'Config':'config.json','RepoTags':['synthetic/base:fixture'],'Layers':['layer.tar']}]).encode())
    binary=folder/'fake-elf';binary.write_bytes(b'\x7fELF\x02\x01'+b'\x00'*12+b'\x3e\x00'+b'synthetic test binary')
    packed=backend.package_binary(base,binary,folder/'candidate.tar','synthetic/candidate:fixture','a'*64,'schema-compatible-closed-recovery')
    with tarfile.open(packed['archive']) as archive:
        manifest=json.load(archive.extractfile('manifest.json'))[0];raw=archive.extractfile(manifest['Config']).read();config=json.loads(raw)
        assert config['config']['User']=='10001:10001' and config['config']['Cmd']==['azums-api']
        assert 'Entrypoint' not in config['config'] and b'synthetic-must-not-survive' not in raw;fact('portable_config_scrubs_inherited_auth_and_entrypoint')
        assert all(v.endswith('=false') for v in config['config']['Env'] if v.startswith('AZUMS_'));fact('closed_image_defaults_keep_all_known_effect_gates_false')
        with tarfile.open(fileobj=archive.extractfile(manifest['Layers'][-1])) as last:assert last.extractfile('usr/local/bin/azums-api').read()==binary.read_bytes();fact('portable_last_layer_contains_exact_verified_binary')
    grants=combined(ROOT);assert grants.count('BEGIN;')==grants.count('COMMIT;')==1 and '<>75' not in grants and grants.count('<>76')==2;fact('one_atomic_exact_schema76_grants_transaction')
    for table in ['native_browser_oneoff_scopes','native_browser_oneoff_replies','native_browser_oneoff_resolutions']:assert table in grants
    fact('private_browser_oneoff_grants_are_included')
    result={'status':'PASS_SYNTHETIC_RELEASE_CONTROL_GUARDS','facts':facts,'provider_requests':0,'vps_sessions':0,'docker_calls':0,'linux_runtime_tested':False}
    save(folder/'result.json',result);print(json.dumps({'status':result['status'],'checks':len(facts),'folder':str(folder)}))
if __name__=='__main__':main()
