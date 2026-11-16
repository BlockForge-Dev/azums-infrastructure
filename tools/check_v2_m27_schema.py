"""Validate actual M27 wires and frozen bundles against the published contract."""
from pathlib import Path
from datetime import datetime,timezone
import copy,hashlib,json,os
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]
def main():
 r=json.loads((ROOT/'docs/contracts/v2-m27.openapi.json').read_text());schemas=r['components']['schemas']
 for schema in schemas.values():Draft202012Validator.check_schema(schema)
 def v(name):return Draft202012Validator({'$ref':'#/components/schemas/'+name,'components':{'schemas':schemas}})
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m27')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'receipt-scenarios.json').read_text())
 for item in data['responses']+data['requests']:v(item['schema']).validate(item['body'])
 count=0
 for receipt in list(data['receipts'].values())+[x['receipt'] for x in data['cohort']]:
  v('EvidenceExport' if 'bundle_document' in receipt else 'EvidenceReceipt').validate(receipt)
  if 'bundle_document' not in receipt:continue
  count+=1;bundle=json.loads(receipt['bundle_document']);v('EvidenceBundle').validate(bundle);assert hashlib.sha256(receipt['bundle_document'].encode()).hexdigest()==receipt['statement']['bundle_sha256'];assert hashlib.sha256(receipt['reconciliation_document'].encode()).hexdigest()==receipt['statement']['reconciliation_sha256']
  for field in ['native_chain_verified','actual_erp_delivery_verified','actual_invoice_settled','financial_credit_created']:
   bad=copy.deepcopy(receipt['statement']);bad[field]=True;assert not v('EvidenceStatement').is_valid(bad)
  bad=copy.deepcopy(bundle);bad['obligation']['amount_raw']=1000000;assert not v('EvidenceBundle').is_valid(bad)
 assert len(data['cohort'])==30
 (out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M27','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','export_samples':count,'request_response_samples':len(data['responses'])+len(data['requests']),'regular_auditor_cohort':30,'raw_commitments':'PASS','promoted_proof_and_numeric_money':'REJECTED','native_chain_verified':False,'actual_erp_delivery_verified':False},indent=2)+'\n');print('PASS M27 actual wires, strict signed statements, fact trust labels, bundle commitments and thirty auditor exports.')
if __name__=='__main__':main()
