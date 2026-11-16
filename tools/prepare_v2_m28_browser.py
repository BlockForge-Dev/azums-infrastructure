"""Browser fixtures only. Never print authentication material."""
from pathlib import Path
import json
import check_v2_m28 as suite
from check_v2_m09 import iam,signup
try:
 f=suite.outcomes.setup('m28-browser');p=suite.fresh_payout(f,'commit_then_timeout');p=suite.pay.wait(f['client'],f['org'],p['id'],'unknown_outcome');roles={}
 for role in ['operator','auditor']:
  a=signup('m28-browser-'+role);f['client'].call(suite.pay.root(f['org'])+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});roles[role]=suite.pay.private(a)
 v={'owner':suite.pay.private(f['actor']),**roles,'org':f['org'],'source_id':p['id'],'signed_sha256':p['signed_sha256']};Path('.local/m28-browser-fixtures.json').write_text(json.dumps(v,indent=2)+'\n');print('PASS fresh recovery browser fixture; credentials retained only in ignored storage.')
finally:Path('.local/m28-browser-secret-values.json').write_text(json.dumps({'secret':iam.SECRETS})+'\n')
