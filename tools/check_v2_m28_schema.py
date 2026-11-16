"""Strict actual recovery wires and original/latest evidence commitments."""
from pathlib import Path
from datetime import datetime,timezone
import copy,hashlib,json,os
from jsonschema import Draft202012Validator
R=Path(__file__).resolve().parents[1]
def main():
 contract=json.loads((R/'docs/contracts/v2-m28.openapi.json').read_text());schemas=contract['components']['schemas']
 for schema in schemas.values():Draft202012Validator.check_schema(schema)
 def v(name):return Draft202012Validator({'$ref':'#/components/schemas/'+name,'components':{'schemas':schemas}})
 out=(R/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m28')).resolve();assert out.is_relative_to(R);data=json.loads((out/'recovery-scenarios.json').read_text())
 for item in data['requests']+data['responses']:v(item['schema']).validate(item['body'])
 for scenario in data['scenarios']:
  t=scenario['case'];v('RecoveryDetail').validate(t)
  if scenario['name'].startswith('payout_'):
   before,after=scenario['before'],scenario['after'];assert before['dispatch_attempts']==after['dispatch_attempts']==1 and before['signed_sha256']==after['signed_sha256'] and before['fixture_tx_id']==after['fixture_tx_id']
   if scenario['name'] in ['payout_absent','payout_worker_crash','payout_pending','payout_reorg']:assert after['reservation_held'] and after['state']!='failed_confirmed_fixture'
   else:assert not after['reservation_held']
  for label in ['initial','latest']:
   digest=hashlib.sha256(json.dumps(t[label+'_snapshot'],sort_keys=True,separators=(',',':')).encode()).hexdigest();assert digest==t[label+'_sha256']
  for field in ['native_chain_verified','actual_erp_delivery_verified','actual_invoice_settled','case_changes_financial_truth']:
   bad=copy.deepcopy(t['initial_snapshot']);bad[field]=True;assert not v('RecoveryObservation').is_valid(bad)
 assert len(data['scenarios'])==18 and len({x['name'] for x in data['scenarios']})==18
 base=data['base_indexer_recovery'];v('RecoveryDetail').validate(base['case']);assert base['case']['state']=='RESOLVED_FIXTURE'
 kinds={x['case']['subject_kind'] for x in data['scenarios']}|{base['case']['subject_kind']};assert kinds==set(schemas['RecoveryCreate']['properties']['subject_kind']['enum'])
 for e in base['events']:assert hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256']
 (out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M28','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','wire_samples':len(data['requests'])+len(data['responses']),'fault_scenarios':len(data['scenarios']),'source_kinds_exercised':sorted(kinds),'unknown_payout_holds_and_original_identity':'PASS','snapshot_commitments':'PASS','forged_financial_or_native_claims':'REJECTED','independent_acceptance':False},indent=2)+'\n');print('PASS M28 strict actual recovery wires, original/latest source digests and explicit trust boundaries.')
if __name__=='__main__':main()
