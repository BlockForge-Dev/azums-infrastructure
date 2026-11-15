"""Customer-owned protocol signing bridge; emits public proofs only."""
from pathlib import Path
import json,sys
from signer_customer_fixture import complete,treasury_proof
from dev_stack import environment
if __name__=='__main__':
 try:
  f=json.loads((Path(__file__).resolve().parents[1]/'.local/m23-fixtures.json').read_text());document=json.load(sys.stdin)
  assert document['organization_id']==f['browser_org'] and document['environment']=='local'
  result=treasury_proof(environment('local'),f['browser_customer'],document) if document['protocol']=='azums-treasury-fixture-v1' else complete(environment('local'),f['browser_customer'],document,payout=True)
  print(json.dumps(result))
 except Exception:print('Customer protocol signing unavailable; details omitted.',file=sys.stderr);sys.exit(1)
