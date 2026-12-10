"""Bounded binary stdin receiver/extractor for new owned candidate areas only.

Header line: action=receive_vendor|receive_source, archive_sha256, archive_bytes,
file_count, and (for source) source_fingerprint. Binary archive follows exactly.
The pinned SSH loader supplies this reviewed code; no shell or service action.
"""
from pathlib import Path,PurePosixPath
import hashlib,json,os,re,signal,sys,tarfile,uuid
BASE=Path('/opt/azums/rsg02/browser-wallet-rollout')
MAX_ARCHIVE=512*2**20;MAX_UNPACKED=2*2**30;MAX_MEMBERS=120000
def sha(path):
    h=hashlib.sha256()
    with path.open('rb') as source:
        for data in iter(lambda:source.read(1048576),b''):h.update(data)
    return h.hexdigest()
def canonical(value):return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(',',':')).encode()).hexdigest()
def safe_member(member):
    path=PurePosixPath(member.name)
    assert not path.is_absolute() and path.parts and all(p not in ('','..','.') for p in path.parts)
    assert '\\' not in member.name and ':' not in member.name and not member.issym() and not member.islnk()
    assert member.isdir() or member.isfile()
    assert member.size>=0 and member.size<=128*2**20
    return path
def extract(archive,target,count):
    assert not target.exists();target.mkdir(mode=0o700)
    with tarfile.open(archive,'r:*') as source:
        members=source.getmembers();assert len(members)==count<=MAX_MEMBERS
        names=set();total=0
        for member in members:
            relative=safe_member(member);assert relative.as_posix() not in names;names.add(relative.as_posix());total+=member.size;assert total<=MAX_UNPACKED
        for member in members:
            relative=safe_member(member);destination=target/relative.as_posix();assert destination.resolve().is_relative_to(target.resolve())
            if member.isdir():destination.mkdir(mode=0o755,parents=True,exist_ok=True);continue
            destination.parent.mkdir(mode=0o755,parents=True,exist_ok=True)
            with destination.open('xb') as output:
                stream=source.extractfile(member);remaining=member.size
                while remaining:
                    data=stream.read(min(1048576,remaining));assert data;output.write(data);remaining-=len(data)
            destination.chmod(0o644)
    return names
def validate_spec(spec):
    assert spec['action'] in ('receive_vendor','receive_source','receive_frontend')
    assert re.fullmatch(r'[a-f0-9]{64}',spec['archive_sha256']) and 0<spec['archive_bytes']<=MAX_ARCHIVE
    assert isinstance(spec['file_count'],int) and 0<spec['file_count']<=MAX_MEMBERS

def accept_archive(spec,archive,folder,unpacked_name='unpacked',result_name='result.json'):
    validate_spec(spec)
    assert archive.is_file() and not archive.is_symlink() and archive.stat().st_size==spec['archive_bytes']
    assert sha(archive)==spec['archive_sha256']
    unpacked=folder/unpacked_name;names=extract(archive,unpacked,spec['file_count'])
    if spec['action']=='receive_vendor':
        manifest=json.loads((unpacked/'vendor-manifest.json').read_text());assert manifest['kind']=='public_cargo_vendor'
        assert names==set(manifest['files_sha256'])|{'vendor-manifest.json'}
        for name,value in manifest['files_sha256'].items():assert sha(unpacked/name)==value
        result={'status':'PASS_VERIFIED_PUBLIC_VENDOR_RECEIVED','vendor':str(unpacked/'vendor'),'cargo_lock_sha256':manifest['cargo_lock_sha256'],'packages':manifest['packages']}
    elif spec['action']=='receive_frontend':
        manifest=json.loads((unpacked/'artifact.json').read_text());assert manifest['schema_version']==76 and manifest['source_fingerprint']==spec['source_fingerprint']
        assert re.fullmatch(r'[a-f0-9]{64}',spec['source_fingerprint'])
        assert names==set(manifest['files_sha256'])|{'artifact.json'}
        for name,value in manifest['files_sha256'].items():assert sha(unpacked/name)==value
        result={'status':'PASS_VERIFIED_FRONTEND_CONTEXT_RECEIVED','context':str(unpacked),'source_fingerprint':manifest['source_fingerprint']}
    else:
        manifest=json.loads((unpacked/'manifest.json').read_text());assert manifest['schema_version']==76
        assert re.fullmatch(r'[a-f0-9]{64}',spec['source_fingerprint']) and canonical(manifest['files_sha256'])==manifest['source_fingerprint']==spec['source_fingerprint']
        assert names=={'source/'+n for n in manifest['files_sha256']}|{'manifest.json'}
        for name,value in manifest['files_sha256'].items():assert sha(unpacked/'source'/name)==value
        target=BASE/spec['source_fingerprint'];assert not target.exists() and target.parent.resolve()==BASE.resolve()
        os.rename(unpacked,target)
        result={'status':'PASS_VERIFIED_SCHEMA76_SOURCE_RECEIVED','folder':str(target),'source_fingerprint':manifest['source_fingerprint']}
    result.update(archive_sha256=sha(archive),archive_bytes=archive.stat().st_size,file_count=spec['file_count'],provider_requests=0,service_changes=0)
    with (folder/result_name).open('x') as output:json.dump(result,output,indent=2)
    print(json.dumps(result),flush=True)
    return result

def receive_existing(spec,archive):
    """Accept an already uploaded fixed owned file; no stdin transport retry."""
    validate_spec(spec);archive=Path(archive)
    assert BASE.is_absolute() and not BASE.is_symlink() and BASE.resolve()==BASE
    assert archive.is_absolute() and archive.resolve()==archive and archive.name=='payload.tar.gz'
    assert archive.parent.parent==BASE/'incoming' and archive.parent.resolve().is_relative_to(BASE/'incoming')
    assert not archive.parent.is_symlink() and not archive.is_symlink()
    ident=uuid.uuid4().hex[:8]
    return accept_archive(spec,archive,archive.parent,'unpacked-existing-'+ident,'result-existing-'+ident+'.json')

def receive():
    signal.alarm(180)
    header=sys.stdin.buffer.readline(16385);assert header.endswith(b'\n') and len(header)<=16384
    spec=json.loads(header);validate_spec(spec)
    assert BASE.is_absolute() and not BASE.is_symlink() and BASE.resolve()==BASE;BASE.mkdir(mode=0o700,parents=True,exist_ok=True)
    incoming=BASE/'incoming';incoming.mkdir(mode=0o700,exist_ok=True);assert not incoming.is_symlink()
    folder=incoming/(spec['archive_sha256'][:16]+'-'+uuid.uuid4().hex[:8]);folder.mkdir(mode=0o700)
    archive=folder/'payload.tar.gz';remaining=spec['archive_bytes'];digest=hashlib.sha256()
    with archive.open('xb') as output:
        while remaining:
            data=sys.stdin.buffer.read(min(1048576,remaining));assert data;digest.update(data);output.write(data);remaining-=len(data)
        output.flush();os.fsync(output.fileno())
    assert digest.hexdigest()==spec['archive_sha256'];assert not sys.stdin.buffer.read(1),'unexpected binary frame suffix'
    return accept_archive(spec,archive,folder)

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--existing-file',type=Path);parser.add_argument('--spec-json');args=parser.parse_args()
    if args.existing_file:
        assert args.spec_json;signal.alarm(180);receive_existing(json.loads(args.spec_json),args.existing_file)
    else:receive()
