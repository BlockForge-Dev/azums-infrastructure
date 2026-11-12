"""Validate actual public M16 events against the active contract schemas."""
from pathlib import Path
import copy,json,os
from datetime import datetime,timezone
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]
contract=json.loads((ROOT/'docs/contracts/v2-m16.openapi.json').read_text());schemas=contract['components']['schemas']
for schema in schemas.values():Draft202012Validator.check_schema(schema)
out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m16')).resolve();assert out.is_relative_to(ROOT)
pack=json.loads((out/'collections-fixture-pack.json').read_text());events=pack['events'];assert len(events)==200
def validator_for(name):return Draft202012Validator({'$ref':'#/components/schemas/'+name,'components':{'schemas':schemas}})
validator=validator_for('CollectionFixturePayload');raw=validator_for('CollectionRawEvent')
for event in events:raw.validate(event);validator.validate(json.loads(event['payload']))
for field,value in [('type','deposit.verified'),('financial_credit_created',True),('chain_signature_verified',True),('environment','production')]:
 bad=json.loads(events[0]['payload']);bad[field]=value;assert not validator.is_valid(bad)
bad=json.loads(events[0]['payload']);bad['data']['transfer']['amount_raw']=1;assert not validator.is_valid(bad)
delivery_report=json.loads((out/'webhook-delivery-report.json').read_text())
for item in delivery_report['deliveries']:validator_for('WebhookDelivery').validate(item)
for item in delivery_report['receipts']:validator_for('WebhookReceipt').validate(item)
validator_for('WebhookDelivery').validate(delivery_report['sandbox_acknowledgement_loss']['delivery']);validator_for('WebhookReceipt').validate(delivery_report['sandbox_acknowledgement_loss']['receipt'])
for name in ['CollectionRegistrationInput','CollectionControlInput','WebhookEndpointInput','WebhookControlInput','WebhookReplayInput']:
 v=Draft202012Validator(schemas[name]);assert not v.is_valid({});example={k:('x' if p.get('type')=='string' else 0) for k,p in schemas[name]['properties'].items()};example['private_key']='forbidden';assert not v.is_valid(example)
record={'milestone':'V2 M16','checked_at_utc':datetime.now(timezone.utc).isoformat(),'status':'PASS','actual_fixture_events_validated':200,'actual_raw_event_envelopes_validated':200,'actual_delivery_records_validated':len(delivery_report['deliveries'])+1,'actual_consumer_receipts_validated':len(delivery_report['receipts'])+1,'negative_type_credit_signature_environment_and_numeric_amount_cases':5,'strict_request_schemas':5,'financial_credits':0,'formal_contract_approval':False}
(out/'schema-checks.json').write_text(json.dumps(record,indent=2)+'\n');print('PASS M16 schema checks: 200 actual payloads, 200 raw event records and negative wire semantics.')
