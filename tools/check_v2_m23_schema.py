"""Validate actual public treasury wire samples and reject false live claims."""
from pathlib import Path
from datetime import datetime,timezone
import copy,hashlib,json,os
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]
def main():
 c=json.loads((ROOT/'docs/contracts/v2-m23.openapi.json').read_text());schemas=c['components']['schemas']
 for s in schemas.values():Draft202012Validator.check_schema(s)
 def validator(n):return Draft202012Validator({'$ref':'#/components/schemas/'+n,'components':{'schemas':schemas}})
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m23')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'treasury-scenarios.json').read_text());count=0
 for name,key in [('TreasuriesResult','treasuries'),('SweepRulesResult','rules'),('SweepProposalsResult','proposals'),('SweepEventsResult','events')]:validator(name).validate(data[key])
 for t in data['treasuries']['treasuries']:
  bad=copy.deepcopy(t);bad['chain_ownership_verified']=True;assert not validator('FixtureTreasury').is_valid(bad)
 for r in data['rules']['rules']:
  validator('SweepRuleInput').validate(json.loads(r['document']));assert hashlib.sha256(r['document'].encode()).hexdigest()==r['document_sha256']
  bad=copy.deepcopy(r);bad['auto_execution_enabled']=True;assert not validator('SweepRule').is_valid(bad)
 for p in data['proposals']['proposals']:
  plan=json.loads(p['plan']);validator('SweepPlan').validate(plan);assert hashlib.sha256(p['plan'].encode()).hexdigest()==p['plan_sha256'];assert sum(int(a['amount_raw']) for a in plan['allocations'])==int(p['amount_raw']);count+=len(plan['allocations'])
  for name,value in [('amount_raw',int(p['amount_raw'])),('amount_raw','01'),('mode','AUTO_SWEEP'),('actual_sweep_verified',True)]:
   bad=copy.deepcopy(p);bad[name]=value;assert not validator('SweepProposal').is_valid(bad)
  bad=copy.deepcopy(plan);bad['native_balance_verified']=True;assert not validator('SweepPlan').is_valid(bad)
 for e in data['events']['events']:assert hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256']
 for packet in data['signed_packets'].values():validator('SignedPayout').validate(packet)
 (out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M23','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','treasuries':len(data['treasuries']['treasuries']),'rules':len(data['rules']['rules']),'proposals':len(data['proposals']['proposals']),'allocation_rows':count,'event_samples':len(data['events']['events']),'native_claims_and_integer_wire_amounts':'REJECTED','formal_approval':False},indent=2)+'\n');print('PASS M23 actual treasury, plan, allocation, rule and signed-payout schemas; false native and automatic claims rejected.')
if __name__=='__main__':main()
