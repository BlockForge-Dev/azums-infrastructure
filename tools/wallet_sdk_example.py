"""Standard-library example of the local M12 API. No private wallet keys.

Set AZUMS_API_KEY_FILE to a private file containing a scoped sandbox API key.
python tools/wallet_sdk_example.py --organization <uuid> create --customer customer_001 --network solana-mainnet --binding <uuid> --idempotency request_customer_001
python tools/wallet_sdk_example.py --organization <uuid> inspect --wallet <uuid>
python tools/wallet_sdk_example.py --organization <uuid> reconcile --wallet <uuid>
"""
from pathlib import Path
import argparse,json,os,urllib.request,urllib.error,uuid

class WalletClient:
    def __init__(self,base,organization,key):
        if base not in ['http://127.0.0.1:18080','http://127.0.0.1:18090']:raise ValueError('example is restricted to the local development stacks')
        self.base=base+'/v1/organizations/'+str(uuid.UUID(organization))+'/wallets';self.key=key
        self.opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
    def call(self,suffix='',body=None,idempotency=None):
        headers={'Authorization':'Bearer '+self.key,'Content-Type':'application/json'}
        if idempotency:headers['Idempotency-Key']=idempotency
        request=urllib.request.Request(self.base+suffix,data=None if body is None else json.dumps(body).encode(),headers=headers)
        try:response=self.opener.open(request,timeout=8)
        except urllib.error.HTTPError as error:
            with error:value=json.load(error)
            raise RuntimeError(f"API HTTP {error.code}: {value.get('message','request rejected')}") from None
        except OSError:
            raise RuntimeError('Transport outcome unknown. Inspect the original request; do not choose a new idempotency key.') from None
        with response:return json.load(response)
    def create(self,customer,network,binding,idempotency):
        return self.call(body={'customer_reference':customer,'network_id':network,'binding_id':str(uuid.UUID(binding))},idempotency=idempotency)
    def inspect(self,wallet):return self.call('/'+str(uuid.UUID(wallet)))
    def reconcile(self,wallet):return self.call('/'+str(uuid.UUID(wallet))+'/reconcile',{})

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--base',default='http://127.0.0.1:18080');parser.add_argument('--organization',required=True)
    commands=parser.add_subparsers(dest='action',required=True);create=commands.add_parser('create');create.add_argument('--customer',required=True);create.add_argument('--network',required=True,choices=['solana-mainnet','base-mainnet']);create.add_argument('--binding',required=True);create.add_argument('--idempotency',required=True)
    for name in ['inspect','reconcile']:commands.add_parser(name).add_argument('--wallet',required=True)
    args=parser.parse_args();key=Path(os.environ['AZUMS_API_KEY_FILE']).read_text().strip();client=WalletClient(args.base,args.organization,key)
    result=client.create(args.customer,args.network,args.binding,args.idempotency) if args.action=='create' else getattr(client,args.action)(args.wallet)
    print(json.dumps(result,indent=2))
if __name__=='__main__':main()
