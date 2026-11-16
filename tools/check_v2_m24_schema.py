"""Validate actual local risk wire samples, retained bytes and false-claim rejection."""
from pathlib import Path
import copy,hashlib,json,os
from datetime import datetime,timezone
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]
def main():
 contract=json.loads((ROOT/'docs/contracts/v2-m24.openapi.json').read_text());schemas=contract['components']['schemas']
 for schema in schemas.values():Draft202012Validator.check_schema(schema)
 def validator(name):return Draft202012Validator({'$ref':'#/components/schemas/'+name,'components':{'schemas':schemas}})
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m24')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'risk-scenarios.json').read_text())
 for key,name in [('capabilities','RiskCapabilities'),('control','RiskControlResult'),('cases','RiskCases'),('reviews','RiskReviews'),('authorizations','RiskAuthorizations')]:validator(name).validate(data[key])
 for key,rows in [('cases',data['cases']['cases']),('authorizations',data['authorizations']['authorizations'])]:
  assert rows
  for row in rows:
   for field in ['evidence','snapshot']:
    if field in row:assert hashlib.sha256(row[field].encode()).hexdigest()==row[field+'_sha256']
    if field in row:validator('RiskEvidence' if field=='evidence' else 'RiskSnapshot').validate(json.loads(row[field]))
 for field in ['vendor_connected','production_cleared','native_signer_enforcement','external_data_transfer','sanctions_override']:
  altered=copy.deepcopy(data['capabilities']);altered[field]=True;assert not validator('RiskCapabilities').is_valid(altered)
 for packet in data['signed_packets'].values():validator('SignedPayout').validate(packet)
 for row in data['cases']['cases']:
  ev=json.loads(row['evidence']);assert ev['request']['subject_sha256']==hashlib.sha256(row['subject_ref'].encode()).hexdigest() and ev['outcome']==row['outcome'];bad=copy.deepcopy(ev);bad['vendor_verified']=True;assert not validator('RiskEvidence').is_valid(bad)
 assert data['reviews']['reviews'];assert all(json.loads(r['evidence'])['provider']=='azums_internal_risk_dataset_v1' for r in data['cases']['cases'])
 (out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M24','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','case_samples':len(data['cases']['cases']),'review_samples':len(data['reviews']['reviews']),'authorization_samples':len(data['authorizations']['authorizations']),'false_live_claims':'REJECTED','vendor_sandbox_verified':False},indent=2)+'\n');print('PASS actual risk wire schemas, retained evidence digests and false live-claim rejection.')
if __name__=='__main__':main()
