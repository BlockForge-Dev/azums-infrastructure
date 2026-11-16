"""Approve public CCTP browser fixture templates using the separate customer CLI."""
from pathlib import Path
import json,sys
from dev_stack import environment
from signer_customer_fixture import complete,cctp_mint_proof
ROOT=Path(__file__).resolve().parents[1]
v=json.load(sys.stdin);f=json.loads((ROOT/'.local/m25-browser-fixtures.json').read_text());env=environment('local')
if v['action']=='source':result=complete(env,f['customer'],v['template'],payout=True)
elif v['action']=='mint':result=cctp_mint_proof(env,f['customer'],v['template'])
else:raise ValueError('unsupported public CCTP fixture action')
print(json.dumps(result))
