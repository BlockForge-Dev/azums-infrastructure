"""Read-only public metadata recheck. No wallet, key, signature or transaction calls.

One public source per network is informational, not dual-provider certification.
Issuer reference pages are rechecked without copying their full copyrighted text.
"""
from pathlib import Path
from datetime import datetime,timezone
import hashlib,json,urllib.request,urllib.error
ROOT=Path(__file__).resolve().parents[1]
class NoRedirect(urllib.request.HTTPRedirectHandler):
 def redirect_request(self,*args,**kwargs):return None
OPENER=urllib.request.build_opener(NoRedirect())
def fetch(url,body=None,limit=2000000):
 headers={'User-Agent':'Azums-Engineering-Metadata-Check/0.1','Content-Type':'application/json'}
 req=urllib.request.Request(url,data=None if body is None else json.dumps(body).encode(),headers=headers)
 with OPENER.open(req,timeout=10) as response:
  raw=response.read(limit+1);assert len(raw)<=limit,'bounded source response exceeded'
  return raw

def main():
 manifest=json.loads((ROOT/'crates/registry/src/manifest.json').read_text());checks=[]
 for url in sorted({a['issuer_source'] for a in manifest['assets']}):
  tokens=[a['token_identifier'] for a in manifest['assets'] if a['issuer_source']==url]
  try:
   raw=fetch(url);text=raw.decode();matches=[token in text for token in tokens]
   checks.append({'kind':'issuer_reference','url':url,'identifiers':tokens,'status':'PASS' if all(matches) else 'MISMATCH','sha256_of_download':hashlib.sha256(raw).hexdigest()})
  except Exception as error:checks.append({'kind':'issuer_reference','url':url,'status':'UNAVAILABLE','error_class':type(error).__name__})
 for network,url in [('solana-mainnet','https://api.mainnet-beta.solana.com'),('base-mainnet','https://mainnet.base.org')]:
  def rpc(method,params):
   body=json.loads(fetch(url,{'jsonrpc':'2.0','id':1,'method':method,'params':params},65536));assert body['jsonrpc']=='2.0' and body['id']==1 and 'error' not in body;return body['result']
  try:
   expected=next(n['chain_identity'] for n in manifest['networks'] if n['network_id']==network)
   observed=rpc('getGenesisHash' if network.startswith('solana') else 'eth_chainId',[])
   assert observed==expected,'network identity mismatch'
   assets=[]
   for a in [a for a in manifest['assets'] if a['network_id']==network]:
    if network.startswith('solana'):
     result=rpc('getAccountInfo',[a['token_identifier'],{'encoding':'jsonParsed','commitment':'finalized'}]);v=result['value'];info=v['data']['parsed']['info'];assert v['owner']==a['token_program'] and info['isInitialized'] is True and info['decimals']==a['decimals']
     assets.append({'asset_id':a['asset_id'],'token_identifier':a['token_identifier'],'decimals':info['decimals'],'token_program':v['owner'],'observed_slot':result['context']['slot']})
    else:
     word=rpc('eth_call',[{'to':a['token_identifier'],'data':'0x313ce567'},'finalized']);assert int(word,16)==a['decimals'];assets.append({'asset_id':a['asset_id'],'token_identifier':a['token_identifier'],'decimals':int(word,16)})
   checks.append({'kind':'single_public_rpc_metadata','network':network,'url':url,'status':'PASS','chain_identity':observed,'assets':assets})
  except Exception as error:checks.append({'kind':'single_public_rpc_metadata','network':network,'url':url,'status':'UNAVAILABLE_OR_MISMATCH','error_class':type(error).__name__})
 report={'milestone':'V2 M10','checked_at_utc':datetime.now(timezone.utc).isoformat(),'checks':checks,'single_public_sources_only':True,'dual_live_provider_certification':False,'mainnet_payments_enabled':False,'manifest_signature_present':False}
 out=ROOT/'evidence/v2/m10';out.mkdir(parents=True,exist_ok=True);(out/'public-source-checks.json').write_text(json.dumps(report,indent=2)+'\n')
 for c in checks:print(c['kind'],c.get('network',c['url']),c['status'])
 print('Read-only metadata evidence saved; unavailable public endpoints remain uncertified.')
 if any(c['status']!='PASS' for c in checks):raise SystemExit(1)
if __name__=='__main__':main()
