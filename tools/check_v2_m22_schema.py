"""Validate actual sponsor policy/grant/receipt snapshots and exact native-unit accounting."""
from pathlib import Path
from datetime import datetime,timezone
from jsonschema import Draft202012Validator
import copy,hashlib,json,os
ROOT=Path(__file__).resolve().parents[1];c=json.loads((ROOT/'docs/contracts/v2-m22.openapi.json').read_text());s=c['components']['schemas']
def valid(n,v):Draft202012Validator({'$ref':'#/components/schemas/'+n,'components':{'schemas':s}}).validate(v)
def main():
 for schema in s.values():Draft202012Validator.check_schema(schema)
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m22')).resolve();assert out.is_relative_to(ROOT);data=json.loads((out/'sponsor-scenarios.json').read_text());valid('BaseSponsorAccountsResult',data['accounts']);valid('BaseSponsorPoliciesResult',data['policies']);valid('BaseSponsorUsageResult',data['usage']);events=0
 for a in data['accounts']['accounts']:
  valid('BaseSponsorAccount',a);doc=json.loads(a['document']);valid('BaseSponsorAccountDocument',doc);assert hashlib.sha256(a['document'].encode()).hexdigest()==a['document_sha256'] and not doc['certified'] and not doc['deployed']
 for p in data['policies']['policies']:
  valid('BaseSponsorPolicy',p);doc=json.loads(p['document']);valid('BaseSponsorPolicyDocument',doc);assert hashlib.sha256(p['document'].encode()).hexdigest()==p['document_sha256'];assert doc['organization_id']==p['organization_id'] and doc['expires_at']==p['expires_at']
 for row in data['reservations']:
  valid('BaseSponsorReservation',row);g=json.loads(row['grant_payload']);valid('BaseSponsorGrant',g);assert hashlib.sha256(row['grant_payload'].encode()).hexdigest()==row['grant_sha256'] and g['id']==row['id'];history=data['events'][row['id']];assert [e['revision'] for e in history]==list(range(1,row['revision']+1))
  for e in history:valid('BaseSponsorEvent',e);valid('BaseSponsorReservation',json.loads(e['payload']));assert hashlib.sha256(e['payload'].encode()).hexdigest()==e['payload_sha256'];events+=1
 for sample in data['samples']:
  valid('BaseSponsorUsageResult',sample['usage'])
  for row in sample['reservations']:valid('BaseSponsorReservation',row)
 for row in data['reservations']:
  bad=copy.deepcopy(row);bad['fee_ceiling_wei']=int(bad['fee_ceiling_wei']);assert not Draft202012Validator({'$ref':'#/components/schemas/BaseSponsorReservation','components':{'schemas':s}}).is_valid(bad)
 for value in ['0','41999999999999','1000000000000000001','1e18','042000000000000']:
  bad=copy.deepcopy(data['reservations'][0]);bad['fee_ceiling_wei']=value;assert not Draft202012Validator({'$ref':'#/components/schemas/BaseSponsorReservation','components':{'schemas':s}}).is_valid(bad)
 for packet in data['signed_packets'].values():valid('SignedPayout',packet);assert packet['proof']['template']['network_id']=='base-mainnet' and packet['fee_signature']['public_key']==packet['proof']['template']['base_sponsorship']['fee_payer_public_key']
 for claim in ['actual_eth_spend_verified','actual_eth_balance_verified','customer_principal_charged','billing_enabled']:
  bad=copy.deepcopy(data['usage']);bad[claim]=True
  assert not Draft202012Validator({'$ref':'#/components/schemas/BaseSponsorUsageResult','components':{'schemas':s}}).is_valid(bad)
 (out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M22','status':'PASS','checked_at_utc':datetime.now(timezone.utc).isoformat(),'policy_versions':len(data['policies']['policies']),'reservations':len(data['reservations']),'immutable_events':events,'signed_fee_envelopes':len(data['signed_packets']),'false_sol_spend_balance_principal_billing_claims':'REJECTED','formal_approval':False},indent=2)+'\n');print(f'PASS M22 actual wire schemas: {len(data["reservations"])} fee reservations and {events} immutable snapshots; false real-cost claims rejected.')
if __name__=='__main__':main()
