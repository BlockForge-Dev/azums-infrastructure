"""Validate actual outcome wires and retained commitments; no native verdict."""
from pathlib import Path
from datetime import datetime,timezone
import copy,hashlib,json,os
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]
def main():
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m26')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'outcome-scenarios.json').read_text())
 current=any(i['schema']=='OutcomeCapabilities' and i['body'].get('receipt_signing_enabled') is True for i in data['responses'])
 r=json.loads((ROOT/('docs/contracts/v2-m27.openapi.json' if current else 'docs/contracts/v2-m26.openapi.json')).read_text());schemas=r['components']['schemas']
 for s in schemas.values():Draft202012Validator.check_schema(s)
 def v(name):return Draft202012Validator({'$ref':'#/components/schemas/'+name,'components':{'schemas':schemas}})
 for item in data['responses']+data['requests']:v(item['schema']).validate(item['body'])
 samples=list(data['obligations'].values())+[data['sandbox']]
 for t in samples:
  v('OutcomeObligation').validate(t)
  document=json.dumps(t['assessment'],ensure_ascii=False,separators=(',',':'),sort_keys=True);assert hashlib.sha256(document.encode()).hexdigest()==t['assessment_sha256']
  for field in ['native_chain_verified','independent_chain_proof','actual_invoice_settled','financial_credit_created']:
   bad=copy.deepcopy(t);bad['summary'][field]=True;assert not v('OutcomeObligation').is_valid(bad)
  bad=copy.deepcopy(t);bad['amount_raw']=1000001;assert not v('OutcomeObligation').is_valid(bad)
 (out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M26','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','obligation_samples':len(samples),'request_and_response_samples':len(data['responses'])+len(data['requests']),'retained_assessment_digests':'PASS','false_native_settlement_credit_and_numeric_amounts':'REJECTED','actual_erp_integration':False},indent=2)+'\n');print('PASS M26 actual outcome, allocation, customer-assertion, dispute and source-attributed decision schemas; false proof/settlement claims rejected.')
if __name__=='__main__':main()
