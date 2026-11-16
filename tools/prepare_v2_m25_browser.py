"""Prepare a separate, ignored browser tenant. No real keys or vendor calls."""
from pathlib import Path
import json
import check_v2_m25 as cctp
from check_v2_m09 import iam,signup
ROOT=Path(__file__).resolve().parents[1]
try:
 f=cctp.setup('m25-browser-owner');c=f['client'];o=f['org'];a=signup('m25-browser-auditor');c.call(cctp.pay.root(o)+'/invitations',{'email':a['email'],'role':'auditor'},expected=201);a['client'].call('/v1/invitations/accept',{'token':iam.mailbox(a['email'])['token']})
 t=cctp.create(f,cctp.quote(f),'attestation_missing')['transfer'];cctp.burn(f,t);cctp.pay.wait(c,o,t['source_payout_id'],'chain_finalized_fixture')
 (ROOT/'.local/m25-browser-fixtures.json').write_text(json.dumps({'owner':cctp.pay.private(f['actor']),'auditor':cctp.pay.private(a),'org':o,'customer':f['customer'],'wallets':f['wallets'],'bindings':f['bindings'],'missing_id':t['id']},indent=2)+'\n')
 print('Separate CCTP browser fixtures prepared; credentials remain ignored.')
finally:(ROOT/'.local/m25-browser-secret-values.json').write_text(json.dumps({'secret':iam.SECRETS})+'\n')
