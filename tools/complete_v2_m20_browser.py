"""External customer approval bridge for browser fixtures; never outputs a key."""
from pathlib import Path
import json,sys
from signer_customer_fixture import complete
from dev_stack import environment
if __name__=='__main__':
 try:
  f=json.loads((Path(__file__).resolve().parents[1]/'.local/m20-fixtures.json').read_text());template=json.load(sys.stdin)
  if template['organization_id']!=f['organization_id'] or template['environment']!='local':raise ValueError('fixture context mismatch')
  print(json.dumps(complete(environment('local'),f['customer'],template,payout=True)))
 except Exception:print('Customer fixture approval unavailable; details omitted.',file=sys.stderr);sys.exit(1)
