"""Prepared private, finite operator handoff. Importing performs no external work.

The source-bound controller supplies configuration and an already reviewed
decision reference. This module has no SSH client, provider submit, signing,
credential generation, policy mutation, transfer or account-reset operation.
"""
import hashlib
import json
import os
import pathlib
import re
import subprocess
import time

CANDIDATE = '314db30e-3943-47f9-9409-8db7f479451b'
ENROLLMENT = '9742feda-e642-423e-b492-e6fbecb075f3'
CONTINUATION = 'e49d57b6-a3e0-4fba-b438-fbbdabf17b81'
INTENT = '98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'
ORG = 'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
BASE = pathlib.Path('/opt/azums/rsg02/staging-wallet-activation')
FOUNDATION = 'foundation_continuation_9d4e66ebd0cd'
UI = 'sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0'


def save_new(path, value):
    with path.open('x') as output:
        json.dump(value, output, indent=2)
        output.flush()
        os.fsync(output.fileno())


def approval(registration_sha, decision_sha, issued, expires):
    assert all(isinstance(v, str) and len(v) == 64 and set(v) <= set('0123456789abcdef')
               for v in (registration_sha, decision_sha))
    assert type(issued) is int and type(expires) is int and issued > 0 and 0 < expires-issued <= 900
    return {'candidate_id': CANDIDATE, 'continuation_id': CONTINUATION,
            'intent_sha256': INTENT, 'registration_sha256': registration_sha,
            'founder_approval_sha256': decision_sha, 'issued_epoch': issued,
            'expires_epoch': expires, 'accepted_registration_finalization': True}


def public_status(value, known_registration_sha):
    """Return functional reservation evidence without new credential metadata."""
    assert value['id'] == CANDIDATE and value['intent_sha256'] == INTENT
    continuation = value['continuation']
    assert continuation['accepted_registration_finalization'] is True
    assert continuation.pop('registration_sha256') == known_registration_sha
    value['accepted_registration_matches_existing_frozen_intent'] = True
    return value


def close_sql(evidence_sha):
    """Close the original allowance; retain every counter, date and result."""
    assert re.fullmatch(r'[a-f0-9]{64}', evidence_sha)
    return """BEGIN;
WITH closed AS (
 UPDATE turnkey_oneoff_creations SET
 state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,
 closed_at=clock_timestamp(),closure_sha256='__EVIDENCE__'
 WHERE id='__CANDIDATE__' AND organization_id='__ORG__'
 AND intent_sha256='__INTENT__' AND state IN ('prepared','reserved') AND closed_at IS NULL
 RETURNING id,state
)
INSERT INTO turnkey_oneoff_events(attempt_id,event,evidence_sha256)
 SELECT id,state,'__EVIDENCE__' FROM closed;
COMMIT;
""".replace('__EVIDENCE__', evidence_sha).replace('__CANDIDATE__', CANDIDATE).replace('__ORG__', ORG).replace('__INTENT__', INTENT)


class Handoff:
    def __init__(self, config):
        assert config['schema'] == 71
        assert config['candidate_id'] == CANDIDATE
        assert config['intent_sha256'] == INTENT
        assert config['wallets_to_create'] == 1 and config['funding_authorized'] is False
        assert config['new_provider_permission'] is False
        assert re.fullmatch(r'preparation71_[a-f0-9]{32}', config['rollout_operation'])
        assert re.fullmatch(r'sha256:[a-f0-9]{64}', config['image_id'])
        self.config = config
        self.image = config['image_id']
        self.deadline = time.monotonic() + 1020
        self.foundation = BASE / FOUNDATION
        self.rollout = BASE / config['rollout_operation']
        self.folder = BASE / ('finalization71_' + CANDIDATE)
        self.watcher = 'azums-finalization71-watchdog-' + CANDIDATE
        self.common = json.loads((self.rollout / 'api71.compose.json').read_text())['services']['api']

    def run(self, args, seconds=20, **kwargs):
        remaining = self.deadline-time.monotonic()
        assert remaining > 0
        result = subprocess.run(args, capture_output=True, timeout=min(seconds, remaining), **kwargs)
        if result.returncode:
            raise RuntimeError('bounded wallet handoff failed; raw output withheld; do not retry')
        return result.stdout

    def inspect(self, name):
        return json.loads(self.run(['docker', 'inspect', name]))[0]

    def sql(self, statement):
        return self.run(['docker', 'exec', '-i', '-e',
                         'PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=5000 -c lock_timeout=2000',
                         'azums-staging-postgres-1', 'psql', '-XqAt', '-v', 'ON_ERROR_STOP=1',
                         '-U', 'azums_staging', '-d', 'azums_staging'], input=statement.encode()).decode().strip()

    def verify(self):
        api = self.inspect('azums-staging-api-1')
        assert api['Image'] == self.image and api['State']['Running']
        assert self.common['image'] == self.image
        assert self.common['labels']['com.azums.source-sha256'] == self.config['source_sha256']
        assert len(api['Mounts']) == len(self.common['volumes']) == 3
        assert {(m['Source'], m['Destination'], not m['RW']) for m in api['Mounts']} == {
            (m['source'], m['target'], m['read_only']) for m in self.common['volumes']}
        env = dict(x.split('=', 1) for x in api['Config']['Env'] if '=' in x)
        assert {k:v for k,v in env.items() if k.startswith('AZUMS_')} == self.common['environment']
        assert all(env[n] == 'false' for n in ('AZUMS_NATIVE_WALLETS_ENABLED',
                                              'AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED', 'AZUMS_PAYSTACK_ENABLED'))
        for name in ('payment-worker', 'native-observer', 'mailer'):
            assert not self.inspect('azums-staging-' + name + '-1')['State']['Running']
        for name in ('web', 'presentation'):
            item = self.inspect('azums-staging-' + name + '-1')
            assert item['State']['Running'] and item['Image'] == UI
        assert self.sql('SELECT count(*) FROM _sqlx_migrations WHERE success;') == '71'
        assert self.sql("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.id='" + ENROLLMENT + "' AND e.state IN ('awaiting_manual_approval','expired') AND turnkey_accepted_registration(e) AND e.provider_suborganization IS NULL AND e.provider_activity IS NULL);") == 't'
        assert self.sql("SELECT count(*) FROM turnkey_oneoff_creations WHERE id='" + CANDIDATE + "';") == '0'
        assert self.sql("SELECT count(*) FROM turnkey_continuation_intents WHERE candidate_id='" + CANDIDATE + "';") == '0'
        network = self.inspect_network()
        for name in ('azums-staging-api-1', 'azums-staging-postgres-1'):
            bound = self.inspect(name)['NetworkSettings']['Networks'][network['Name']]
            assert bound['NetworkID'] == network['Id']

    def inspect_network(self):
        value = json.loads(self.run(['docker', 'network', 'inspect', 'azums-staging_backend']))[0]
        assert value['Name'] == 'azums-staging_backend' and value['Internal'] is True
        assert value['Labels']['com.docker.compose.project'] == 'azums-staging'
        return value

    def start_watchdog(self):
        network = self.inspect_network()['Name']
        before = self.sql("SELECT coalesce(max(observed_at)::text,'') FROM turnkey_oneoff_watchdog_ticks;")
        end = int(time.time())+1020
        args = ['docker','run','--pull=never','-d','--name',self.watcher,
                '--label','azums.test=accepted-key-finalization71-watchdog',
                '--network',network,'--read-only','--memory','256m','--cpus','0.25',
                '--pids-limit','128','--cap-drop','ALL','--security-opt','no-new-privileges:true',
                '--tmpfs','/tmp:size=16m']
        for mount in self.common['volumes']:
            assert mount['read_only']
            args += ['--mount','type=bind,source='+mount['source']+',target='+mount['target']+',readonly']
        for key,value in self.common['environment'].items():
            args += ['-e',key+'='+value]
        script='end='+str(end)+'; while [ "$(date +%s)" -lt "$end" ]; do azums-api provider-oneoff watchdog || exit 1; sleep 2; done; azums-api provider-oneoff watchdog'
        self.run(args+[self.image,'sh','-c',script])
        for _ in range(30):
            item=self.inspect(self.watcher)
            assert item['Image']==self.image and item['State']['Running']
            after=self.sql("SELECT coalesce(max(observed_at)::text,'') FROM turnkey_oneoff_watchdog_ticks;")
            if after and after!=before:
                save_new(self.folder/'watchdog-ready.json',{'runtime_only':True,'provider_settings_mounted':False,'ends_epoch':end})
                return end
            time.sleep(.2)
        raise RuntimeError('No new independent watchdog heartbeat; no arming')

    def container(self, name, command, env=None, mounts=None, network='container:azums-staging-api-1'):
        args = ['docker', 'run', '--pull=never', '--name', name, '--label', 'azums.test=accepted-key-finalization71',
                '--network', network, '--read-only', '--memory', '384m', '--cpus', '0.5',
                '--pids-limit', '128', '--cap-drop', 'ALL', '--security-opt', 'no-new-privileges:true',
                '--tmpfs', '/tmp:size=16m']
        for mount in mounts or self.common['volumes']:
            assert mount.get('read_only', True)
            args += ['--mount', 'type=bind,source='+mount['source']+',target='+mount['target']+',readonly']
        for key, value in (env or self.common['environment']).items():
            args += ['-e', key+'='+value]
        try:
            return self.run(args+[self.image]+command, 60)
        finally:
            found = subprocess.run(['docker', 'inspect', name], capture_output=True, timeout=10)
            if found.returncode == 0:
                item = json.loads(found.stdout)[0]
                assert item['Image'] == self.image and item['Config']['Labels']['azums.test'] == 'accepted-key-finalization71'
                if item['State']['Running']:
                    subprocess.run(['docker', 'stop', '--time', '3', name], check=True, capture_output=True, timeout=12)
                subprocess.run(['docker', 'rm', name], check=True, capture_output=True, timeout=10)

    def operator(self, step, command):
        assert step in ('prepare', 'reserve', 'status', 'reconcile')
        if step == 'reconcile':
            assert len(command) == 3 and command[:2] == ['reconcile', CANDIDATE]
            assert re.fullmatch(r'[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}', command[2])
        else:
            assert command == {'prepare':['prepare', '/run/secrets/frozen-plan.json'],
                               'reserve':['reserve', CANDIDATE, INTENT],
                               'status':['status', CANDIDATE]}[step]
        save_new(self.folder / (step+'-started.json'), {'step':step, 'provider_creation_submitted':False,
                                                      'no_automatic_retry':True, 'epoch':int(time.time())})
        old = json.loads((self.foundation / 'containers-before.private.json').read_text())['api']
        oldenv = dict(x.split('=', 1) for x in old['Config']['Env'] if '=' in x)
        providers = [m for m in old['Mounts'] if m['Destination'] == oldenv['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE'] and not m['RW']]
        assert len(providers) == 1
        env = {**self.common['environment'], 'AZUMS_DATABASE_URL_FILE':'/run/secrets/operator_database_url',
               'AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE':'/run/secrets/turnkey_platform',
               'AZUMS_ONEOFF_CONTINUATION_RECONCILIATION_ENABLED':'true',
               'AZUMS_ACCEPTED_PASSKEY_FINALIZATION_ENABLED':'true',
               'AZUMS_ONEOFF_CONTINUATION_INTENT_APPROVAL_FILE':'/run/secrets/intent-approval.json',
               'AZUMS_ONEOFF_TIMEOUT_WATCHDOG_READY':'true', 'RUST_LOG':'error'}
        frozen = BASE / ('enrollment_'+CANDIDATE) / 'registration-reopen/public-intent/frozen-plan.json'
        frozen_canonical=json.dumps(json.loads(frozen.read_text()),sort_keys=True,separators=(',',':'),ensure_ascii=False)
        assert hashlib.sha256(frozen_canonical.encode()).hexdigest() == self.config['existing_frozen_plan_sha256']
        mounts = [m for m in self.common['volumes'] if m['target'] != '/run/secrets/database_url']
        mounts += [{'source':str(self.foundation/'private/operator_database_url'), 'target':'/run/secrets/operator_database_url'},
                   {'source':providers[0]['Source'], 'target':'/run/secrets/turnkey_platform'},
                   {'source':str(frozen), 'target':'/run/secrets/frozen-plan.json'},
                   {'source':str(self.folder/'intent-approval.json'), 'target':'/run/secrets/intent-approval.json'}]
        return self.container('azums-finalization71-'+step+'-'+CANDIDATE,
                              ['azums-api', 'provider-oneoff']+command, env, mounts)

    def prepare(self):
        self.verify()
        assert not self.folder.exists()
        os.umask(0o077)
        self.folder.mkdir(mode=0o700)
        watchdog_end = self.start_watchdog()
        # Registration hash is used only here on-server. It is not exported as
        # a diagnostic: the local device utility already holds its public intent.
        registration = self.sql("SELECT attestation_sha256 FROM native_wallet_enrollments WHERE id='" + ENROLLMENT + "';")
        issued = int(time.time())
        assert watchdog_end-issued >= 900
        value = approval(registration, self.config['standing_decision_sha256'], issued, issued+900)
        save_new(self.folder/'intent-approval.json', value)
        os.chown(self.folder/'intent-approval.json', 10001, 10001)
        os.chmod(self.folder/'intent-approval.json', 0o400)
        # Independent runtime-only watchdog must be running before arming.
        # A dedicated controller starts and verifies it, then calls this once.
        assert self.sql("SELECT EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '5 seconds');") == 't'
        raw = self.operator('prepare', ['prepare', '/run/secrets/frozen-plan.json'])
        status = json.loads(raw)
        save_new(self.folder/'prepared-status.private.json', status)
        return public_status(status, registration)

    def reserve(self):
        previous=json.loads((self.folder/'prepared-status.private.json').read_text())
        assert previous['state']=='prepared' and previous['dispatch_attempts']==0 and previous['closed_at'] is None
        expiry=previous['continuation']['finalization_expires_epoch']
        assert expiry-int(time.time())>=240,'Prepare the visible device handoff before consuming the allowance'
        # The reserve command deliberately emits prose. Never parse it as JSON.
        self.operator('reserve',['reserve',CANDIDATE,INTENT])
        value=json.loads(self.operator('status',['status',CANDIDATE]))
        assert value['state']=='reserved' and value['dispatch_attempts']==1 and value['closed_at'] is None
        save_new(self.folder/'reserved-status.private.json',value)
        registration=json.loads((self.folder/'intent-approval.json').read_text())['registration_sha256']
        return public_status(value,registration)

    def reconcile(self, activity):
        value=json.loads(self.operator('reconcile',['reconcile',CANDIDATE,activity]))
        assert value['attempt_id']==CANDIDATE and value['activity_id']==activity
        assert value.get('customer_root_verified') is True or value.get('retained_resolution') is True
        save_new(self.folder/'original-resolution.json',value)
        return value

    def close(self):
        """Revoke only this local allowance; never reset an original attempt."""
        evidence={'candidate_id':CANDIDATE,'intent_sha256':INTENT,'closed_epoch':int(time.time()),
                  'reason':'original device handoff finished or stopped; possible effects require original-result reconciliation',
                  'provider_permission_was_added':False,'financial_execution_authorized':False}
        digest=hashlib.sha256(json.dumps(evidence,sort_keys=True,separators=(',',':')).encode()).hexdigest()
        pg=self.inspect('azums-staging-postgres-1')
        script='export PGOPTIONS="-c statement_timeout=10000 -c lock_timeout=5000"; exec psql "$(cat /run/secrets/operator_database_url)" -XqAt -v ON_ERROR_STOP=1'
        args=['docker','run','--pull=never','--rm','--user','10001:10001',
              '--network',self.inspect_network()['Name'],'--read-only','--memory','128m',
              '--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',
              '--tmpfs','/tmp:size=16m','-e','PGCONNECT_TIMEOUT=5','--mount','type=bind,source='+str(self.foundation/'private/operator_database_url')+',target=/run/secrets/operator_database_url,readonly',
              pg['Image'],'sh','-c',script]
        self.run(args,30,input=close_sql(digest).encode())
        found=subprocess.run(['docker','inspect',self.watcher],capture_output=True,timeout=10)
        if found.returncode==0:
            item=json.loads(found.stdout)[0]
            assert item['Image']==self.image and item['Config']['Labels']['azums.test']=='accepted-key-finalization71-watchdog'
            if item['State']['Running']:
                self.run(['docker','stop','--time','3',self.watcher],12)
            self.run(['docker','rm',self.watcher])
        save_new(self.folder/'closed.json',evidence)
        return {'status':'PASS_ONEOFF_LOCAL_ALLOWANCE_CLOSED','candidate_id':CANDIDATE,
                'provider_permission_was_added':False,'provider_requests_during_close':0,
                'ordinary_api_changed_by_close':False,'ordinary_api_received_creation_authority':False,
                'workers_paused':True,'funds_moved':False}


if __name__ == '__main__':
    raise SystemExit('Prepared library only; no standalone external execution')
