"""Fresh browser fixture only; authentication material remains ignored."""
from pathlib import Path
import json
import check_v2_m26 as suite
from check_v2_m09 import iam,signup
try:
 f=suite.setup('m27-browser');p=suite.payout(f,'1234567');c=f['client'];o=f['org'];a=signup('m27-browser-auditor');c.call(suite.pay.root(o)+'/invitations',{'email':a['email'],'role':'auditor'},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
 v={'owner':suite.pay.private(f['actor']),'auditor':suite.pay.private(a),'org':o,'source_id':p['id']};(Path('.local/m27-browser-fixtures.json')).write_text(json.dumps(v,indent=2)+'\n');print('PASS isolated outcome browser setup; credentials retained only in ignored storage.')
finally:Path('.local/m27-browser-secret-values.json').write_text(json.dumps({'secret':iam.SECRETS})+'\n')
