"""Independent Python construction/oracle for public synthetic Solana RPC data.
No private key or transaction is generated. Signatures are deliberately synthetic.
"""
from pathlib import Path
import copy,hashlib,json,struct
ROOT=Path(__file__).resolve().parents[1];ALPHABET='123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
def b58(raw):
 n=int.from_bytes(raw,'big');text=''
 while n:n,r=divmod(n,58);text=ALPHABET[r]+text
 return '1'*(len(raw)-len(raw.lstrip(b'\0')))+text
def key(label):return b58(hashlib.sha256(('PUBLIC-SYNTHETIC-IDENTIFIER|'+label).encode()).digest())
def signature(label):return b58(hashlib.sha512(('NOT-A-TRANSACTION-SIGNATURE|'+label).encode()).digest())
def rpc(result):return {'jsonrpc':'2.0','id':1,'result':result}
def main():
 m=json.loads((ROOT/'crates/registry/src/manifest.json').read_text());assets={a['asset_id']:a for a in m['assets'] if a['network_id']=='solana-mainnet'};program=assets['USDC_SOL']['token_program'];genesis=m['networks'][0]['chain_identity']
 sender=key('sender_owner');recipient=key('recipient_owner');source={a:key('source_'+a) for a in assets};dest={a:key('destination_'+a) for a in assets};anchor=key('anchor');previous=anchor;pre_slot=100
 totals={a:0 for a in assets};expected=[];observations=[]
 for block_index,count in enumerate([13,13,13,13,12,12,12,12]):
  slot=101+block_index;transactions=[];signatures=[]
  for _ in range(count):
   i=len(expected);asset=assets['USDC_SOL' if i%2==0 else 'USDT_SOL'];aid=asset['asset_id'];mint=asset['token_identifier'];amount=9007199254740993+i;before=totals[aid];totals[aid]+=amount;fmt=i%6;sig=signature(str(i));signatures.append(sig)
   keys=[sender,source[aid],dest[aid],mint,program,key('cpi_program')];src_idx=1;dst_idx=2;mint_idx=3;pid=4
   version='legacy';loaded=None
   if fmt==5:
    keys=[sender,source[aid],mint,program,key('cpi_program')];dst_idx=5;mint_idx=2;pid=3;loaded={'writable':[dest[aid]],'readonly':[]};version=0
   checked=fmt in [0,2,4,5]
   if fmt in [0,1,4]:
    info={'source':source[aid],'destination':dest[aid],'authority':sender}
    if checked:info.update(mint=mint,tokenAmount={'amount':str(amount),'decimals':6,'uiAmount':None,'uiAmountString':str(amount//1000000)+'.'+str(amount%1000000).zfill(6)})
    else:info['amount']=str(amount)
    instruction={'program':'spl-token','programId':program,'parsed':{'type':'transferChecked' if checked else 'transfer','info':info}}
    account_keys=[{'pubkey':k,'signer':j==0,'writable':j in [0,1,2],'source':'transaction'} for j,k in enumerate(keys)]
   else:
    data=struct.pack('<BQB',12,amount,6) if checked else struct.pack('<BQ',3,amount)
    instruction={'programIdIndex':pid,'accounts':[src_idx,mint_idx,dst_idx,0] if checked else [src_idx,dst_idx,0],'data':b58(data)};account_keys=keys
   inner=fmt in [4,5];path='inner:0:0' if inner else 'outer:0'
   outer=([{'programId':key('cpi_program'),'accounts':[],'data':''}] if fmt==4 else [{'programIdIndex':4,'accounts':[],'data':''}]) if inner else [instruction]
   def balance(index,owner,raw):return {'accountIndex':index,'mint':mint,'owner':owner,'programId':program,'uiTokenAmount':{'amount':str(raw),'decimals':6,'uiAmount':None,'uiAmountString':'ignored_display_only'}}
   meta={'err':None,'fee':5000,'preTokenBalances':[balance(src_idx,sender,2**64-1-before),balance(dst_idx,recipient,before)],'postTokenBalances':[balance(src_idx,sender,2**64-1-totals[aid]),balance(dst_idx,recipient,totals[aid])],'innerInstructions':[{'index':0,'instructions':[instruction]}] if inner else []}
   if loaded:meta['loadedAddresses']=loaded
   transactions.append({'version':version,'transaction':{'signatures':[sig],'message':{'recentBlockhash':key('historical_recent_blockhash'),'accountKeys':account_keys,'instructions':outer}},'meta':meta})
   expected.append({'event_key':hashlib.sha256(f'solana-spl-v1|{sig}|{path}'.encode()).hexdigest(),'signature':sig,'instruction_path':path,'source_token_account':source[aid],'destination_token_account':dest[aid],'sender_owner':sender,'recipient_owner':recipient,'mint':mint,'asset_id':aid,'asset_version':asset['asset_version'],'amount_raw':str(amount),'decimals':6})
  h=key('block_'+str(slot));block={'blockhash':h,'previousBlockhash':previous,'parentSlot':pre_slot,'blockHeight':slot,'blockTime':None,'transactions':transactions};statuses={'context':{'slot':slot+10},'value':[{'slot':slot,'err':None,'confirmations':10,'confirmationStatus':'confirmed'} for _ in signatures]}
  peer={'genesis':rpc(genesis),'produced_slots':rpc([slot]),'block':rpc(block),'status_signatures':signatures,'statuses':rpc(statuses)}
  observations.append({'slot':slot,'commitment':'confirmed','skipped_slots':[],'primary':peer,'secondary':copy.deepcopy(peer)});previous=h;pre_slot=slot
 stream=[];slot=100;h=anchor
 for i,obs in enumerate(observations):stream.append({'expected_revision':i,'mode':'stream','anchor_slot':slot,'anchor_hash':h,'blocks':[obs]});slot=obs['slot'];h=obs['primary']['block']['result']['blockhash']
 backfill={'expected_revision':0,'mode':'backfill','anchor_slot':100,'anchor_hash':anchor,'blocks':copy.deepcopy(observations)}
 simple=copy.deepcopy(observations[0])
 for peer in ['primary','secondary']:
  simple[peer]['block']['result']['transactions']=simple[peer]['block']['result']['transactions'][:1];simple[peer]['status_signatures']=simple[peer]['status_signatures'][:1];simple[peer]['statuses']['result']['value']=simple[peer]['statuses']['result']['value'][:1]
 base={'expected_revision':0,'mode':'stream','anchor_slot':100,'anchor_hash':anchor,'blocks':[simple]};cases=[]
 def case(name,mutator,valid=False,event_count=0):
  p=copy.deepcopy(base);mutator(p);cases.append({'name':name,'page':p,'valid':valid,'event_count':event_count})
 def both(p,fn):
  for name in ['primary','secondary']:fn(p['blocks'][0][name])
 def tx(peer):return peer['block']['result']['transactions'][0]
 case('historical_landed_blockhash_is_not_pending_expiry',lambda p:None,True,1)
 def failed(p,err):
  def mutate(peer):tx(peer)['meta']['err']=err;peer['statuses']['result']['value'][0]['err']=err
  both(p,mutate)
 case('failed_transfer',lambda p:failed(p,{'InstructionError':[0,{'Custom':1}]}),True)
 case('stale_unlanded_blockhash_failure',lambda p:failed(p,'BlockhashNotFound'),True)
 def spoil_mint(p):
  def mutate(peer):
   t=tx(peer)
   for stage in ['preTokenBalances','postTokenBalances']:
    for v in t['meta'][stage]:v['mint']=key('spoofed_mint')
   t['transaction']['message']['instructions'][0]['parsed']['info']['mint']=key('spoofed_mint')
  both(p,mutate)
 case('spoofed_same_symbol_mint',spoil_mint)
 case('wrong_genesis',lambda p:p['blocks'][0]['secondary']['genesis'].update(result=key('wrong_network')))
 case('peer_blockhash_disagreement',lambda p:p['blocks'][0]['secondary']['block']['result'].update(blockhash=key('other_fork')))
 case('missing_confirmation',lambda p:p['blocks'][0]['primary']['statuses']['result']['value'].__setitem__(0,None))
 case('stale_status_context',lambda p:p['blocks'][0]['secondary']['statuses']['result']['context'].update(slot=1))
 case('status_slot_mismatch',lambda p:p['blocks'][0]['secondary']['statuses']['result']['value'][0].update(slot=99))
 case('unbound_status_signature',lambda p:p['blocks'][0]['secondary']['status_signatures'].__setitem__(0,signature('wrong_status_identity')))
 case('wrong_decimals',lambda p:both(p,lambda peer:tx(peer)['transaction']['message']['instructions'][0]['parsed']['info']['tokenAmount'].update(decimals=9)))
 case('floating_amount',lambda p:both(p,lambda peer:tx(peer)['transaction']['message']['instructions'][0]['parsed']['info']['tokenAmount'].update(amount=1.5)))
 case('zero_amount',lambda p:both(p,lambda peer:tx(peer)['transaction']['message']['instructions'][0]['parsed']['info']['tokenAmount'].update(amount='0')))
 case('raw_u64_overflow',lambda p:both(p,lambda peer:tx(peer)['transaction']['message']['instructions'][0]['parsed']['info']['tokenAmount'].update(amount=str(2**64))))
 case('unexplained_token_delta',lambda p:both(p,lambda peer:tx(peer)['meta']['postTokenBalances'][1]['uiTokenAmount'].update(amount='1')))
 case('spoofed_token_program',lambda p:both(p,lambda peer:tx(peer)['transaction']['message']['instructions'][0].update(programId=key('fake_program'))))
 case('missing_balance_metadata',lambda p:both(p,lambda peer:tx(peer)['meta'].update(preTokenBalances=[])))
 case('malformed_signature',lambda p:both(p,lambda peer:tx(peer)['transaction']['signatures'].__setitem__(0,'not_a_signature')))
 case('private_material_field',lambda p:p['blocks'][0]['primary']['block'].update(private_key='rejected'))
 case('unsupported_version',lambda p:both(p,lambda peer:tx(peer).update(version=1)))
 final=copy.deepcopy(observations[-1]);final['commitment']='finalized'
 for name in ['primary','secondary']:
  for status in final[name]['statuses']['result']['value']:status.update(confirmationStatus='finalized',confirmations=None)
 final_page={'expected_revision':8,'mode':'finalize','anchor_slot':108,'anchor_hash':previous,'blocks':[final]}
 result={'scope':'synthetic_rpc_fixtures_only; identifiers/signatures are public test bytes, not funded wallets or valid transaction signatures','primary_sources':['https://solana.com/docs/rpc/json-structures','https://solana.com/docs/rpc/http/getblock','https://solana.com/docs/rpc/http/getsignaturestatuses','https://github.com/solana-program/token/blob/main/interface/src/instruction.rs'],'oracle':'Python stdlib struct/unbounded integer base58 independent of Rust decoder','anchor_slot':100,'anchor_hash':anchor,'watch_token_accounts':list(dest.values()),'stream_pages':stream,'backfill_page':backfill,'finalize_page':final_page,'expected_transfers':expected,'cases':cases}
 out=ROOT/'crates/solana/fixtures/certification.json';out.parent.mkdir(parents=True,exist_ok=True);out.write_text(json.dumps(result,indent=2)+'\n')
 print(f'Built public RPC-shaped certification pack: {len(expected)} expected SPL transfers, six instruction formats, {len(cases)} cases; no real transaction signature or address provisioned.')
if __name__=='__main__':main()
