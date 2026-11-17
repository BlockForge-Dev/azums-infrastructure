"""Fresh rendered DX/support fixtures. All authentication material stays ignored."""
from pathlib import Path
import json
import check_v2_m30 as suite
def prepare():
 try:
  f=suite.setup('m30-browser');p=suite.outcomes.payout(f,scenario='commit_then_timeout');roles={}
  for role in ['finance','auditor']:
   a=suite.signup('m30-browser-'+role);f['client'].call(suite.root(f['org'])+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':suite.iam.mailbox(a['email'])['token']});roles[role]=suite.pay.private(a)
  data={'owner':suite.pay.private(f['actor']),**roles,'org':f['org'],'payout_id':p['id']};Path('.local/m30-browser-fixtures.json').write_text(json.dumps(data,indent=2)+'\n');print('PASS fresh M30 browser fixtures; credentials remain ignored.',flush=True)
 finally:Path('.local/m30-browser-secret-values.json').write_text(json.dumps({'secret':suite.iam.SECRETS})+'\n')
if __name__=='__main__':prepare()
