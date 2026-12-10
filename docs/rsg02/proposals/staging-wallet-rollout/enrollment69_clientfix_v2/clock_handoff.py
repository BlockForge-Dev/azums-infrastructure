"""Fresh browser proof across distinct clocks, conservative server lower bound."""
import copy,re

def bind_proof(proof,*,nonce,issued_epoch,issued_monotonic,now_monotonic):
    if (not isinstance(nonce,str) or re.fullmatch('[a-f0-9]{64}',nonce) is None
        or proof.get('nonce')!=nonce or proof.get('candidate_id')!='17ef648e-f797-4556-b96f-25e988862b78'
        or type(issued_epoch) is not int or not 0<=now_monotonic-issued_monotonic<=5):
        raise ValueError('fresh single-use server challenge required')
    local=proof.get('local_verified_epoch')
    if type(local) is not int:raise ValueError('local clock proof required')
    out={}
    for key,ttl in [('browser',10),('foreground',5)]:
        value=copy.deepcopy(proof.get(key,{}));stamp=value.get('observed_epoch')
        if type(stamp) is not int or not 0<=local-stamp<=ttl:
            raise ValueError('local observation is stale or from the future')
        value['local_observed_epoch']=stamp
        # Capture occurs after the nonce: issuance is an earlier, conservative bound.
        value['observed_epoch']=issued_epoch
        value['time_basis']='server_nonce_issued_before_capture'
        out[key]=value
    return out
