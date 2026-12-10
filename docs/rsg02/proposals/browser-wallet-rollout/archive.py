"""Create hash-bound public-vendor/source payloads; no network or deployment."""
from pathlib import Path
import argparse, datetime, hashlib, json, tarfile, time, tomllib, uuid
from common import ROOT,SCHEMA,sha,save,private,verify

def vendor():
    expected={(p['name'],p['version']):p['checksum'] for p in tomllib.loads((ROOT/'Cargo.lock').read_text(encoding='utf-8'))['package'] if p.get('source','').startswith('registry+')}
    source=ROOT/'.local/rsg02/vendor';packages={}
    for folder in source.iterdir():
        if not folder.is_dir() or not (folder/'Cargo.toml').is_file():continue
        assert not folder.is_symlink()
        package=tomllib.loads((folder/'Cargo.toml').read_text(encoding='utf-8'))['package'];key=(package['name'],package['version'])
        if key not in expected:continue
        checksum=json.loads((folder/'.cargo-checksum.json').read_text(encoding='utf-8'))
        assert checksum['package']==expected[key] and key not in packages
        packages[key]=(folder,checksum)
    assert set(packages)==set(expected),'curated vendor does not cover Cargo.lock'
    destination=ROOT/'.local/rsg02'/('browser-wallet-vendor-'+datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%SZ')+'-'+uuid.uuid4().hex[:8]);destination.mkdir();private(destination)
    archive=destination/'public-vendor.tar.gz';files={};deadline=time.monotonic()+600
    with tarfile.open(archive,'x:gz',compresslevel=1) as output:
        for key,(folder,checksum) in sorted(packages.items()):
            for relative,expected_hash in sorted(checksum['files'].items()):
                assert time.monotonic()<deadline
                path=folder/relative;assert path.resolve().is_relative_to(folder.resolve()) and path.is_file() and not path.is_symlink()
                digest=sha(path);assert digest==expected_hash,'vendored content does not match Cargo-generated checksum: '+str(key)+'/'+relative
                name='vendor/'+folder.name+'/'+relative.replace('\\','/');files[name]=digest
                info=output.gettarinfo(str(path),arcname=name);assert info.isfile();info.mode=0o644;info.uid=info.gid=0;info.uname=info.gname='';info.mtime=0
                with path.open('rb') as stream:output.addfile(info,stream)
            name='vendor/'+folder.name+'/.cargo-checksum.json';files[name]=sha(folder/'.cargo-checksum.json')
            info=output.gettarinfo(str(folder/'.cargo-checksum.json'),arcname=name);info.mode=0o644;info.uid=info.gid=0;info.uname=info.gname='';info.mtime=0
            with (folder/'.cargo-checksum.json').open('rb') as stream:output.addfile(info,stream)
        manifest={'kind':'public_cargo_vendor','cargo_lock_sha256':sha(ROOT/'Cargo.lock'),'packages':len(packages),'files_sha256':files,'provenance':'Existing public Cargo vendor; package checksums match Cargo.lock and file bytes match Cargo-generated per-file descriptors; no independent re-download','provider_requests':0}
        raw=json.dumps(manifest,sort_keys=True,separators=(',',':')).encode();info=tarfile.TarInfo('vendor-manifest.json');info.size=len(raw);info.mode=0o644;info.mtime=0
        import io
        output.addfile(info,io.BytesIO(raw))
    result={'status':'PASS_PUBLIC_VENDOR_ARCHIVE','archive':str(archive),'archive_sha256':sha(archive),'archive_bytes':archive.stat().st_size,'packages':len(packages),'file_count':len(files)+1,'cargo_lock_sha256':manifest['cargo_lock_sha256'],'provider_requests':0,'vps_sessions':0}
    save(destination/'result.json',result);print(json.dumps(result),flush=True)

def source(folder):
    accepted=verify(folder);folder=folder.resolve();archive=folder/'source-payload.tar.gz';assert not archive.exists()
    with tarfile.open(archive,'x:gz',compresslevel=1) as output:
        for name in sorted(accepted['files_sha256']):
            path=folder/'source'/name;info=output.gettarinfo(str(path),arcname='source/'+name);assert info.isfile();info.mode=0o644;info.uid=info.gid=0;info.uname=info.gname='';info.mtime=0
            with path.open('rb') as stream:output.addfile(info,stream)
        output.add(folder/'manifest.json',arcname='manifest.json',recursive=False)
    assert verify(folder)==accepted
    record={'status':'PASS_SCHEMA76_SOURCE_ARCHIVE','archive':str(archive),'archive_sha256':sha(archive),'archive_bytes':archive.stat().st_size,'source_fingerprint':accepted['source_fingerprint'],'schema_version':SCHEMA,'file_count':len(accepted['files_sha256'])+1,'provider_requests':0,'vps_sessions':0}
    save(folder/'source-archive.json',record);print(json.dumps(record),flush=True)

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('kind',choices=['vendor','source']);parser.add_argument('--execute',action='store_true');parser.add_argument('--folder',type=Path);args=parser.parse_args()
    if not args.execute:print(json.dumps({'status':'INERT_LOCAL_PAYLOAD_PACKAGING','provider_requests':0,'vps_sessions':0}))
    elif args.kind=='vendor':vendor()
    else:
        assert args.folder;source(args.folder)
