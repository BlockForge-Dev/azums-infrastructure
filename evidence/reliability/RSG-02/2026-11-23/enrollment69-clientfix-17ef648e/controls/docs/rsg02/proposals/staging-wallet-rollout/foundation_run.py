"""Bounded execution journal for the separately approved foundation rollout.

Preflight is read-only. Mutating phases are separate, guarded operations.
No provider calls, retries, production actions or secret values are emitted.
"""
import argparse,datetime,hashlib,json,os,pathlib,subprocess,sys,time,uuid
ROOT=pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources,protect_private
from rsg02_release import fingerprint,sha
BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960'
AUTH=ROOT/'docs/rsg02/foundation-rollout-authorization.json'
SOURCE='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
REQUEST='52dd1d5797d73236c859ccb1611c15d4b4b4c792cc4c65b4862307941104984d'
def save(path,value):
    with path.open('x',encoding='utf-8') as f:
        json.dump(value,f,indent=2);f.write('\n');f.flush();os.fsync(f.fileno())
def authorize():
    a=json.loads(AUTH.read_text(encoding='utf-8'))
    assert a['status']=='APPROVED_EXACT_FOUNDATION_ROLLOUT_ONLY' and a['request_sha256']==REQUEST
    assert sha(ROOT/a['request'])==REQUEST and fingerprint(sources())==SOURCE
    assert a['authority']['staging_foundation_changes'] and not a['authority']['provider_calls']
    return a
def ssh_args():
    state=json.loads((ROOT/'.local/launch/ssh-state.json').read_text())
    prior=json.loads((BASE/'host-inventory.json').read_text())
    assert state['host']==prior['scope']['destination'] and state['user']==prior['scope']['account']
    return [str(pathlib.Path(os.environ['SYSTEMROOT'])/'System32/OpenSSH/ssh.exe'),'-F','NUL','-T','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes','-o','UserKnownHostsFile='+str(ROOT/'.local/deploy-keys/known_hosts'),'-o','GlobalKnownHostsFile=NUL','-o','UpdateHostKeys=no','-o','IdentitiesOnly=yes','-o','IdentityAgent=none','-o','ForwardAgent=no','-o','ClearAllForwardings=yes','-o','ConnectionAttempts=1','-o','ConnectTimeout=12','-i',state['private_key'],state['user']+'@'+state['host']]
def preflight():
    approval=authorize();pointer=BASE/'foundation-current-execution.json'
    assert not pointer.exists(),'Inspect existing execution; do not dispatch a second preflight'
    folder=BASE/('foundation-execution-'+datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%SZ')+'-'+uuid.uuid4().hex[:6]);folder.mkdir();protect_private(folder)
    start=datetime.datetime.now(datetime.timezone.utc)
    receipt={'operation':'APPROVED_STAGING_FOUNDATION','approval_reference':approval['approval_reference'],'request_sha256':REQUEST,'source_sha256':SOURCE,'started_utc':start.isoformat(),'deadline_utc':(start+datetime.timedelta(seconds=2700)).isoformat(),'ssh_sessions_reserved':1,'state':'PREFLIGHT_DISPATCHING_ONCE','folder':folder.relative_to(ROOT).as_posix(),'provider_requests':0,'live_mutations':False}
    remote=pathlib.Path(__file__).with_name('inspect-staging.py');assert sha(remote)=='89828c766bf5249ed32d3f067b57cd81d6b6ee7356c5e8336f75fec98ed1813b'
    save(pointer,receipt);save(folder/'preflight-dispatch.json',receipt)
    begin=time.monotonic()
    try:
        p=subprocess.run(ssh_args()+['python3 -'],input=remote.read_bytes(),capture_output=True,timeout=180)
        save(folder/'preflight-transport.json',{'exit_code':p.returncode,'elapsed_seconds':round(time.monotonic()-begin,3),'stderr_sha256':hashlib.sha256(p.stderr).hexdigest(),'stdout_sha256':hashlib.sha256(p.stdout).hexdigest(),'provider_requests':0})
        assert p.returncode==0 and len(p.stdout)<160000,'Read-only preflight failed; do not retry'
        value=json.loads(p.stdout);assert value['mutations'] is False and value['provider_requests']==0
        save(folder/'preflight.json',value)
        save(folder/'preflight-result.json',{'status':'PASS_READONLY_PREFLIGHT_AWAITING_REVIEW','provider_requests':0,'live_mutations':False})
        print(json.dumps({'status':'PASS_READONLY_PREFLIGHT_AWAITING_REVIEW','folder':folder.relative_to(ROOT).as_posix(),'ssh_sessions_used':1,'provider_requests':0,'live_mutations':False}),flush=True)
    except BaseException as e:
        save(folder/'preflight-failed.json',{'status':'FAIL_OR_UNCERTAIN_NO_RETRY','failure_type':type(e).__name__,'provider_requests':0,'live_mutations':False});raise
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('phase',choices=['preflight']);a=p.parse_args();preflight()
