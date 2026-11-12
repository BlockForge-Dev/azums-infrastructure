"""Independent Python Base ERC-20/RPC fixture construction; no keys or real transactions."""
from pathlib import Path
import copy,hashlib,json
ROOT=Path(__file__).resolve().parents[1]
TOPIC='0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef'
def key(label,size=32):return '0x'+hashlib.sha256(('PUBLIC-NON-TRANSACTION-BASE-FIXTURE|'+label).encode()).hexdigest()[:size*2]
def rpc(result):return {'jsonrpc':'2.0','id':1,'result':result}
def main():
 manifest=json.loads((ROOT/'crates/registry/src/manifest.json').read_text());asset=next(a for a in manifest['assets'] if a['asset_id']=='USDC_BASE');contract=asset['token_identifier'].lower();watch=[key('recipient0',20),key('recipient1',20)];anchor=key('anchor');previous=anchor;observations=[];expected=[];sender=key('envelope_sender',20)
 for bi in range(8):
  number=101+bi;blockhash=key('block'+str(number));txs=[];receipts=[];filtered=[];global_log=0
  for ti in range(8):
   n=bi*8+ti;txhash=key('transaction'+str(n));to=contract if n%2==0 else key('router',20);tx={'hash':txhash,'from':sender,'to':to,'nonce':hex(n),'chainId':'0x2105','blockHash':blockhash,'blockNumber':hex(number),'transactionIndex':hex(ti)};logs=[]
   def log(address,topics,data):
    nonlocal global_log
    result={'address':address,'topics':topics,'data':data,'blockHash':blockhash,'blockNumber':hex(number),'transactionHash':txhash,'transactionIndex':hex(ti),'logIndex':hex(global_log),'removed':False};global_log+=1;return result
   if n%4==0:logs.append(log(key('other_contract',20),[key('nontransfer_topic')],'0x'))
   for _ in range(2 if n<36 else 1):
    i=len(expected);amount=2**256-1 if i==0 else 2**128+i if i%3==0 else 9007199254740993+i;token_sender=key('token_owner'+str(i%3),20);recipient=watch[i%2];ordinal=len(logs);li=global_log
    item=log(contract,[TOPIC,'0x'+'0'*24+token_sender[2:],'0x'+'0'*24+recipient[2:]],'0x'+format(amount,'064x'));logs.append(item);filtered.append(copy.deepcopy(item))
    identity=json.dumps(['0x2105',txhash,ordinal],separators=(',',':')).encode();expected.append({'event_key':hashlib.sha256(identity).hexdigest(),'transaction_hash':txhash,'receipt_log_index':ordinal,'log_index':li,'sender':token_sender,'recipient':recipient,'contract':contract,'asset_id':'USDC_BASE','asset_version':asset['asset_version'],'amount_raw':str(amount),'decimals':6})
   txs.append(tx);receipts.append(rpc({'transactionHash':txhash,'transactionIndex':hex(ti),'blockHash':blockhash,'blockNumber':hex(number),'from':sender,'to':to,'status':'0x1','logs':logs}))
  b={'number':hex(number),'hash':blockhash,'parentHash':previous,'transactions':txs};peer={'chain_id':rpc('0x2105'),'block':rpc(b),'receipts':receipts,'logs':rpc(filtered),'level_tag':'latest','level_block':rpc({k:v for k,v in b.items() if k!='transactions'})};observations.append({'finality':'unsafe','primary':peer,'secondary':copy.deepcopy(peer)});previous=blockhash
 pages=[];h=anchor;number=100
 for i,o in enumerate(observations):pages.append({'expected_revision':i,'mode':'stream','anchor_block':number,'anchor_hash':h,'blocks':[copy.deepcopy(o)]});number+=1;h=o['primary']['block']['result']['hash']
 backfill={'expected_revision':0,'mode':'backfill','anchor_block':100,'anchor_hash':anchor,'blocks':copy.deepcopy(observations)}
 def promotion(obs,level,revision):
  obs=copy.deepcopy(obs);obs['finality']=level
  for name in ['primary','secondary']:obs[name]['level_tag']=level
  return {'expected_revision':revision,'mode':'promote','anchor_block':int(obs['primary']['block']['result']['number'],16),'anchor_hash':obs['primary']['block']['result']['hash'],'blocks':[obs]}
 fork=copy.deepcopy(pages[0]);fork['mode']='reorg';fork['expected_revision']=1
 for name in ['primary','secondary']:
  p=fork['blocks'][0][name];alternate=key('alternate_block');p['block']['result']['hash']=alternate;p['level_block']['result']['hash']=alternate
  for ti,tx in enumerate(p['block']['result']['transactions']):
   tx['blockHash']=alternate
   if ti==0:tx['hash']=key('replacement_transaction')
   receipt=p['receipts'][ti]['result'];receipt['blockHash']=alternate;receipt['transactionHash']=tx['hash']
   for log in receipt['logs']:log.update(blockHash=alternate,transactionHash=tx['hash'])
  p['logs']['result']=[copy.deepcopy(l) for r in p['receipts'] for l in r['result']['logs'] if l['address']==contract]
 simple=copy.deepcopy(pages[0]);simple['blocks'][0]['primary']['block']['result']['transactions']=simple['blocks'][0]['primary']['block']['result']['transactions'][:1]
 for name in ['primary','secondary']:
  p=simple['blocks'][0][name];p['block']['result']['transactions']=p['block']['result']['transactions'][:1];p['receipts']=p['receipts'][:1];p['logs']['result']=[copy.deepcopy(l) for l in p['receipts'][0]['result']['logs'] if l['address']==contract]
 cases=[]
 def both(p,fn):
  for name in ['primary','secondary']:fn(p['blocks'][0][name])
 def logs(p,fn):
  def change(peer):
   for l in peer['receipts'][0]['result']['logs']:
    if l['address']==contract:fn(l)
   peer['logs']['result']=[copy.deepcopy(l) for l in peer['receipts'][0]['result']['logs'] if l['address']==contract]
  both(p,change)
 def case(name,fn,valid=False,events=0):
  p=copy.deepcopy(simple);fn(p);cases.append({'name':name,'page':p,'valid':valid,'event_count':events})
 case('router_sender_is_not_token_owner',lambda p:None,True,2)
 def failed(p):
  def change(peer):peer['receipts'][0]['result'].update(status='0x0',logs=[]);peer['logs']['result']=[]
  both(p,change)
 case('failed_receipt_no_events',failed,True)
 case('zero_transfers_are_valid_not_deposits',lambda p:logs(p,lambda l:l.update(data='0x'+'0'*64)),True)
 case('wrong_chain_id',lambda p:p['blocks'][0]['secondary']['chain_id'].update(result='0x1'))
 def peer_disagreement(p):
  peer=p['blocks'][0]['secondary'];other=key('mismatch');peer['block']['result']['hash']=other;peer['level_block']['result']['hash']=other
  for tx in peer['block']['result']['transactions']:tx['blockHash']=other
  for r in peer['receipts']:
   r['result']['blockHash']=other
   for l in r['result']['logs']:l['blockHash']=other
  for l in peer['logs']['result']:l['blockHash']=other
 case('peer_blockhash_disagreement',peer_disagreement)
 case('positive_receipt_required',lambda p:both(p,lambda peer:peer['receipts'][0]['result'].update(status='0x0')))
 case('missing_receipt',lambda p:p['blocks'][0]['secondary']['receipts'].__setitem__(0,rpc(None)))
 case('wrong_receipt_transaction',lambda p:both(p,lambda peer:peer['receipts'][0]['result'].update(transactionHash=key('wrong_tx'))))
 case('wrong_receipt_block',lambda p:both(p,lambda peer:peer['receipts'][0]['result'].update(blockHash=key('wrong_block'))))
 case('wrong_recipient_vs_filtered_logs',lambda p:p['blocks'][0]['primary']['logs']['result'][0]['topics'].__setitem__(2,'0x'+'0'*24+key('attacker',20)[2:]))
 case('wrong_amount_vs_filtered_logs',lambda p:p['blocks'][0]['primary']['logs']['result'][0].update(data='0x'+'0'*63+'1'))
 case('lookalike_contract_in_filtered_logs',lambda p:p['blocks'][0]['primary']['logs']['result'][0].update(address=key('fake_usdc',20)))
 case('removed_log',lambda p:logs(p,lambda l:l.update(removed=True)))
 case('wrong_topic_count',lambda p:logs(p,lambda l:l['topics'].append(key('extra'))))
 case('noncanonical_address_padding',lambda p:logs(p,lambda l:l['topics'].__setitem__(1,'0x'+'1'*64)))
 case('uint256_overflow_data',lambda p:logs(p,lambda l:l.update(data='0x'+'1'*65)))
 case('short_data',lambda p:logs(p,lambda l:l.update(data='0x01')))
 case('noncanonical_quantity',lambda p:both(p,lambda peer:peer['block']['result'].update(number='0x065')))
 case('unsafe_claimed_safe',lambda p:p['blocks'][0].update(finality='safe'))
 case('private_material_field',lambda p:p['blocks'][0]['primary']['block'].update(private_key='rejected'))
 result={'scope':'Public synthetic RPC fixtures only; hashes are not signed transactions or authenticated chain data','oracle':'Independent Python integers/ABI words and SHA-256 JSON identity; no Rust outputs used','primary_sources':['https://eips.ethereum.org/EIPS/eip-20','https://ethereum.org/en/developers/docs/apis/json-rpc/','https://docs.base.org/specifications/base-protocol/consensus/derivation','https://developers.circle.com/stablecoins/usdc-contract-addresses'],'anchor_block':100,'anchor_hash':anchor,'watch_addresses':watch,'stream_pages':pages,'backfill_page':backfill,'reorg_page':fork,'safe_page':promotion(observations[0],'safe',1),'finalize_page':promotion(observations[0],'finalized',2),'safe_backfill_page':promotion(observations[-1],'safe',8),'finalize_backfill_page':promotion(observations[-1],'finalized',9),'expected_transfers':expected,'cases':cases}
 result['safe_reorg_page']=promotion(fork['blocks'][0],'safe',2);result['finalize_reorg_page']=promotion(fork['blocks'][0],'finalized',3)
 out=ROOT/'crates/base/fixtures/certification.json';out.parent.mkdir(parents=True,exist_ok=True);out.write_text(json.dumps(result,indent=2)+'\n');print(f'Built {len(expected)} independent Base USDC log fixtures, 64 transactions, eight blocks and {len(cases)} cases; no live chain evidence.')
if __name__=='__main__':main()
