"""Fresh local billing browser records. Authentication material stays ignored."""
from pathlib import Path
import json
import check_v2_m29 as suite
from check_v2_m09 import iam,signup
def prepare():
 try:
  f=suite.outcomes.setup('m29-browser');suite.change(f,'fixture_standard_v1','fixture_tax_750_v1')
  for _ in range(3):suite.payout(f)
  suite.reconcile(f);roles={}
  for role in ['finance','auditor']:
   a=signup('m29-browser-'+role);f['client'].call(suite.pay.root(f['org'])+'/invitations',{'email':a['email'],'role':role},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']});roles[role]=suite.pay.private(a)
  data={'owner':suite.pay.private(f['actor']),**roles,'org':f['org']};Path('.local/m29-browser-fixtures.json').write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8');print('PASS fresh billing browser data; credentials retained only in ignored storage.',flush=True)
 finally:Path('.local/m29-browser-secret-values.json').write_text(json.dumps({'secret':iam.SECRETS})+'\n',encoding='utf-8')
if __name__=='__main__':prepare()
