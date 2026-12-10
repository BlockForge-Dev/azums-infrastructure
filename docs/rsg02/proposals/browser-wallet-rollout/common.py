"""Shared local release utilities. Importing this module has no side effects."""
from pathlib import Path
import hashlib, importlib.util, json, os, shutil, subprocess, time

ROOT = Path(__file__).resolve().parents[4]
HERE = Path(__file__).resolve().parent
SCHEMA = 76
RUST = 'rust:1.94.1-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55'
DEBIAN = 'debian:bookworm-slim@sha256:99c0b25c46d0214d5a2091092e7908907dcaecd6a962cde0ac700acee222b6f3'
NODE = 'node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9'
PG = 'postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'

def sha(path):
    digest=hashlib.sha256()
    with Path(path).open('rb') as source:
        for chunk in iter(lambda:source.read(1024*1024),b''):digest.update(chunk)
    return digest.hexdigest()

def fingerprint(value):
    return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(',',':')).encode()).hexdigest()

def save(path,value):
    with Path(path).open('x',encoding='utf-8') as output:json.dump(value,output,indent=2);output.write('\n')

def private(path):
    if os.name=='nt':
        owner=subprocess.check_output(['whoami'],text=True,timeout=10).strip()
        subprocess.run(['icacls',str(path),'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F'],check=True,capture_output=True,timeout=15)

def release_folder(path):
    path=Path(path).resolve()
    assert path.is_relative_to((ROOT/'.local/rsg02').resolve()),'private local release root required'
    assert path.is_dir() and not path.is_symlink()
    return path

def verify(folder):
    folder=release_folder(folder)
    value=json.loads((folder/'manifest.json').read_text(encoding='utf-8'))
    assert value['schema_version']==SCHEMA and value['source_fingerprint']==fingerprint(value['files_sha256'])
    for name,digest in value['files_sha256'].items():
        path=folder/'source'/name
        assert path.resolve().is_relative_to((folder/'source').resolve()) and not path.is_symlink(),name
        assert path.is_file() and sha(path)==digest,'frozen input changed: '+name
    actual=set()
    for path in (folder/'source').rglob('*'):
        if any(part in {'.git','__pycache__'} for part in path.relative_to(folder/'source').parts):continue
        assert not path.is_symlink(),'unlisted source link denied'
        if path.is_file():actual.add(path.relative_to(folder/'source').as_posix())
    assert actual==set(value['files_sha256']),'unlisted/missing frozen source input'
    return value

def run(args,**kwargs):
    return subprocess.run(args,capture_output=True,check=True,timeout=kwargs.pop('timeout',60),**kwargs)

def docker_available():
    try:
        result=run(['docker','version','--format','{{json .}}'],timeout=12)
        value=json.loads(result.stdout)
        return {'status':'AVAILABLE','client':value['Client']['Version'],'server':value['Server']['Version'],'os':value['Server']['Os']}
    except subprocess.TimeoutExpired:return {'status':'TIMEOUT','seconds':12,'daemon_restart_attempted':False}
    except (subprocess.CalledProcessError,KeyError,ValueError):return {'status':'UNAVAILABLE','daemon_restart_attempted':False}

def bounded(args,folder,log_name,seconds=2400,reserve=3.5*2**30):
    """Stop only our owned client process tree, never Docker or other services."""
    folder=release_folder(folder);start=time.monotonic();minimum=shutil.disk_usage(ROOT).free
    assert minimum>4.5*2**30,'4.5 GiB free storage preflight required'
    reason=None;cleanup=None
    with (folder/log_name).open('xb') as log:
        process=subprocess.Popen(args,cwd=ROOT,stdout=log,stderr=subprocess.STDOUT)
        while process.poll() is None:
            minimum=min(minimum,shutil.disk_usage(ROOT).free)
            if minimum<reserve:reason='storage reserve';break
            if time.monotonic()-start>seconds:reason='owned build deadline';break
            time.sleep(.5)
        if reason:
            if os.name=='nt':cleanup=subprocess.run(['taskkill','/PID',str(process.pid),'/T','/F'],capture_output=True,timeout=15).returncode
            else:process.terminate();cleanup=0
            try:process.wait(timeout=15)
            except subprocess.TimeoutExpired:process.kill();process.wait(timeout=5)
        return {'exit_code':process.returncode,'stop_reason':reason,'cleanup_exit_code':cleanup,'minimum_free_bytes':minimum,'reserve_bytes':int(reserve),'elapsed_seconds':round(time.monotonic()-start,3),'log_sha256':sha(folder/log_name),'provider_requests':0,'vps_sessions':0,'deployed':False}

def backup_utilities():
    """Only encrypt/decrypt/DPAPI/backup utilities; no old rollout execution."""
    import sys
    sys.path.insert(0,str(ROOT/'tools'))
    spec=importlib.util.spec_from_file_location('browser_wallet_backup_utils',ROOT/'tools/rsg02_encrypted_backup.py')
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    return module
