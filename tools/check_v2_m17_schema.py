"""Validate actual checkout/order/event evidence against the active contract."""
from pathlib import Path
from datetime import datetime,timezone
import json,os
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1];contract=json.loads((ROOT/'docs/contracts/v2-m17.openapi.json').read_text());schemas=contract['components']['schemas']
for schema in schemas.values():Draft202012Validator.check_schema(schema)
def validator(n):return Draft202012Validator({'$ref':'#/components/schemas/'+n,'components':{'schemas':schemas}})
out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m17')).resolve();assert out.is_relative_to(ROOT);report=json.loads((out/'checkout-scenarios.json').read_text());count=events=0
for scenario in report['scenarios']:
 validator('PaymentOrder').validate(scenario['order']);validator('PublicCheckout').validate(scenario['public_checkout']);count+=1
 for e in scenario['events']:validator('CheckoutEvent').validate(e);validator('CheckoutFixturePayload').validate(json.loads(e['payload']));events+=1
sample=json.loads((out/'signed-order-sample.json').read_text());validator('CheckoutEventDetail').validate(sample['detail']);validator('WebhookReceipt').validate(sample['receipt'])
for allocation in json.loads(sample['detail']['allocation_snapshot']):validator('OrderAllocation').validate(allocation)
bad=dict(report['scenarios'][0]['public_checkout']);bad['organization_id']='forbidden';assert not validator('PublicCheckout').is_valid(bad)
for name in ['CheckoutBrandInput','PaymentOrderInput']:
 v=validator(name);assert not v.is_valid({});assert not v.is_valid({'private_key':'not permitted'})
for field,value in [('financial_credit_created',True),('actual_deposit_verified',True),('merchant_invoice_settled',True),('state','paid')]:
 bad=dict(report['scenarios'][0]['public_checkout']['summary']);bad[field]=value;assert not validator('CheckoutSummary').is_valid(bad)
result={'milestone':'V2 M17','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','actual_owned_and_public_order_pairs':count,'actual_state_event_records':events,'signed_detail_and_receipt':'PASS','allocation_snapshot':'PASS','strict_public_privacy_and_false_financial_claims':'PASS','formal_contract_approval':False,'financial_credits':0}
(out/'schema-checks.json').write_text(json.dumps(result,indent=2)+'\n');print(f'PASS M17 schemas: {count} actual owned/public pairs, {events} immutable event records, signed detail and negative privacy/credit claims.')
