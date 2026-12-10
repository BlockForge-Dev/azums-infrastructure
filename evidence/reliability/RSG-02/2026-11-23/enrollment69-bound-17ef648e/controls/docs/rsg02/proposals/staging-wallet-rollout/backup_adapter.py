"""Proposed source-bound staging backup adapter. Default is scope only; never auto-retry."""
import argparse,hashlib,json,pathlib,sys
ROOT=pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0,str(ROOT/'tools'))
import rsg02_encrypted_backup as backup
from rsg01_baseline import sources
from rsg02_release import fingerprint,sha
SOURCE='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
PACKET=ROOT/'evidence/reliability/RSG-02/2026-11-22/wallet-database-authority-3658a04bb63d-final'
BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960'

def remote():
    # No credential file reads or writes. Reject unless the controller already
    # paused all four exact staging processes and all application DB sessions.
    prelude="""
import json,subprocess,sys
try:
 for service in ['api','payment-worker','native-observer','mailer']:
  c=json.loads(subprocess.check_output(['docker','inspect','azums-staging-'+service+'-1'],timeout=10))[0]
  assert c['Config']['Labels']['com.docker.compose.project']=='azums-staging'
  assert c['Config']['Labels']['com.docker.compose.service']==service
  assert not c['State']['Running']
 q="SELECT (SELECT count(*)=45 AND bool_and(success) FROM _sqlx_migrations) AND (SELECT count(*)=0 FROM pg_stat_activity WHERE datname=current_database() AND backend_type='client backend' AND pid<>pg_backend_pid()) AND EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE id='f1577464-b68b-43c1-abc2-da162d1b7f17' AND state='unknown' AND dispatch_attempts=1 AND closed_at IS NOT NULL AND intent_sha256='72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7');"
 answer=subprocess.check_output(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=10000 -c lock_timeout=5000','azums-staging-postgres-1','psql','-XqAt','-v','ON_ERROR_STOP=1','-U','azums_staging','-d','azums_staging','-c',q],timeout=15)
 assert answer.strip()==b't'
except Exception:
 sys.exit(91)
"""
    return prelude+backup.REMOTE

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--execute',action='store_true');p.add_argument('--approval-reference');p.add_argument('--packet-index-sha256');a=p.parse_args()
    script=remote()
    scope={'status':'PROPOSED_NOT_AUTHORIZED','source_sha256':SOURCE,'operator_sha256':sha(pathlib.Path(__file__)),'base_helper_sha256':sha(ROOT/'tools/rsg02_encrypted_backup.py'),'remote_source_sha256':hashlib.sha256(script.encode()).hexdigest(),'ssh_sessions':1,'deadline_seconds':180,'max_export_bytes':256*1024**2,'restore_deadline_seconds':900,'provider_requests':0,'quiesced_staging_required':True,'actual_personal_financial_records_copied_locally':True,'no_automatic_retry':True}
    if not a.execute:print(json.dumps(scope,indent=2));return
    assert a.approval_reference and a.packet_index_sha256,'Separate exact rollout approval and final packet binding required'
    index=PACKET/'index.json'
    assert sha(index)==a.packet_index_sha256==index.with_name('index.sha256').read_text().split()[0]
    assert all(sha(PACKET/n)==h for n,h in json.loads(index.read_text()).items())
    assert fingerprint(sources())==SOURCE
    binding=json.loads((ROOT/'docs/rsg02/staging-wallet-rollout-inputs.json').read_text())
    assert binding['reviewed_input_sha256'][pathlib.Path(__file__).relative_to(ROOT).as_posix()]==scope['operator_sha256']
    marker=BASE/'foundation-quiesced-backup-once.json'
    with marker.open('x',encoding='utf-8') as sink:json.dump({'status':'RESERVED_SINGLE_ATTEMPT_NO_RETRY','approval_reference':a.approval_reference,'packet_index_sha256':a.packet_index_sha256,'scope':scope},sink,indent=2)
    backup.ACCEPTED=SOURCE;backup.PACKET=PACKET;backup.REMOTE=script
    sys.argv=[str(ROOT/'tools/rsg02_encrypted_backup.py'),str(BASE),'--execute','--approval-reference',a.approval_reference]
    backup.main()

if __name__=='__main__':main()
