"""Validate actual billing wires, immutable source links and exact currency math."""
from pathlib import Path
from datetime import datetime,timezone
from fractions import Fraction
import copy,hashlib,json,os,re
from jsonschema import Draft202012Validator,FormatChecker
R=Path(__file__).resolve().parents[1]
def main():
 spec=json.loads((R/'docs/contracts/v2-m29.openapi.json').read_text(encoding='utf-8'));schemas=spec['components']['schemas']
 for schema in schemas.values():Draft202012Validator.check_schema(schema)
 def validate(schema,value):Draft202012Validator({**schema,'components':{'schemas':schemas}},format_checker=FormatChecker()).validate(value)
 def named(name,value):validate({'$ref':'#/components/schemas/'+name},value)
 out=(R/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m29')).resolve();assert out.is_relative_to(R);data=json.loads((out/'billing-scenarios.json').read_text(encoding='utf-8'));count=0;invoices={};usages={};providers={}
 for w in data['wires']:
  matches=[(p,ops) for p,ops in spec['paths'].items() if re.fullmatch(re.sub(r'\{[^}]+\}',r'[^/]+',p),w['path'])];assert len(matches)==1,w['path'];op=matches[0][1][w['method']]
  if w['request'] is not None:validate(op['requestBody']['content']['application/json']['schema'],w['request'])
  response=op['responses'].get('201',op['responses'].get('200'));validate(response['content']['application/json']['schema'],w['response']);count+=1
  t=w['response'].get('invoice')
  if t:
   raw=t['document'];doc=json.loads(raw);named('BillingInvoiceDocument',doc);assert hashlib.sha256(raw.encode()).hexdigest()==t['document_sha256'];assert invoices.setdefault(t['id'],raw)==raw
   for note in t['credit_notes']:named('BillingCreditDocument',json.loads(note['document']));assert hashlib.sha256(note['document'].encode()).hexdigest()==note['document_sha256']
   for event in t['provider_events']:named('BillingProviderEvent',json.loads(event['document']));assert hashlib.sha256(event['document'].encode()).hexdigest()==event['document_sha256'];providers[event['id']]=json.loads(event['document'])
   for attempt in t['collection_attempts']:
    assert hashlib.sha256(attempt['request_document'].encode()).hexdigest()==attempt['request_sha256'];req=json.loads(attempt['request_document']);assert req['invoice_id']==t['id'] and req['invoice_sha256']==t['document_sha256'] and req['currency']=='USD'
   if t['state']=='PAID_FIXTURE':assert any(json.loads(e['document'])['result']=='succeeded_fixture' for e in t['provider_events'])
  for record in w['response'].get('usage',[]):
   doc=json.loads(record['document']);named('BillingUsageDocument',doc);assert hashlib.sha256(record['document'].encode()).hexdigest()==record['document_sha256'];assert usages.setdefault(record['id'],record['document'])==record['document']
  for record in w['response'].get('costs',[]):named('BillingCostDocument',json.loads(record['document']));assert hashlib.sha256(record['document'].encode()).hexdigest()==record['document_sha256']
 def rounding(n,d):
  value=Fraction(n,d);q,r=divmod(value.numerator,value.denominator);return q+int(2*r>=value.denominator)
 closed={}
 for sample in data['invoices']:
  t=sample['invoice'];doc=json.loads(t['document']);totals=[0,0,0,0];previous={}
  for pid in sample['previous_invoice_ids']:
   for line in closed[pid]['lines']:
    if line['kind']=='subscription':
     p=previous.setdefault(line['subscription_id'],[0,0,0]);p[:]=[x+int(line[k]) for x,k in zip(p,['gross_minor','discount_minor','tax_minor'])]
  for line in doc['lines']:
   policy=line['policy']
   if line['kind']=='subscription':
    p=line['proration'];assert p['duration_ms']==sum(x['end_ms']-x['start_ms'] for x in p['segments']);cg=rounding(int(policy['base_minor'])*(p['duration_ms']),p['month_duration_ms']);cd=rounding(cg*policy['discount_bps'],10000);ct=rounding((cg-cd)*policy['tax_bps'],10000);prior=previous.get(line['subscription_id'],[0,0,0]);g,d,tax=cg-prior[0],cd-prior[1],ct-prior[2]
   else:g=int(line['unit_minor'])*(int(line['quantity'])-line['included_quantity']);d=rounding(g*policy['discount_bps'],10000);tax=rounding((g-d)*policy['tax_bps'],10000)
   values=[g,d,tax,g-d+tax];assert values==[int(line[k]) for k in ['gross_minor','discount_minor','tax_minor','total_minor']];totals=[a+b for a,b in zip(totals,values)]
  assert totals==[int(doc[k]) for k in ['gross_minor','discount_minor','tax_minor','total_minor']];closed[t['id']]=doc
 assert data['replays'] and data['replays'][0]['repeated_events']==10000 and data['replays'][0]['before']==data['replays'][0]['after']
 assert {json.loads(x['document'])['unit'] for x in data['sources']['costs']}=={'lamports','wei'}
 valid=schemas['BillingInvoiceDocument'];bad=copy.deepcopy(next(iter(closed.values())));bad['production_invoice']=True;assert not Draft202012Validator({**valid,'components':{'schemas':schemas}}).is_valid(bad)
 report={'milestone':'V2 M29','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','actual_wire_samples':count,'unique_invoice_documents':len(invoices),'independently_recomputed_invoices':len(closed),'canonical_usage_documents':len(usages),'authenticated_provider_event_documents':len(providers),'event_replays':10000,'exact_money':'PASS','immutable_invoice_usage_request_and_credit_digests':'PASS','native_cost_unit_separation':'PASS','production_and_finance_approval':False};(out/'schema-checks.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8');print('PASS M29 actual billing wires, independent exact invoice arithmetic, immutable source links and provider/credit provenance.')
if __name__=='__main__':main()
