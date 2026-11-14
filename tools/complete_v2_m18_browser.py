"""Customer CLI bridge for browser fixtures. Output is a public signed envelope."""
from pathlib import Path
import json,sys
from signer_customer_fixture import complete
from dev_stack import environment
if __name__=='__main__':
 try:
  fixture=json.loads((Path(__file__).resolve().parents[1]/'.local/m18-fixtures.json').read_text());template=json.load(sys.stdin)
  if template['organization_id']!=fixture['organization_id'] or template['environment']!='local':raise ValueError('fixture context mismatch')
  packet=complete(environment('local'),fixture['customer'],template,payout=True);print(json.dumps(packet))
 except Exception:print('Customer fixture approval unavailable; details omitted.',file=sys.stderr);sys.exit(1)
