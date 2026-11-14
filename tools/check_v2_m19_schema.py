"""Validate actual canonical batch snapshots, history and accounting boundaries."""
from pathlib import Path
from datetime import datetime,timezone
import copy,json,os
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1];c=json.loads((ROOT/'docs/contracts/v2-m19.openapi.json').read_text());schemas=c['components']['schemas']
for schema in schemas.values():Draft202012Validator.check_schema(schema)
def validator(n):return Draft202012Validator({'$ref':'#/components/schemas/'+n,'components':{'schemas':schemas}})
out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m19')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'batch-scenarios.json').read_text());events=0;items=0
for case in data['scenarios']:
 b=case['batch'];validator('Batch').validate(b);counts=b['summary']['counts'];assert counts['total']==sum(counts[k] for k in ['successful','failed','denied','unknown','pending'])==len(b['items']);items+=len(b['items'])
 for e in case['events']:validator('BatchEvent').validate(e);validator('Batch').validate(json.loads(e['snapshot']));events+=1
for field,value in [('actual_payouts_verified',1),('financial_credits',1),('native_transactions_signed',1),('live_broadcast',True)]:
 bad=copy.deepcopy(data['scenarios'][0]['batch']);bad[field]=value;assert not validator('Batch').is_valid(bad)
bad=copy.deepcopy(data['scenarios'][0]['batch']['summary']['accounting']);bad['billable_units']=1;assert not validator('BatchAccounting').is_valid(bad)
(out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M19','status':'PASS','checked_at_utc':datetime.now(timezone.utc).isoformat(),'actual_batch_snapshots':len(data['scenarios']),'actual_item_snapshots':items,'actual_immutable_event_snapshots':events,'partition_counts':'PASS','strict_zero_financial_claims':'PASS','formal_approval':False},indent=2)+'\n');print(f'PASS M19 schemas: {len(data["scenarios"])} canonical batches, {items} items, {events} immutable snapshots and strict zero-live/billing claims.')
