"""Supplementary state-sensitive RPC-fixture guard assertions; no live certification."""
from pathlib import Path
import copy,json,os
import check_v2_m14 as qa
root=Path(__file__).resolve().parents[1];fixtures=json.loads((root/'.local/m14-fixtures.json').read_text());a=fixtures['owner'];c=qa.iam.Client();c.call('/v1/auth/login',{'email':a['email'],'password':a['password']});assert a['recovery'],'fresh one-use recovery code required';code=a['recovery'].pop(0);(root/'.local/m14-fixtures.json').write_text(json.dumps(fixtures,indent=2));c.call('/v1/auth/mfa/verify',{'recovery_code':code});org=fixtures['organization_id'];s=qa.create(c,org,'Adversarial fork identity retention');qa.apply(c,org,s,qa.PACK['stream_pages'][0]);results=[]
changed=copy.deepcopy(qa.PACK['cases'][0]['page']);changed.update(mode='reorg',expected_revision=1)
cases=[('block_hash_reused_with_changed_content',changed)]
changed=copy.deepcopy(qa.PACK['stream_pages'][0]);changed.update(mode='reorg',expected_revision=1)
other_hash=qa.PACK['stream_pages'][1]['blocks'][0]['primary']['block']['result']['blockhash']
for peer in ['primary','secondary']:
 b=changed['blocks'][0][peer]['block']['result'];b['blockhash']=other_hash
 for side in ['preTokenBalances','postTokenBalances']:b['transactions'][0]['meta'][side][0]['owner']=qa.PACK['watch_token_accounts'][0]
cases.append(('canonical_instruction_content_changed',changed))
changed=copy.deepcopy(qa.PACK['stream_pages'][0]);old=changed['blocks'][0]['primary']['block']['result']['blockhash'];changed.update(expected_revision=1,anchor_slot=101,anchor_hash=old);changed['blocks'][0]['slot']=102
for peer in ['primary','secondary']:
 v=changed['blocks'][0][peer];v['produced_slots']['result']=[102];v['block']['result'].update(parentSlot=101,previousBlockhash=old,blockhash=other_hash)
 for status in v['statuses']['result']['value']:status['slot']=102
cases.append(('instruction_already_in_canonical_branch',changed))
for expected,page in cases:
 result=qa.apply(c,org,s,page,'rejected');assert result['error_code']==expected,(expected,result['error_code']);state=qa.stream(c,org,s);assert state['revision']==1 and state['current_slot']==101 and state['canonical_events']==13 and len(qa.events(c,org,s))==13
 results.append({'scenario':expected,'status':'PASS','cursor_unchanged':True,'partial_inclusions':0})
out=(root/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m14')).resolve();assert out.is_relative_to(root);out.mkdir(parents=True,exist_ok=True)
(out/'fork-guard-checks.json').write_text(json.dumps({'milestone':'V2 M14','source_mode':'rpc_shaped_fixture','supplementary_assertions':results,'counted_as_additional_runtime_groups':False,'financial_credits':0,'live_certification':False},indent=2)+'\n')
print('PASS three supplementary fork/hash/instruction guard assertions; each rollback preserves all 13 canonical events and the original checkpoint.')
