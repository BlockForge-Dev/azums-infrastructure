"""Check retained policy documents, authorization transitions and false financial claims."""
from pathlib import Path
from datetime import datetime,timezone
import copy,hashlib,json,os
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1];contract=json.loads((ROOT/'docs/contracts/v2-m20.openapi.json').read_text());schemas=contract['components']['schemas']
def valid(name,v):Draft202012Validator({'$ref':'#/components/schemas/'+name,'components':{'schemas':schemas}}).validate(v)
def main():
 for s in schemas.values():Draft202012Validator.check_schema(s)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m20')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'financial-scenarios.json').read_text())
 valid('FinancialControlResult',data['control']);valid('FinancialPoliciesResult',data['policies']);valid('FinancialBudgetsResult',data['budgets']);events=0
 for p in data['policies']['policies']:
  valid('FinancialPolicy',p);doc=json.loads(p['document']);valid('FinancialPolicyDocument',doc);assert hashlib.sha256(p['document'].encode()).hexdigest()==p['document_sha256'];assert p['expires_at']==doc['expires_at'] and p['id']==doc['policy_id']
 for a in data['authorizations']:
  valid('FinancialAuthorization',a);history=data['events'][a['id']];assert [e['revision'] for e in history]==list(range(1,a['revision']+1))
  for e in history:valid('FinancialEvent',e);valid('FinancialAuthorization',json.loads(e['payload']));assert hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256'];events+=1
 for snap in data['snapshots']:
  valid('FinancialBudgetsResult',snap['budgets'])
  for a in snap['authorizations']:valid('FinancialAuthorization',a)
 bad=copy.deepcopy(data['control']['control']);bad['external_signer_enforcement']='certified'
 assert not Draft202012Validator(schemas['FinancialControl']).is_valid(bad)
 (out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M20','status':'PASS','checked_at_utc':datetime.now(timezone.utc).isoformat(),'policy_versions':len(data['policies']['policies']),'authorizations':len(data['authorizations']),'immutable_events':events,'strict_monitor_only_claims':'PASS','formal_approval':False},indent=2)+'\n');print(f'PASS M20 wire schemas: {len(data["authorizations"])} authorizations and {events} immutable transitions; false certification rejected.')
if __name__=='__main__':main()
