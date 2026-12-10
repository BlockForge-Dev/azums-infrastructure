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
W = 'ce808f9d-ec5c-4af6-a187-8d625930ea78'
D = '15cba5d4-3408-4ce8-bb2e-952d5e8dbdb2'
G = '314db30e-3943-47f9-9409-8db7f479451b'
E = '9742feda-e642-423e-b492-e6fbecb075f3'
ORG = 'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
OWNER = '163af4f1-ed18-4aad-ba8f-a791e2464c2e'
PARENT = '60d45888-5f74-48f4-bfcf-104c6ff09050'
SOURCE = '943ecdab33bea97f62f9cdff167b0a93fda59e61bb40c94d88d6032a101bc646'
POLICY = '028af872183c371c4b075d86a89b34178d5a1bf3944a36237e93a7dab776f1dc'
SETUP='f772447f-67d8-402d-bcf9-fe94cb65c45b'
PLANS=[{'ordinal': 1, 'preparation_id': '6d30f379-4ddf-4b05-b6a0-297310c2015f', 'window_id': 'ce808f9d-ec5c-4af6-a187-8d625930ea78', 'disposition_id': '15cba5d4-3408-4ce8-bb2e-952d5e8dbdb2'}, {'ordinal': 2, 'preparation_id': 'c070d888-4047-48d5-a5c9-bd886805c79f', 'window_id': '12155b6c-0345-4153-a2b3-3d98db1def9d', 'disposition_id': '495708c3-64b5-49bd-8c71-7efb1a180327'}, {'ordinal': 3, 'preparation_id': 'f1fcd6a0-fdc2-4c75-9b64-e2bf760dce9f', 'window_id': 'f6b08b4d-05d3-4ba7-8e9b-0cc4d2756e3a', 'disposition_id': 'da823c75-8736-4ba9-b975-24cf7852ba42'}]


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
    operator = {'__name__':'reviewed_native74_command'}
    exec(compile(load('operator'), 'reviewed_native74_command', 'exec'), operator)
    reader = {'__name__':'reviewed_existing_reader'}
    exec(compile(load('reader'), 'reviewed_existing_reader', 'exec'), reader)
    service = {'existing_reader':reader['prepare'], '__name__':'reviewed_native74_service'}
    original = load('service')
    line = 'from finalization_wallet_reader import prepare as existing_reader\n'
    require(original.count(line) == 1, 'exact service adapter required')
    exec(compile(original.replace(line,''), 'reviewed_native74_service', 'exec'), service)
    return operator, service


class Session:
    def __init__(self, config):
        global W,D
        ordinal=config.get('preparation_ordinal')
        require(type(ordinal) is int and 1<=ordinal<=3,'one reviewed preparation ordinal required')
        require(config.get('setup_session_id')==SETUP,'exact setup session required')
        plan=PLANS[ordinal-1];W,D=plan['window_id'],plan['disposition_id']
        require(type(config.get('execution_expires_epoch')) is int and config['execution_expires_epoch']>int(time.time())+360,'finite approved execution required')
        require(config['source_sha256'] == SOURCE and config['policy_sha256'] == POLICY, 'tested source and approved policy required')
        require(config['window_id'] == W and config['disposition_id'] == D, 'one exact planned native window required')
        require(re.fullmatch('preparation74_[a-f0-9]{32}',config['rollout_operation']) is not None, 'installed rollout required')
        for key in ['founder_decision_sha256','root_credential_sha256','transport_evidence_sha256']:
            require(re.fullmatch('[a-f0-9]{64}',config[key]) is not None, 'exact evidence digests required')
        self.config = config
        self.end = time.monotonic()+min(1800,config['execution_expires_epoch']-time.time())
        self.operator, self.service = libraries(config)
        self.folder = BASE/('native74_'+W)
        self.rollout = BASE/config['rollout_operation']
        self.foundation = BASE/'foundation_continuation_9d4e66ebd0cd'
        self.image = config['image_id']
        self.watcher = 'azums-native74-watchdog-'+W
        self.started_watcher = False
        self.queries = 0
        completed = json.loads((self.rollout/'completed.json').read_text())
        require(completed['status']=='PASS_APPROVED_SCHEMA74_API_UPGRADE' and completed['source_sha256']==SOURCE and completed['image_id']==self.image, 'actual installed repair required')
        self.spec = json.loads((self.rollout/'api74.compose.json').read_text())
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
        require(len(actual['Mounts'])==3, 'no provider/operator authority on ordinary API')
        require(self.sql("SELECT count(*)||'|'||max(version) FROM _sqlx_migrations WHERE success;")=='74|74', 'exact schema74 required')
        require(self.sql("SELECT state||'|'||dispatch_attempts||'|'||(closed_at IS NOT NULL)::text FROM turnkey_oneoff_creations WHERE id='"+G+"';")=='unknown|1|true','original unknown guard retained')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id='"+G+"' AND (state<>'expired' OR closed_at IS NULL OR dispatch_attempts<>0 OR reserved_at IS NOT NULL OR dispatch_started_at IS NOT NULL OR provider_activity IS NOT NULL);")=='0','every previous window must be closed and never reserved')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE id IN('e285f262-5e19-464c-a2d4-526b01feec1c','f304f991-ba19-400b-85e6-334f6a06808c') AND attempt_id='"+G+"';")=='2','both historical unused windows retained')
        require(self.sql("SELECT (SELECT count(*) FROM turnkey_native_provider_replies)+(SELECT count(*) FROM turnkey_oneoff_resolutions WHERE attempt_id='"+G+"')+(SELECT count(*) FROM native_wallet_accounts WHERE organization_id='"+ORG+"');")=='0','no provider reply, resolution or connected account may be bypassed')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE id='"+W+"';")=='0','this exact new window cannot be reused')
        ordinal=self.config['preparation_ordinal']
        if ordinal==1:
            require(self.sql("SELECT count(*) FROM turnkey_native_setup_sessions WHERE attempt_id='"+G+"';")=='0','first session must not exist')
            self.setup_expiry=None
        else:
            query="SELECT expires_epoch FROM turnkey_native_setup_sessions WHERE id='"+SETUP+"' AND attempt_id='"+G+"' AND founder_decision_sha256='"+self.config['founder_decision_sha256']+"' AND reviewed_policy_sha256='"+POLICY+"' AND maximum_preparations=3;"
            value=self.sql(query);require(value.isdigit(),'same exact bounded session required')
            self.setup_expiry=int(value);require(self.setup_expiry>int(time.time())+360,'original session expiry cannot be extended')
        os.umask(0o077)
        if self.folder.exists():
            require(self.config.get('unarmed_preflight_continuation') is True,'previous transport requires proven unarmed continuation')
            require(not any((self.folder/name).exists() for name in ['review-native-window.json','setup-preparation-started.json','prepare-started.json','reserve-started.json','submit-started.json']),'authority or dispatch may not be retried')
            prior=json.loads((self.folder/'execution.json').read_text())
            require(prior['window_id']==W and prior['source_sha256']==SOURCE and prior['founder_decision_sha256']==self.config['founder_decision_sha256'],'exact same unarmed request required')
            save(self.folder/('unarmed-continuation-'+str(self.config['transport_run'])+'.json'),{'provider_requests':0,'window_id':W,'authority_issued':False})
        else:
            self.folder.mkdir(mode=0o700)
            save(self.folder/'execution.json',{'window_id':W,'session_id':SETUP,'preparation_ordinal':ordinal,'source_sha256':SOURCE,'founder_decision_sha256':self.config['founder_decision_sha256'],'provider_creation_limit':1,'funds_authorized':False,'started_epoch':int(time.time())})
        return {'status':'PASS_NATIVE74_PREFLIGHT_NO_WINDOW_ISSUED','provider_reads':0,'window_started':False,'server_epoch':int(time.time())}


    def start_watchdog(self):
        require(not self.started_watcher, 'one runtime watchdog only')
        end=int(time.time())+1020
        args=['docker','run','--pull=never','-d','--name',self.watcher,'--label','azums.test=native74-window-watchdog',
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
        require(not (self.folder/'setup-preparation-started.json').exists(), 'preparation already consumed')
        for key in ['founder_decision_sha256','reviewed_policy_sha256']:
            require(re.fullmatch('[a-f0-9]{64}',approval[key]) is not None, 'exact reviewed digests required')
        issued,expires=approval['issued_epoch'],approval['expires_epoch']
        require(type(issued) is int and type(expires) is int and 360<expires-issued<=900, 'original bounded expiry required')
        ordinal=self.config['preparation_ordinal']
        planned=PLANS[ordinal-1]
        if ordinal==1:
            setup_expiry=min(issued+1800,self.config['execution_expires_epoch']-60)
            require(setup_expiry>=expires, 'setup must bound its first preparation')
            statement="INSERT INTO turnkey_native_setup_sessions(id,attempt_id,founder_decision_sha256,reviewed_policy_sha256,maximum_preparations,issued_epoch,expires_epoch) VALUES('"+SETUP+"','"+G+"','"+approval['founder_decision_sha256']+"','"+approval['reviewed_policy_sha256']+"',3,"+str(issued)+","+str(setup_expiry)+");"
        else:
            statement=''
        statement="BEGIN;"+statement+"INSERT INTO turnkey_native_setup_preparations(id,session_id,ordinal,window_id,disposition_id,issued_epoch,expires_epoch) VALUES('"+planned['preparation_id']+"','"+SETUP+"',"+str(ordinal)+",'"+W+"','"+D+"',"+str(issued)+","+str(expires)+");COMMIT;"
        save(self.folder/'setup-preparation-started.json',{'session_id':SETUP,'preparation_ordinal':ordinal,'statement_sha256':hashlib.sha256(statement.encode()).hexdigest(),'automatic_retry':False})
        args=['docker','run','--pull=never','--rm','-i','--user','10001:10001','--network','azums-staging_backend',
          '--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',
          '--ulimit','core=0','--tmpfs','/tmp:size=16m','-e','PGCONNECT_TIMEOUT=5',
          '--mount','type=bind,source='+str(self.foundation/'private/operator_database_url')+',target=/run/secrets/operator_database_url,readonly',
          self.pg,'sh','-c','export PGOPTIONS="-c statement_timeout=10000 -c lock_timeout=1000"; exec psql "$(cat /run/secrets/operator_database_url)" -XqAt -v ON_ERROR_STOP=1']
        self.call(args,30,input=statement.encode())
        save(self.folder/'setup-preparation-result.json',{'session_id':SETUP,'preparation_ordinal':ordinal,'appended':True,'expires_epoch':expires})


    def prepare(self):
        require(not (self.folder/'review-native-window.json').exists(), 'no rearming')
        self.start_watchdog()
        issued=int(time.time())
        approval={k:self.config[k] for k in ['founder_decision_sha256','root_credential_sha256','transport_evidence_sha256']}
        approval.update(window_id=W,disposition_id=D,attempt_id=G,enrollment_id=E,organization_id=ORG,owner_id=OWNER,provider_parent=PARENT,
                        reviewed_policy_sha256=POLICY,issued_epoch=issued,expires_epoch=min(issued+900,self.setup_expiry or issued+1800,self.config['execution_expires_epoch']-60),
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
    signal.alarm(max(1,int(session.end-time.monotonic())))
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
