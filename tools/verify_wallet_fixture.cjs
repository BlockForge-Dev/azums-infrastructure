/* Verify public Rust/ring fixture receipts with Node/OpenSSL. No asset keys. */
const fs=require('node:fs'),crypto=require('node:crypto'),assert=require('node:assert/strict');
const input=JSON.parse(fs.readFileSync(0,'utf8')),receipt=input.receipt,r=receipt.request;
const names=['protocol','environment','organization_id','wallet_id','customer_reference','binding_id','binding_revision','network_id','customer_public_key','fixture_scenario'];
assert.deepEqual(Object.keys(r).sort(),names.slice().sort());assert.equal(r.protocol,'azums-fixture-wallet-v1');assert.ok(['local','sandbox'].includes(r.environment));
const request=Object.fromEntries(names.map(k=>[k,r[k]]));assert.equal(receipt.provider_wallet_reference,'fixture_provisioned_'+r.wallet_id.replaceAll('-',''));
assert.match(input.provider_public_key,/^[0-9a-f]{64}$/);assert.match(receipt.provider_signature,/^[0-9a-f]{128}$/);
const key=crypto.createPublicKey({format:'der',type:'spki',key:Buffer.concat([Buffer.from('302a300506032b6570032100','hex'),Buffer.from(input.provider_public_key,'hex')])});
const message=Buffer.from('AZUMS-FIXTURE-ONLY|azums-fixture-signer-v1|wallet-provisioned-v1|'+JSON.stringify({request,provider_wallet_reference:receipt.provider_wallet_reference}));
assert.ok(crypto.verify(null,message,key,Buffer.from(receipt.provider_signature,'hex')),'invalid fixture wallet signature');
console.log('PASS public wallet fixture receipt verified by Node/OpenSSL; no custody or on-chain ownership claim.');
