"""Supplementary safe-prefix fixture reorg assertions; no L1/finality proof."""
from pathlib import Path
import copy,json,os,time
import check_v2_m15 as qa
ROOT=Path(__file__).resolve().parents[1]
def main():
 # The full M15 replay and this supplement share the same synthetic user.
 # Preserve its 300/minute server quota; start this burst in a fresh window.
 remaining=60-time.time()%60+1
 print('Waiting for a fresh fixture API quota window; server limits remain unchanged.',flush=True)
 deadline=time.monotonic()+remaining
 while time.monotonic()<deadline:time.sleep(max(0,min(1,deadline-time.monotonic())))
 fixture=json.loads((ROOT/'.local/m15-fixtures.json').read_text());account=fixture['owner'];c=qa.iam.Client();c.call('/v1/auth/login',{'email':account['email'],'password':account['password']});assert account['recovery'],'fresh one-use recovery code required';code=account['recovery'].pop(0);(ROOT/'.local/m15-fixtures.json').write_text(json.dumps(fixture,indent=2));c.call('/v1/auth/mfa/verify',{'recovery_code':code});org=fixture['organization_id'];results=[]
 s=qa.create(c,org,'Safe fixture reorg to initial anchor');qa.apply(c,org,s,qa.PACK['stream_pages'][0]);qa.apply(c,org,s,qa.PACK['safe_page']);page=copy.deepcopy(qa.PACK['reorg_page']);page['expected_revision']=2;qa.apply(c,org,s,page);state=qa.stream(c,org,s);assert state['safe_block'] is None and state['finalized_block'] is None and state['canonical_events']==16 and state['revision']==3;rows=qa.events(c,org,s);assert len(rows)==32 and all(r['state']=='unsafe_fixture' for r in rows if r['canonical'])
 results.append({'scenario':'replace_safe_history_to_initial_anchor','status':'PASS','canonical_events':16,'retained_inclusions':32,'safe_block':None,'finalized_block':None})
 s=qa.create(c,org,'Safe fixture retained prefix');page=copy.deepcopy(qa.PACK['backfill_page']);page['blocks']=page['blocks'][:2];qa.apply(c,org,s,page)
 second=copy.deepcopy(qa.PACK['stream_pages'][1]['blocks'][0]);head=second['primary']['block']['result']['hash'];first=qa.PACK['stream_pages'][0]['blocks'][0]['primary']['block']['result']['hash']
 promotion={'expected_revision':1,'mode':'promote','anchor_block':102,'anchor_hash':head,'blocks':[copy.deepcopy(second)]};promotion['blocks'][0]['finality']='safe'
 for peer in ['primary','secondary']:promotion['blocks'][0][peer]['level_tag']='safe'
 qa.apply(c,org,s,promotion);assert qa.stream(c,org,s)['safe_block']==102
 alternate=qa.PACK['reorg_page']['blocks'][0]['primary']['block']['result']['hash']
 for name in ['primary','secondary']:
  peer=second[name];peer['block']['result']['hash']=alternate;peer['level_block']['result']['hash']=alternate
  for tx in peer['block']['result']['transactions']:tx['blockHash']=alternate
  for receipt in peer['receipts']:
   receipt['result']['blockHash']=alternate
   for log in receipt['result']['logs']:log['blockHash']=alternate
  for log in peer['logs']['result']:log['blockHash']=alternate
 qa.apply(c,org,s,{'expected_revision':2,'mode':'reorg','anchor_block':101,'anchor_hash':first,'blocks':[second]});state=qa.stream(c,org,s);assert state['current_block']==102 and state['safe_block']==101 and state['finalized_block'] is None and state['canonical_events']==32
 rows=qa.events(c,org,s);assert len(rows)==48 and all(r['state']==('safe_fixture' if r['block_number']==101 else 'unsafe_fixture') for r in rows if r['canonical'])
 results.append({'scenario':'replace_safe_suffix_preserve_safe_prefix','status':'PASS','current_block':102,'safe_block':101,'finalized_block':None,'canonical_events':32,'retained_inclusions':48})
 out=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m15')).resolve();assert out.is_relative_to(ROOT);out.mkdir(parents=True,exist_ok=True)
 (out/'safe-reorg-checks.json').write_text(json.dumps({'milestone':'V2 M15','source_mode':'rpc_shaped_fixture','supplementary_assertions':results,'counted_as_additional_runtime_groups':False,'financial_credits':0,'live_certification':False},indent=2)+'\n')
 print('PASS supplementary safe-history reorg assertions: safe can be replaced, retained safe prefix stays truthful, and old inclusions remain available.')
if __name__=='__main__':main()
