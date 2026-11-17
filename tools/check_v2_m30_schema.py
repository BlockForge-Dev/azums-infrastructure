"""Independently validate real HTTP wires and minimal immutable consent packages."""
from pathlib import Path
from datetime import datetime,timezone
import copy,hashlib,json,os,re
from jsonschema import Draft202012Validator,FormatChecker
R=Path(__file__).resolve().parents[1];spec=json.loads((R/'docs/contracts/v2-m30.openapi.json').read_text(encoding='utf-8'));out=Path(os.environ.get('AZUMS_EVIDENCE_DIRECTORY',str(R/'evidence/v2/m30')));data=json.loads((out/'developer-scenarios.json').read_text());count=0;cases={}
for w in data['wires']:
 paths=[p for p in spec['paths'] if re.fullmatch(re.sub(r'\{[^}]+\}',r'[^/]+',p),w['path'])];assert len(paths)==1;op=spec['paths'][paths[0]][w['method']]
 def validate(s,v):Draft202012Validator({**s,'components':spec['components']},format_checker=FormatChecker()).validate(v)
 if w['request'] is not None:validate(op['requestBody']['content']['application/json']['schema'],w['request'])
 success=[v['content']['application/json']['schema'] for code,v in op['responses'].items() if code.startswith('2') and 'application/json' in v.get('content',{})]
 assert success
 assert any(Draft202012Validator({**s,'components':spec['components']},format_checker=FormatChecker()).is_valid(w['response']) for s in success),paths[0]
 t=w['response'].get('support_request')
 if t:
  assert hashlib.sha256(t['original_snapshot'].encode()).hexdigest()==t['original_sha256'];assert cases.setdefault(t['id'],t['original_snapshot'])==t['original_snapshot'];snapshot=json.loads(t['original_snapshot']);assert 'signed_envelope' not in snapshot and 'template' not in snapshot
 count+=1
assert {j['asset_id'] for j in data['journeys']}=={'USDC_SOL','USDT_SOL','USDC_BASE'}
assert all(j['runner']=='AUTOMATED_SCRIPT_NOT_INDEPENDENT_DEVELOPER' and not j['actual_payment_verified'] for j in data['journeys'])
assert data['restricted_overview']=={'scopes':['organization:read','payouts:read'],'overview_status':403,'single_payout_status':200,'no_other_product_counts_returned':True}
v=data['cost_transaction'];assert v['native_costs'][0]['modeled_cost_raw']=='5000' and not v['actual_native_cost_verified'];assert data['treasury']['treasury_proposal_ids']
package=data['support_export'];assert hashlib.sha256(package['document'].encode()).hexdigest()==package['document_sha256'];doc=json.loads(package['document']);assert doc['source_is_as_of'] and not doc['staff_access_enabled'] and not doc['financial_authority'] and not doc['actual_payment_verified']
schema={'$ref':'#/components/schemas/DeveloperTransaction','components':spec['components']};bad=copy.deepcopy(v);bad['actual_native_cost_verified']=True;assert not Draft202012Validator(schema).is_valid(bad)
(out/'schema-checks.json').write_text(json.dumps({'milestone':'V2 M30','status':'PASS','actual_http_wires':count,'scripted_asset_journeys':3,'independent_developers':0,'original_case_snapshots':len(cases),'false_live_claim_rejected':True,'full_m30_done':False,'checked_at_utc':datetime.now(timezone.utc).isoformat()},indent=2)+'\n');print(f'PASS M30 {count} actual wires, three scripted asset journeys, immutable source/consent digests and false-live rejection.')
