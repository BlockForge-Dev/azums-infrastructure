"""Bounded read-only investigation of the consumed 23 November request.

Default prints scope. Never submits, reopens, resets, deploys or changes a policy.
Uses the existing independently checked non-root query credential locally.
"""
import argparse
import datetime
import hashlib
import json
import sys
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / 'tools'))
import rsg02_wallet_reconcile as reader

BASE = ROOT / '.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local'
CONTROL = BASE / 'device-control'
CANDIDATE = '314db30e-3943-47f9-9409-8db7f479451b'
INTENT = '98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'


def execute():
    closed=json.loads((CONTROL/'close-result.json').read_text())
    assert closed['action']=='close' and closed['status']=='complete'
    assert closed['result']['original_allowance_closed'] is True
    marker=json.loads((CONTROL/'device-execution-requested.json').read_text())
    assert marker['candidate_id']==CANDIDATE and marker['intent_sha256']==INTENT
    assert not (CONTROL/'reconcile-result.json').exists()
    output=BASE/'original-consumed-readback'
    output.mkdir()  # One attempt only; preserve partial output after any failure.
    from rsg01_baseline import protect_private
    protect_private(output)
    scope={'operation':'READ_ONLY_CONSUMED_23_NOVEMBER_ATTEMPT','candidate_id':CANDIDATE,
           'maximum_queries':7,'query_deadline_seconds':90,'retries':0,
           'provider_mutations':0,'wallet_signatures':0,'vps_access':False,
           'expected_incremental_cost_usd':0,'proposed_ceiling_usd':0.01,
           'authority':'Standing founder instruction to finish wallet creation with recommended routine work; original-result reconciliation after the freshly authorized single attempt',
           'old_approval_budgets_reused':False,'database_writes':False}
    with (output/'reserved.json').open('x') as f:json.dump(scope,f,indent=2)
    plan=json.loads((CONTROL/'existing-frozen-plan.json').read_text())
    assert plan['id']==CANDIDATE
    credential=json.loads((ROOT/'.local/provider-secrets/turnkey-staging.json').read_text())
    instance=reader.Reader(credential)
    reader.ATTEMPT=CANDIDATE
    reader.EARLIER='f1577464-b68b-43c1-abc2-da162d1b7f17'
    reader.INTENT=INTENT
    result={'status':'FAILED_OR_INCOMPLETE_NO_RETRY','database_state_changed':False,
            'new_creation_authorized':False,'observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()}
    try:
        result.update(reader.read_case(instance,plan,['94dbb0ce-1d15-48d1-a834-51f7699c8db0']))
    finally:
        result['provider_requests']=instance.calls
        with (output/'responses.private.json').open('x') as f:json.dump(instance.responses,f,indent=2)
        with (output/'result.json').open('x') as f:json.dump(result,f,indent=2)
        print(json.dumps(result),flush=True)


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--execute',action='store_true')
    args=parser.parse_args()
    if args.execute:execute()
    else:print(json.dumps({'status':'INERT_READ_ONLY_ORIGINAL_RESULT_CHECK','maximum_queries':7,
                          'wallet_creation':False,'database_writes':False,'vps_access':False}))
