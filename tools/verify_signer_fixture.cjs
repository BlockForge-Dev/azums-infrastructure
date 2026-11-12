/* Independent OpenSSL/Node verification of the Rust fixture approval codec. */
const crypto=require('node:crypto'),assert=require('node:assert/strict'),fs=require('node:fs');
const {receipt:r,provider_public_key:provider}=JSON.parse(fs.readFileSync(0,'utf8'));
const a=r.proof.approval;
const approval=Object.fromEntries(['protocol','environment','organization_id','binding_id','operation_id','nonce','expires_at','profile','network_id','wallet_reference','customer_public_key','kind'].map(k=>[k,a[k]]));
approval.intent=a.intent===null?null:Object.fromEntries(['asset_id','asset_version','token_identifier','recipient','amount_raw','policy_reference'].map(k=>[k,a.intent[k]]));
const proof={approval,customer_signature:r.proof.customer_signature};
const message=(kind,value)=>Buffer.from('AZUMS-FIXTURE-ONLY|azums-fixture-signer-v1|'+kind+'|'+JSON.stringify(value));
const key=hex=>crypto.createPublicKey({key:Buffer.from('302a300506032b6570032100'+hex,'hex'),format:'der',type:'spki'});
assert.equal(r.approval_digest,crypto.createHash('sha256').update(message('approval',approval)).digest('hex'));
assert.ok(crypto.verify(null,message('approval',approval),key(approval.customer_public_key),Buffer.from(proof.customer_signature,'hex')),'customer protocol proof invalid');
assert.ok(crypto.verify(null,message('receipt',[proof,r.approval_digest,r.outcome]),key(provider),Buffer.from(r.provider_signature,'hex')),'provider protocol proof invalid');
process.stdout.write(JSON.stringify({status:'PASS',verifier:'Node crypto / OpenSSL',customer_asset_signature:false})+'\n');
