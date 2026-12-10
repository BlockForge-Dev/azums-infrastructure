"""Prepared one-session protocol. No external work on import or standalone run."""
import datetime
import hashlib
import json
import signal
import sys
import time
from urllib.request import build_opener, ProxyHandler


def connect_reader(handoff, reader_source):
    result=json.loads((handoff.folder/'original-resolution.json').read_text())
    assert result.get('customer_root_verified') is True
    assert handoff.sql("SELECT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions WHERE attempt_id='314db30e-3943-47f9-9409-8db7f479451b' AND enrollment_id='9742feda-e642-423e-b492-e6fbecb075f3');")=='t'
    old=json.loads((handoff.foundation/'containers-before.private.json').read_text())['api']
    oldenv=dict(x.split('=',1) for x in old['Config']['Env'] if '=' in x)
    providers=[m for m in old['Mounts'] if m['Destination']==oldenv['AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE'] and not m['RW']]
    assert len(providers)==1
    namespace={'__name__':'reviewed_wallet_metadata_reader'}
    exec(compile(reader_source,'reviewed_wallet_metadata_reader','exec'),namespace)
    original=json.loads((handoff.rollout/'api71.compose.json').read_text())
    spec=namespace['prepare'](original,handoff.image,handoff.config['source_sha256'],
        {'source':providers[0]['Source'],'read_only':True},result)
    target=handoff.folder/'api.reader.compose.json'
    handoff_save=type(handoff).prepare.__globals__['save_new']
    handoff_save(target,spec)
    handoff_save(handoff.folder/'reader-install-once.json',{'ordinary_runtime_only':True,
        'new_provider_permission':False,'wallet_signing_or_funding_authorized':False})
    try:
        handoff.run(['docker','compose','-p','azums-staging','-f',str(target),
                     'up','-d','--no-deps','--pull','never','api'],90)
        opener=build_opener(ProxyHandler({}))
        for _ in range(60):
            api=handoff.inspect('azums-staging-api-1')
            assert api['Image']==handoff.image
            address=api['NetworkSettings']['Networks']['azums_hosted_ingress']['IPAddress']
            try:
                with opener.open('http://'+address+':8080/health/ready',timeout=1) as response:
                    if response.status==200 and json.load(response).get('environment')=='staging':
                        break
            except Exception:
                pass
            time.sleep(.25)
        else:
            raise RuntimeError('Reader API readiness not accepted')
        expected=spec['services']['api']
        assert {(m['Source'],m['Destination'],not m['RW']) for m in api['Mounts']}=={
            (m['source'],m['target'],m['read_only']) for m in expected['volumes']}
        env=dict(x.split('=',1) for x in api['Config']['Env'] if '=' in x)
        assert {k:v for k,v in env.items() if k.startswith('AZUMS_')}==expected['environment']
        assert len(api['Mounts'])==4
        for service in ('payment-worker','native-observer','mailer'):
            assert not handoff.inspect('azums-staging-'+service+'-1')['State']['Running']
        value={'status':'PASS_ORIGINAL_WALLET_RECONCILIATION_READER_READY',
               'candidate_id':handoff.config['candidate_id'],'source_sha256':handoff.config['source_sha256'],
               'runtime_identity_preserved':True,'operator_migrator_and_provisioning_credentials_absent':True,
               'provider_create_permission_added':False,'financial_dispatch_enabled':False,
               'workers_paused':True,'ui_preserved':True}
        handoff_save(handoff.folder/'reader-ready.json',value)
        return value
    except BaseException:
        # Same schema71 binary and database; restore only the exact prior API
        # configuration. Never roll back or delete a real provider workspace.
        handoff.run(['docker','compose','-p','azums-staging','-f',str(handoff.rollout/'api71.compose.json'),
                     'up','-d','--no-deps','--pull','never','api'],90)
        raise


def run(library_source, reader_source):
    header=json.loads(sys.stdin.buffer.readline(65537))
    assert header['config']['candidate_id']=='314db30e-3943-47f9-9409-8db7f479451b'
    assert hashlib.sha256(library_source.encode()).hexdigest()==header['library_sha256']
    assert hashlib.sha256(reader_source.encode()).hexdigest()==header['reader_sha256']
    namespace={'__name__':'prepared_wallet_handoff'}
    exec(compile(library_source,'prepared_wallet_handoff','exec'),namespace)
    handoff=namespace['Handoff'](header['config'])
    def expired(*_):
        raise TimeoutError('Finite wallet session expired; no retry')
    signal.signal(signal.SIGALRM,expired)
    signal.alarm(960)
    prepared=False
    closed=False
    try:
        # The local controller already verified the visible normal provider
        # window and received fresh device readiness. Mint scope last.
        value=handoff.prepare()
        prepared=True
        print(json.dumps({'status':'PASS_ONEOFF_FINALIZATION_PREPARED','result':value}),flush=True)
        while True:
            line=sys.stdin.buffer.readline(65537)
            assert 0<len(line)<=65536,'Session ended; close original allowance'
            command=json.loads(line)
            action=command['action']
            if action=='reserve':
                result=handoff.reserve()
            elif action=='reconcile':
                result=handoff.reconcile(command['activity_id'])
            elif action=='connect-reader':
                assert (handoff.folder/'original-resolution.json').is_file()
                if not closed:
                    handoff.close();closed=True
                result=connect_reader(handoff,reader_source)
            elif action=='finish':
                # Only a server-side boolean leaves SQL. No extra credential or
                # account-audit diagnostic is exported.
                complete=handoff.sql("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.id='9742feda-e642-423e-b492-e6fbecb075f3' AND e.state='connected' AND (SELECT count(*) FROM native_wallet_accounts a WHERE a.enrollment_id=e.id AND a.organization_id=e.organization_id)=2 AND EXISTS(SELECT 1 FROM native_wallet_ownership_proofs p JOIN native_wallet_ownership_requests r ON r.id=p.request_id AND r.organization_id=p.organization_id WHERE p.enrollment_id=e.id AND p.organization_id=e.organization_id AND r.enrollment_id=e.id AND r.registration_sha256=e.attestation_sha256 AND r.public_key_sha256=p.public_key_sha256));")=='t'
                assert complete,'Genuine customer connection and possession proof still required'
                result={'status':'PASS_FIRST_CUSTOMER_WALLET_CONNECTED_AND_POSSESSION_VERIFIED',
                        'native_wallet_accounts':2,'testnet_only':True,'funds_moved':False}
                namespace['save_new'](handoff.folder/'accepted.json',result)
                print(json.dumps({'status':'complete','action':action,'result':result}),flush=True)
                return
            elif action=='close':
                if not closed:
                    handoff.close();closed=True
                print(json.dumps({'status':'complete','action':action,'result':{'original_allowance_closed':True}}),flush=True)
                return
            else:
                raise ValueError('Unsupported exact wallet action')
            print(json.dumps({'status':'complete','action':action,'result':result}),flush=True)
    finally:
        signal.alarm(0)
        if handoff.folder.exists() and not closed:
            handoff.close()


if __name__=='__main__':
    raise SystemExit('Prepared protocol only; requires a reviewed bounded controller')
