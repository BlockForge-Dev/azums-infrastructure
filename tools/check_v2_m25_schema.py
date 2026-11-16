"""Actual CCTP fixture wire samples and retained byte commitments; no native verdict."""
from pathlib import Path
from datetime import datetime,timezone
import copy,hashlib,json,os,subprocess
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]
def main():
 c=json.loads((ROOT/'docs/contracts/v2-m25.openapi.json').read_text());schemas=c['components']['schemas']
 for v in schemas.values():Draft202012Validator.check_schema(v)
 def validator(n):return Draft202012Validator({'$ref':'#/components/schemas/'+n,'components':{'schemas':schemas}})
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m25')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'crosschain-scenarios.json').read_text());validator('CctpCapabilities').validate(data['capabilities']);validator('CctpQuoteResult').validate(data['quote']);validator('CctpTransfersResult').validate(data['transfers']);validator('CctpTransfer').validate(data['sandbox'])
 assert hashlib.sha256(data['quote']['document'].encode()).hexdigest()==data['quote']['document_sha256'];validator('CctpQuote').validate(json.loads(data['quote']['document']))
 for t in data['transfers']['transfers']:
  for key,name in [('attestation','CctpAttestation'),('mint_approval','CctpMintTemplate'),('mint_proof','CctpMintProof'),('mint_evidence','CctpMintFact')]:
   if t[key] is not None:validator(name).validate(json.loads(t[key]))
  for key in ['attestation','mint_evidence']:
   if t[key] is not None:assert hashlib.sha256(t[key].encode()).hexdigest()==t[key+'_sha256']
  assert t['source']['dispatch_attempts']<=1 and t['mint_dispatches']<=1
  if t['status']=='DESTINATION_VERIFIED_FIXTURE':assert t['source']['state']=='chain_finalized_fixture' and json.loads(t['mint_evidence'])['state']=='finalized_fixture'
  for key in ['native_burn_verified','circle_attestation_verified','native_mint_verified','production_enabled','financial_credit_created']:
   v=copy.deepcopy(t);v[key]=True;assert not validator('CctpTransfer').is_valid(v)
  v=copy.deepcopy(t);v['quote']['amount_raw']=1000001;assert not validator('CctpTransfer').is_valid(v)
 for v in data['events'].values():
  validator('CctpEventsResult').validate(v)
  for e in v['events']:assert hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256']
 for p in data['source_packets'].values():validator('SignedPayout').validate(p)
 for p in data['mint_proofs'].values():validator('CctpMintProof').validate(p)
 (out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M25','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','transfer_samples':len(data['transfers']['transfers']),'events':sum(len(v['events']) for v in data['events'].values()),'raw_string_and_false_native_claims':'REJECTED','circle_sandbox_verified':False,'native_chain_verification':False},indent=2)+'\n');print('PASS actual CCTP quote, transfer, source binding, attestation, mint proof, nonce effect and decision schemas; false native claims rejected.')
if __name__=='__main__':main()
