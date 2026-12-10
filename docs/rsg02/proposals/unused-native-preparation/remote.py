"""Finite private bridge into the tested Rust native-window commands.

No standalone activation. The approved local controller supplies the frozen
libraries, actual installed image and request-specific review. No public API.
"""
import base64
import hashlib
import json
import os
import pathlib
import re
import signal
import subprocess
import sys
import time
from urllib.request import build_opener,ProxyHandler

BASE = pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
W = 'f304f991-ba19-400b-85e6-334f6a06808c'
D = '2f9b4852-0156-4c24-b3a0-b773225341e8'
G = '314db30e-3943-47f9-9409-8db7f479451b'
E = '9742feda-e642-423e-b492-e6fbecb075f3'
ORG = 'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
OWNER = '163af4f1-ed18-4aad-ba8f-a791e2464c2e'
PARENT = '60d45888-5f74-48f4-bfcf-104c6ff09050'
SOURCE = 'f351454ff6321d386baecee28e7da0e9cfb2cdd9c55d37740e4d5bb1f5b50e3b'
POLICY = 'f175b77bb3556f7c0f0404111232c73ac5ac2a2a5bf3922a748705e2810ad8a0'


def require(ok, message):
    if not ok:
        raise ValueError(message)


def save(path, value):
    with path.open('x', encoding='utf-8') as output:
        json.dump(value, output, indent=2)
        output.flush()
        os.fsync(output.fileno())


def libraries(config):
    def load(name):
        raw = bytes.fromhex(config['libraries'][name]['hex'])
        require(hashlib.sha256(raw).hexdigest() == config['libraries'][name]['sha256'], 'library binding mismatch')
        return raw.decode()
    operator = {'__name__':'reviewed_native73_command'}
    exec(compile(load('operator'), 'reviewed_native73_command', 'exec'), operator)
    reader = {'__name__':'reviewed_existing_reader'}
    exec(compile(load('reader'), 'reviewed_existing_reader', 'exec'), reader)
    service = {'existing_reader':reader['prepare'], '__name__':'reviewed_native73_service'}
    original = load('service')
    line = 'from finalization_wallet_reader import prepare as existing_reader\n'
    require(original.count(line) == 1, 'exact service adapter required')
    exec(compile(original.replace(line,''), 'reviewed_native73_service', 'exec'), service)
    return operator, service


class Session:
    def __init__(self, config):
        require(config['source_sha256'] == SOURCE and config['policy_sha256'] == POLICY, 'tested source and approved policy required')
        require(config['window_id'] == W and config['disposition_id'] == D, 'one exact planned native window required')
        require(re.fullmatch('preparation73_[a-f0-9]{32}',config['rollout_operation']) is not None, 'installed rollout required')
        for key in ['founder_decision_sha256','root_credential_sha256','transport_evidence_sha256']:
            require(re.fullmatch('[a-f0-9]{64}',config[key]) is not None, 'exact evidence digests required')
        self.config = config
        self.end = time.monotonic()+1800
        self.operator, self.service = libraries(config)
        self.folder = BASE/('native73_'+W)
        self.rollout = BASE/config['rollout_operation']
        self.foundation = BASE/'foundation_continuation_9d4e66ebd0cd'
        self.image = config['image_id']
        self.watcher = 'azums-native73-watchdog-'+W
        self.started_watcher = False
        self.queries = 0
        completed = json.loads((self.rollout/'completed.json').read_text())
        require(completed['status']=='PASS_APPROVED_SCHEMA73_API_UPGRADE' and completed['source_sha256']==SOURCE and completed['image_id']==self.image, 'actual installed repair required')
        self.spec = json.loads((self.rollout/'api73.compose.json').read_text())
        self.common = self.spec['services']['api']
        require(self.common['image']==self.image and len(self.common['volumes'])==3, 'ordinary restricted API required')
        old = json.loads((self.foundation/'containers-before.private.json').read_text())['api']
        environment = dict(v.split('=',1) for v in old['Config']['Env'] if '=' in v)
        mounts = [m for m in old['Mounts'] if m['Destination']==environment['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE'] and not m['RW']]
        require(len(mounts)==1, 'existing readonly provider principal required')
        self.provider = mounts[0]['Source']
        self.pg = json.loads(self.call(['docker','inspect','azums-staging-postgres-1']))[0]['Image']

    def call(self, args, seconds=45, **kwargs):
        remaining = self.end-time.monotonic()
        require(remaining>0, 'finite native session ended')
        result = subprocess.run(args,capture_output=True,timeout=min(seconds,remaining),**kwargs)
        require(result.returncode==0, 'private command failed; no automatic retry')
        require(len(result.stdout)<=131072, 'bounded operator output required')
        return result.stdout

    def sql(self, query, *, runtime=False):
        require(query.lstrip().upper().startswith('SELECT '), 'bridge SQL is read-only')
        url = pathlib.Path(next(m['source'] for m in self.common['volumes'] if m['target']=='/run/secrets/database_url')) if runtime else self.foundation/'private/operator_database_url'
        args = ['docker','run','--pull=never','--rm','-i','--user','10001:10001','--network','azums-staging_backend',
                '--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL',
                '--security-opt','no-new-privileges:true','--ulimit','core=0','--tmpfs','/tmp:size=16m',
                '-e','PGCONNECT_TIMEOUT=5','--mount','type=bind,source='+str(url)+',target=/run/secrets/operator_database_url,readonly',
                self.pg,'sh','-c','export PGOPTIONS="-c statement_timeout=10000 -c lock_timeout=1000 -c default_transaction_read_only=on"; exec psql "$(cat /run/secrets/operator_database_url)" -XqAt -v ON_ERROR_STOP=1']
        return self.call(args,30,input=query.encode()).decode().strip()

    def preflight(self):
        actual=json.loads(self.call(['docker','inspect','azums-staging-api-1']))[0]
        require(actual['Image']==self.image and actual['State']['Running'], 'tested API must be running')
        require(len(actual['Mounts'])==3, 'no provider/operator mounts on API')
        require(self.sql("SELECT count(*)||'|'||max(version) FROM _sqlx_migrations WHERE success;")=='73|73', 'exact schema73 required')
        require(self.sql("SELECT state||'|'||dispatch_attempts||'|'||(closed_at IS NOT NULL)::text FROM turnkey_oneoff_creations WHERE id='"+G+"';")=='unknown|1|true', 'original unknown guard retained')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id='"+G+"';")=='1', 'only the exact old unused window may exist')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE id='e285f262-5e19-464c-a2d4-526b01feec1c' AND state='expired' AND closed_at IS NOT NULL AND dispatch_attempts=0 AND reserved_at IS NULL AND dispatch_started_at IS NULL AND provider_activity IS NULL;")=='1', 'old preparation must be conclusively never reserved')
        require(self.sql("SELECT count(*) FROM turnkey_native_provider_replies;")=='0', 'no previous provider reply may exist')
        require(self.sql("SELECT count(*) FROM turnkey_native_unused_preparation_reviews;")=='0', 'no prior replacement review may exist')
        os.umask(0o077)
        if self.folder.exists():
            require(self.config.get('unarmed_preflight_continuation') is True, 'previous session requires proven unarmed continuation')
            require(not any((self.folder/name).exists() for name in ['review-native-window.json','prepare-started.json','reserve-started.json','submit-started.json']), 'an armed or attempted window cannot be replaced')
            prior=json.loads((self.folder/'execution.json').read_text())
            require(prior['window_id']==W and prior['source_sha256']==SOURCE and prior['founder_decision_sha256']==self.config['founder_decision_sha256'], 'same approved exact unarmed case required')
            require(self.sql("SELECT count(*) FROM turnkey_device_request_dispositions WHERE id='"+D+"';")=='0', 'no prior disposition may be replaced')
            save(self.folder/'unarmed-preflight-continuation.json',{'reason':'Prior session ended before preparation or provider reads; original execution retained','window_id':W,'source_sha256':SOURCE,'at_epoch':int(time.time())})
        else:
            self.folder.mkdir(mode=0o700)
            save(self.folder/'execution.json',{'window_id':W,'source_sha256':SOURCE,'founder_decision_sha256':self.config['founder_decision_sha256'],'creation_limit':1,'provider_read_ceiling':40,'funds_authorized':False,'started_epoch':int(time.time())})
        return {'status':'PASS_NATIVE73_PREFLIGHT_NO_WINDOW_ISSUED','provider_reads':0,'window_started':False,'server_epoch':int(time.time())}

    def start_watchdog(self):
        require(not self.started_watcher, 'one runtime watchdog only')
        end=int(time.time())+1020
        args=['docker','run','--pull=never','-d','--name',self.watcher,'--label','azums.test=native73-window-watchdog',
              '--network','azums-staging_backend','--read-only','--memory','256m','--cpus','0.25','--pids-limit','128',
              '--cap-drop','ALL','--security-opt','no-new-privileges:true','--ulimit','core=0','--tmpfs','/tmp:size=16m']
        for mount in self.common['volumes']:
            require(mount['read_only'], 'runtime mounts must remain readonly')
            args+=['--mount','type=bind,source='+mount['source']+',target='+mount['target']+',readonly']
        for k,v in self.common['environment'].items():
            args+=['-e',k+'='+v]
        script='end='+str(end)+'; while [ "$(date +%s)" -lt "$end" ]; do azums-api provider-oneoff watchdog || exit 1; sleep 1; done; azums-api provider-oneoff watchdog'
        self.call(args+[self.image,'sh','-c',script])
        self.started_watcher=True
        for _ in range(20):
            if self.sql("SELECT EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '5 seconds' AND observed_at<=clock_timestamp());")=='t':
                return
            time.sleep(.2)
        raise ValueError('no fresh watchdog heartbeat; no arming')

    def command(self, action, *, stdin=None, activity=None):
        path=self.folder/(action+'-started.json')
        require(not path.exists(), 'exact action already consumed; inspect original outcome')
        prepared=self.operator['prepare'](self.common,image_id=self.image,source_sha256=SOURCE,window_id=W,policy_sha256=POLICY,
            execution_approved=True,provider_source=self.provider,action=action,activity_id=activity,stdin=stdin)
        require(self.queries+prepared.provider_read_ceiling<=40, 'provider read ceiling exhausted')
        save(path,{'action':action,'provider_read_ceiling':prepared.provider_read_ceiling,'submission_ceiling':prepared.provider_submission_ceiling,'at_epoch':int(time.time()),'no_retry':True})
        self.queries+=prepared.provider_read_ceiling
        output=self.call(prepared.args,60,input=prepared.stdin)
        value=json.loads(output) if output.strip() else {'window_id':W,'closed':action=='close','provider_requests':0}
        save(self.folder/(action+'-result.json'),value)
        return value

    def append_review(self, approval):
        require(not (self.folder/'replacement-review-started.json').exists(), 'replacement review already consumed')
        for key in ['founder_decision_sha256','reviewed_policy_sha256']:
            require(re.fullmatch('[a-f0-9]{64}',approval[key]) is not None, 'exact review digests required')
        issued,expires=approval['issued_epoch'],approval['expires_epoch']
        require(type(issued) is int and type(expires) is int and expires-issued==900, 'original fixed review expiry required')
        statement="INSERT INTO turnkey_native_unused_preparation_reviews(id,attempt_id,previous_window_id,replacement_window_id,replacement_disposition_id,founder_decision_sha256,reviewed_policy_sha256,issued_epoch,expires_epoch) VALUES('49c1060f-197f-4b65-8f83-f47453be49a1','"+G+"','e285f262-5e19-464c-a2d4-526b01feec1c','"+W+"','"+D+"','"+approval['founder_decision_sha256']+"','"+approval['reviewed_policy_sha256']+"',"+str(issued)+","+str(expires)+");"
        save(self.folder/'replacement-review-started.json',{'review_id':'49c1060f-197f-4b65-8f83-f47453be49a1','statement_sha256':hashlib.sha256(statement.encode()).hexdigest(),'automatic_retry':False})
        args=['docker','run','--pull=never','--rm','-i','--user','10001:10001','--network','azums-staging_backend',
          '--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',
          '--ulimit','core=0','--tmpfs','/tmp:size=16m','-e','PGCONNECT_TIMEOUT=5',
          '--mount','type=bind,source='+str(self.foundation/'private/operator_database_url')+',target=/run/secrets/operator_database_url,readonly',
          self.pg,'sh','-c','export PGOPTIONS="-c statement_timeout=10000 -c lock_timeout=1000"; exec psql "$(cat /run/secrets/operator_database_url)" -XqAt -v ON_ERROR_STOP=1']
        self.call(args,30,input=statement.encode())
        save(self.folder/'replacement-review-result.json',{'review_id':'49c1060f-197f-4b65-8f83-f47453be49a1','appended':True,'expires_epoch':expires})

    def prepare(self):
        require(not (self.folder/'review-native-window.json').exists(), 'no rearming')
        self.start_watchdog()
        issued=int(time.time())
        approval={k:self.config[k] for k in ['founder_decision_sha256','root_credential_sha256','transport_evidence_sha256']}
        approval.update(window_id=W,disposition_id=D,attempt_id=G,enrollment_id=E,organization_id=ORG,owner_id=OWNER,provider_parent=PARENT,
                        reviewed_policy_sha256=POLICY,issued_epoch=issued,expires_epoch=issued+900,
                        one_unfunded_creation_only=True,encrypted_native_handoff_approved=True)
        review_path=self.folder/'review-native-window.json'
        save(review_path,approval)
        # The tested image runs as UID10001 with all capabilities dropped.
        # Keep this exact scope readonly and readable by that principal.
        os.chown(review_path,10001,10001)
        os.chmod(review_path,0o400)
        self.append_review(approval)
        result=self.command('prepare')
        body=self.sql("SELECT request_document FROM turnkey_native_device_windows WHERE id='"+W+"' AND state='prepared' AND dispatch_attempts=0;")
        require(hashlib.sha256(body.encode()).hexdigest()==result['request_sha256'], 'server frozen request hash mismatch')
        return {**result,'body':body}

    def connect(self):
        resolution=json.loads((self.folder/'reconcile-result.json').read_text())
        require(all(resolution.get(k) is True for k in ['customer_root_verified','exactly_one_child_added','delegated_policies_absent']), 'genuine fresh provider reconciliation required')
        require(self.sql("SELECT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions r JOIN turnkey_native_device_windows w ON r.device_window_id=w.id WHERE w.id='"+W+"' AND r.attempt_id='"+G+"' AND w.dispatch_attempts=1 AND w.dispatch_started_at IS NOT NULL AND r.provider_activity=(SELECT p.provider_activity FROM turnkey_native_provider_replies p WHERE p.window_id=w.id));")=='t', 'exact durable consumed-window resolution and original reply required')
        spec=self.service['prepare_reader'](self.spec,self.image,SOURCE,{'source':self.provider,'read_only':True},resolution,device_window_bound=True)
        save(self.folder/'reader.compose.json',spec)
        self.call(['docker','compose','-p','azums-staging','-f',str(self.folder/'reader.compose.json'),'up','-d','--no-deps','--pull','never','api'],90)
        opener=build_opener(ProxyHandler({}))
        for _ in range(60):
            actual=json.loads(self.call(['docker','inspect','azums-staging-api-1']))[0]
            require(actual['Image']==self.image, 'metadata API image changed')
            address=actual['NetworkSettings']['Networks']['azums_hosted_ingress']['IPAddress']
            try:
                with opener.open('http://'+address+':8080/health/ready',timeout=1) as response:
                    if response.status==200 and json.load(response).get('environment')=='staging':break
            except Exception:
                pass
            time.sleep(.25)
        else:
            raise ValueError('metadata API is not ready; preserve original provider result')
        expected=spec['services']['api']
        require({(m['Source'],m['Destination'],not m['RW']) for m in actual['Mounts']}=={(m['source'],m['target'],m['read_only']) for m in expected['volumes']}, 'exact four readonly metadata mounts required')
        environment=dict(v.split('=',1) for v in actual['Config']['Env'] if '=' in v)
        require({k:v for k,v in environment.items() if k.startswith('AZUMS_')}==expected['environment'], 'ordinary API authority must match metadata-only specification')
        return {'metadata_reader_enabled':True,'financial_dispatch_enabled':False,'provider_creations':0}

    def finish(self):
        q="SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.id='"+E+"' AND e.state='connected' AND (SELECT count(*) FROM native_wallet_accounts a WHERE a.enrollment_id=e.id AND a.organization_id=e.organization_id)=2 AND EXISTS(SELECT 1 FROM native_wallet_ownership_proofs p JOIN native_wallet_ownership_requests r ON r.id=p.request_id AND r.organization_id=p.organization_id WHERE p.enrollment_id=e.id AND p.organization_id=e.organization_id AND r.enrollment_id=e.id AND r.registration_sha256=e.attestation_sha256 AND r.public_key_sha256=p.public_key_sha256));"
        require(self.sql(q,runtime=True)=='t', 'genuine customer possession proof still required')
        value={'status':'PASS_FIRST_CUSTOMER_WALLET_CREATED_CONNECTED_AND_OWNERSHIP_VERIFIED','window_id':W,'accounts':2,'unfunded':True,'signing_authorized':False}
        save(self.folder/'accepted.json',value)
        return value

    def cleanup(self):
        # The database watchdog independently expires the window. No guard is
        # reset and no provider policy/credential was added by this bridge.
        closed=not (self.folder/'prepare-started.json').exists()
        if self.folder.exists() and not closed and not (self.folder/'close-started.json').exists():
            try:
                self.command('close')
                closed=True
            except Exception:
                pass
        # Keep its independent absolute deadline if explicit closure is uncertain.
        if self.started_watcher and closed:
            try:
                self.call(['docker','stop','--time','3',self.watcher],15)
                self.call(['docker','rm',self.watcher],15)
            except Exception:
                pass


def run(config):
    session=Session(config)
    signal.signal(signal.SIGALRM,lambda *_:(_ for _ in ()).throw(TimeoutError('finite private native session expired')))
    signal.alarm(1800)
    try:
        print(json.dumps({'action':'preflight','status':'complete','result':session.preflight()}),flush=True)
        while True:
            raw=sys.stdin.buffer.readline(131073)
            if not raw:
                return
            require(len(raw)<=131072, 'bounded command required')
            value=json.loads(raw)
            action=value['action']
            if action=='prepare':
                result=session.prepare()
            elif action in ['reserve','status','close']:
                result=session.command(action)
            elif action=='submit':
                payload=base64.b64decode(value['stdin_base64'],validate=True)
                require(0<len(payload)<=65536, 'bounded memory-only submission required')
                result=session.command('submit',stdin=payload)
            elif action=='reconcile':
                result=session.command('reconcile',activity=value['activity_id'])
            elif action=='connect-reader':
                result=session.connect()
            elif action=='finish':
                result=session.finish()
            else:
                raise ValueError('unsupported native action')
            print(json.dumps({'action':action,'status':'complete','result':result}),flush=True)
            if action in ['close','finish']:
                return
    finally:
        signal.alarm(0)
        session.cleanup()


if __name__=='__main__':
    raise SystemExit('Requires approved controller; import alone performs no external action')
