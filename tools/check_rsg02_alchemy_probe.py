"""No-network tests for the prepared two-call provider probe."""
import builtins
import hashlib
import io
import json
from pathlib import Path
import types

import rsg02_alchemy_identity_probe as probe


def scenario(failure=None):
    key='SYNTHETIC_PRIVATE_RPC_VALUE_'+'z'*32
    calls=[]
    config={'application':'Azums Staging','api_key':key,'networks':['solana_devnet','base_sepolia']}
    container={'Config':{'Labels':{'com.docker.compose.project':'azums-staging'},'Env':['AZUMS_ENV=staging','AZUMS_ALCHEMY_SETTINGS_FILE=/run/secrets/alchemy_staging']},'Mounts':[{'Destination':'/run/secrets/alchemy_staging','Type':'bind','RW':False,'Source':'/private/synthetic'}]}
    class Connection:
        def __init__(self,host,**kwargs):
            assert host in ('solana-devnet.g.alchemy.com','base-sepolia.g.alchemy.com') and kwargs['timeout']==10
            self.host=host
        def request(self,method,path,body,headers):
            assert method=='POST' and path=='/v2/'+key
            request=json.loads(body)
            assert request['params']==[] and request['method'] in ('getGenesisHash','eth_chainId')
            self.method=request['method'];calls.append(self.method)
        def getresponse(self):
            value='EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG' if self.method=='getGenesisHash' else '0x14a34'
            if failure=='wrong_identity':value='wrong-network'
            raw=json.dumps({'jsonrpc':'2.0','id':1,'result':value}).encode()
            if failure=='oversized':raw=b'x'*65537
            return types.SimpleNamespace(status=200,read=lambda limit:raw[:limit])
        def close(self):pass
    fake={'http.client':types.SimpleNamespace(client=types.SimpleNamespace(HTTPSConnection=Connection)),'ssl':types.SimpleNamespace(create_default_context=lambda:object()),'subprocess':types.SimpleNamespace(check_output=lambda *a,**k:json.dumps([container]).encode())}
    def imported(name,*args,**kwargs):return fake[name] if name in fake else builtins.__import__(name,*args,**kwargs)
    output=[]
    scope={'__builtins__':{**vars(builtins),'__import__':imported,'open':lambda *a,**k:io.BytesIO(json.dumps(config).encode()),'print':output.append}}
    exec(compile(probe.REMOTE,'<isolated-probe>','exec'),scope)
    assert len(output)==1 and key not in output[0]
    result=json.loads(output[0])
    assert result['requests_attempted']==len(calls)<=2 and result['retries']==0
    if failure:
        assert result['status']=='FAILED_NO_RETRY' and len(calls)==1
    else:
        assert result['status']=='PASS_TWO_NETWORK_IDENTITIES_ONLY' and calls==['getGenesisHash','eth_chainId']
    return {'scenario':failure or 'two_correct_identities','status':'PASS','simulated_requests':len(calls),'actual_provider_requests':0,'secret_returned':False}


if __name__=='__main__':
    print(json.dumps({'status':'PASS_ISOLATED_PROBE_LIMITS_AND_REDACTION','operator_sha256':hashlib.sha256(Path(probe.__file__).read_bytes()).hexdigest(),'cases':[scenario(),scenario('wrong_identity'),scenario('oversized')]}))
