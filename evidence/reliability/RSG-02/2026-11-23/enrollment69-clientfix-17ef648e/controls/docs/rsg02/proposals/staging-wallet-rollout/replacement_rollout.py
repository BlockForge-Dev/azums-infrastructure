"""Prepared finite staging rollout; default is inert and no approval is inferred."""
import argparse,base64,datetime,hashlib,json,pathlib,secrets,shlex,shutil,subprocess,time,uuid
import validate_replacement_local as gate
import encrypted_transport as transport
import replacement_clone_probe as clone
from recovery_install import LOADER

ROOT=gate.ROOT;BASE=gate.BASE;HERE=gate.approved.HERE
AUTH=ROOT/'docs/rsg02/preparation-replacement-rollout-authorization.json'
REQUEST=ROOT/'docs/rsg02/PREPARATION-REPLACEMENT-ROLLOUT-APPROVAL.md'
INPUTS=ROOT/'docs/rsg02/preparation-replacement-rollout-inputs.json'
RUN=BASE/'staging-schema69-rollout'

def verify():
    a=json.loads(AUTH.read_text());assert a['status']=='APPROVED_EXACT_SCHEMA69_STAGING_API_ROLLOUT'
    assert gate.approved.f.sha(REQUEST)==a['request_sha256']
    assert gate.approved.f.sha(INPUTS)==a['inputs_sha256'] and a['inputs_sha256'] in REQUEST.read_text()
    b=json.loads(INPUTS.read_text())
    assert all(gate.approved.f.sha(ROOT/name)==digest for name,digest in b['controls'].items())
    assert b['source_sha256']==gate.approved.f.fingerprint(gate.manifest())
    archive=ROOT/b['release']['archive']
    assert archive.is_relative_to(BASE) and archive.stat().st_size==b['release']['archive_bytes']<=128*2**20
    assert gate.approved.f.sha(archive)==b['release']['archive_sha256']
    assert shutil.disk_usage(ROOT).free>3*2**30,'3 GiB local backup headroom required'
    assert b['limits']=={'ssh_sessions':3,'overall_seconds':1800,'export_seconds':180,'restore_seconds':900,'export_bytes':256*2**20}
    return a,b

def bounds():
    value=json.loads((RUN/'execution.json').read_text())
    deadline=datetime.datetime.fromisoformat(value['deadline_utc'])
    assert datetime.datetime.now(datetime.timezone.utc)<deadline,'approved allowance expired'
    return value,deadline

def reserve(action,a):
    execution,deadline=bounds();used=len(list(RUN.glob('ssh-*-reserved.json')))
    assert used<3,'approved connection allowance consumed'
    record={'ssh_slot':used+1,'action':action,'approval_reference':a['approval_reference'],'state':'RESERVED_ONCE_NO_RETRY','provider_requests':0}
    gate.approved.f.controller.save(RUN/('ssh-'+str(used+1)+'-reserved.json'),record)
    gate.approved.f.controller.save(RUN/(action+'-dispatch.json'),record)
    return execution,deadline

def program(b):
    release=b['release'];approved={'source_sha256':b['source_sha256'],'image_ids':b['image_ids'],
        'tag':release['tag'],'archive_sha256':release['archive_sha256'],'archive_bytes':release['archive_bytes'],
        'binary_sha256':release['linux_binary_sha256'],
        'dump_program_hex':gate.approved.f.backup.REMOTE.encode().hex(),
        'service_spec_hex':(HERE/'replacement_service_spec.py').read_bytes().hex(),
        'service_spec_sha256':gate.approved.f.sha(HERE/'replacement_service_spec.py'),
        'grant_delta_base64':base64.b64encode((HERE/'replacement_grants_delta.sql').read_bytes()).decode(),
        'grant_delta_sha256':gate.approved.f.sha(HERE/'replacement_grants_delta.sql')}
    raw=('APPROVED='+repr(approved)+'\n').encode()+(HERE/'replacement_rollout_remote.py').read_bytes()
    compile(raw,'approved_staging69_rollout','exec');return raw

def header(action,execution,deadline):
    return {'action':action,'operation':execution['operation'],'deadline_utc':deadline.isoformat(),
        'foundation_operation':'foundation_continuation_9d4e66ebd0cd'}

def main(action='scope'):
    if action=='scope':
        print(json.dumps({'status':'SEPARATE_EXACT_SCHEMA69_ROLLOUT_APPROVAL_REQUIRED','provider_requests':0,'wallet_creation_authorized':False}));return
    assert action in ('backup','install','recover');a,b=verify()
    if action=='backup':
        assert not RUN.exists();RUN.mkdir();gate.approved.f.backup.protect_private(RUN)
        started=datetime.datetime.now(datetime.timezone.utc)
        gate.approved.f.controller.save(RUN/'execution.json',{'operation':'preparation69_'+uuid.uuid4().hex,
            'started_utc':started.isoformat(),'deadline_utc':(started+datetime.timedelta(seconds=1800)).isoformat()})
    execution,deadline=reserve(action,a);code=program(b);h=header(action,execution,deadline)
    prefix=code.hex().encode()+b'\n'+json.dumps(h).encode()+b'\n'
    command=gate.approved.f.controller.ssh_args()+['python3 -c '+shlex.quote(LOADER)]
    if action=='backup':
        assert (deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()>1200
        backup=gate.approved.f.backup;vault=BASE/'rollout-key-vault';vault.mkdir(exist_ok=True);backup.protect_private(vault)
        key=secrets.token_bytes(32);keypath=vault/(execution['operation']+'.dpapi')
        with keypath.open('xb') as out:out.write(backup.dpapi(key,True))
        assert backup.dpapi(keypath.read_bytes(),False)==key
        archive=RUN/'database.pgcustom.azenc';result={'status':'FAIL_OR_UNCERTAIN_NO_RETRY','provider_requests':0}
        try:
            result['export']=transport.export(command,prefix,archive,key,seconds=180)
            probe=clone.make_probe(RUN,time.monotonic()+900,b['release']['image_id'])
            result['restore']=backup.restore(archive,key,RUN,time.monotonic()+900,post_restore=probe)
            assert result['restore']['post_restore_probe']['migrations_before']==68
            assert result['restore']['post_restore_probe']['migrations_after']==69
            assert result['restore']['post_restore_probe']['original_column_values_unchanged']
            assert result['restore']['post_restore_probe']['original_sequences_unchanged']
            result.update(status='PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA69_PROOF',archive_sha256=backup.sha(archive))
        except transport.ExportFailure as error:result['transport']=error.facts
        finally:
            gate.approved.f.controller.save(RUN/'backup-result.json',result)
            print(json.dumps({'status':result['status'],'provider_requests':0}),flush=True)
        assert result['status']=='PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA69_PROOF'
        return
    if action=='install':
        accepted=json.loads((RUN/'backup-result.json').read_text())
        assert accepted['status']=='PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA69_PROOF'
        assert gate.approved.f.backup.sha(RUN/'database.pgcustom.azenc')==accepted['archive_sha256']
        h['clone_before_snapshot']={name:accepted['restore'][name] for name in ('tables','sequences_sha256')}
        image=ROOT/b['release']['archive'];payload=code.hex().encode()+b'\n'+json.dumps(h).encode()+b'\n'+image.read_bytes()
    else:payload=prefix
    maximum=min(600 if action=='install' else 180,(deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds())
    result={'status':'FAIL_OR_UNCERTAIN_NO_RETRY','provider_requests':0}
    try:
        process=subprocess.run(command,input=payload,capture_output=True,timeout=maximum)
        result.update(exit_code=process.returncode,stderr_sha256=hashlib.sha256(process.stderr).hexdigest(),stdout_sha256=hashlib.sha256(process.stdout).hexdigest())
        assert len(process.stdout)<=100000
        if process.returncode==0:
            result['result']=json.loads(process.stdout);result['status']=result['result']['status']
    finally:
        gate.approved.f.controller.save(RUN/(action+'-result.json'),result);print(json.dumps(result),flush=True)

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('action',nargs='?',default='scope',choices=['scope','backup','install','recover']);main(parser.parse_args().action)
