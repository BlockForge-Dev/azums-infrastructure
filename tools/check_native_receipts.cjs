// Uses only Rust output from a disposable database, never live provider records.
const {readFileSync}=require('node:fs');
const {createPrivateKey,createPublicKey}=require('node:crypto');
const assert=require('node:assert/strict');
const {verifyNativeReceipt}=require('./verify_native_receipt.cjs');
const key=createPrivateKey({key:Buffer.concat([Buffer.from('302e020100300506032b657004220420','hex'),Buffer.alloc(32,91)]),format:'der',type:'pkcs8'});
const trust=createPublicKey(key).export({format:'der',type:'spki'}).subarray(-32).toString('hex');
const cases=JSON.parse(readFileSync(process.argv[2],'utf8'));assert(cases.length>=2);
for(const c of cases){
  assert.equal(c.trusted_issuer_key,trust);
  const expected={trustedIssuerKey:trust,organizationId:c.expected_organization_id,sourceKind:c.expected_source_kind,sourceId:c.expected_source_id,environment:'staging'};
  const signed=c.response.receipt;
  assert.equal(verifyNativeReceipt(signed,expected).status,'PASS');
  for(const [k,v]of Object.entries({trustedIssuerKey:'00'.repeat(32),organizationId:'00000000-0000-4000-8000-000000000000',sourceId:'00000000-0000-4000-8000-000000000000',sourceKind:'other',environment:'production'}))assert.throws(()=>verifyNativeReceipt(signed,{...expected,[k]:v}));
  for(const mutate of [s=>{s.signature='00'.repeat(64);},s=>{s.document.facts.observed_raw='1';},s=>{s.document.independent_finality_certified=true;},s=>{s.document.business_assertions[0].statement='Changed';},s=>{s.document_bytes+=' ';},s=>{s.issuer_public_key='00'.repeat(32);}]){const changed=structuredClone(signed);mutate(changed);assert.throws(()=>verifyNativeReceipt(changed,expected));}
}
console.log(JSON.stringify({status:'PASS',scope:'INDEPENDENT_NODE_VERIFIER_OF_ISOLATED_RUST_RECEIPTS',receipts:cases.length,real_provider_acceptance:false}));
