"""Validate actual payout snapshots and independent envelope evidence."""
from pathlib import Path
from datetime import datetime,timezone
import copy,json,os
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1];c=json.loads((ROOT/'docs/contracts/v2-m18.openapi.json').read_text());schemas=c['components']['schemas']
for s in schemas.values():Draft202012Validator.check_schema(s)
def validator(name):return Draft202012Validator({'$ref':'#/components/schemas/'+name,'components':{'schemas':schemas}})
out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m18')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'payout-scenarios.json').read_text());events=0
for sample in data['scenarios']:
 validator('Payout').validate(sample['payout'])
 for e in sample['events']:
  validator('PayoutEvent').validate(e);validator('Payout').validate(json.loads(e['payload']));events+=1
for p in data['packets'].values():validator('SignedPayout').validate(p)
for field,value in [('actual_payout_verified',True),('native_transaction_signed',True),('financial_credit_created',True),('production_enabled',True),('state','paid')]:
 bad=copy.deepcopy(data['scenarios'][0]['payout']);bad[field]=value;assert not validator('Payout').is_valid(bad)
assert not validator('PayoutInput').is_valid({'private_key':'forbidden'})
r={'milestone':'V2 M18','status':'PASS','checked_at_utc':datetime.now(timezone.utc).isoformat(),'actual_payout_snapshots':len(data['scenarios']),'actual_immutable_events':events,'actual_signed_envelopes':len(data['packets']),'negative_financial_claims':'PASS','native_transaction_signatures_verified':0}
(out/'schema-checks.json').write_text(json.dumps(r,indent=2)+'\n');print(f'PASS M18 strict schemas: {len(data["scenarios"])} payouts, {events} immutable event payloads and signed envelopes; false live claims rejected.')
