import test from 'node:test';
import assert from 'node:assert/strict';
import { webcrypto } from 'node:crypto';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import * as handoff from './native_device.mjs';
Object.defineProperty(globalThis,'crypto',{value:webcrypto,configurable:true});
const now=1795500000;
const publicKey='046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5';
const clone=v=>JSON.parse(JSON.stringify(v));
async function fixture(epoch=now){
  const credential=handoff.b64(new Uint8Array(32).fill(7));
  const enrollment='11111111-1111-4111-8111-111111111111';
  const body=handoff.canonical({type:'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',organizationId:handoff.PARENT,timestampMs:String(epoch*1000),parameters:await handoff.expectedParameters(enrollment,publicKey)});
  const scope={scope_id:'22222222-2222-4222-8222-222222222222',enrollment_id:enrollment,body,browser_public_key:publicKey,root_credential_sha256:await handoff.sha(credential),issued_epoch:epoch,expires_epoch:epoch+900,request_sha256:await handoff.sha(body),new_provider_permission:false,financial_authority:false};
  const pair=await crypto.subtle.generateKey({name:'RSA-OAEP',modulusLength:2048,publicExponent:new Uint8Array([1,0,1]),hash:'SHA-256'},true,['encrypt','decrypt']);
  const jwk=await crypto.subtle.exportKey('jwk',pair.publicKey);
  const config={version:1,purpose:handoff.PURPOSE,scope,nonce:'a'.repeat(32),root_credential_ids:[credential],envelope_public_jwk:jwk,envelope_public_key_sha256:await handoff.sha(handoff.canonical(jwk))};
  const auth=new Uint8Array(37);auth.set(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode('turnkey.com'))));auth[32]=5;
  const stamp={credentialId:credential,authenticatorData:handoff.b64(auth),clientDataJson:handoff.b64(new TextEncoder().encode(JSON.stringify({type:'webauthn.get',origin:handoff.ORIGIN,challenge:handoff.b64(new TextEncoder().encode(scope.request_sha256)),crossOrigin:false}))),signature:handoff.b64(new Uint8Array(64).fill(1))};
  return {config,pair,stamp};
}
test('exact browser API-key sole root and two derivations match Rust export shape',async()=>{
  const {config}=await fixture();const result=await handoff.validateRequest(config.scope,now);
  assert.equal(result.provider_parent,handoff.PARENT);assert.equal(result.provider_root,handoff.ROOT);assert.equal(result.authorizes_funds,false);
  const params=JSON.parse(config.scope.body).parameters;
  assert.equal(params.rootUsers[0].apiKeys[0].publicKey,'036b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296');
  assert.equal(params.rootUsers[0].authenticators.length,0);assert.equal(params.wallet.accounts.length,2);
});
test('parent, type, root alternatives, recovery, key, curve and derivation substitutions fail closed',async()=>{
  const {config}=await fixture();
  for(const mutate of [
    b=>b.organizationId=config.scope.enrollment_id,
    b=>b.type='ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2',
    b=>b.parameters.rootQuorumThreshold=2,
    b=>b.parameters.rootUsers[0].authenticators.push({}),
    b=>b.parameters.rootUsers.push(clone(b.parameters.rootUsers[0])),
    b=>b.parameters.rootUsers[0].apiKeys[0].publicKey='02'+'f'.repeat(64),
    b=>b.parameters.rootUsers[0].apiKeys[0].curveType='API_KEY_CURVE_SECP256K1',
    b=>b.parameters.disableEmailRecovery=false,
    b=>b.parameters.wallet.accounts[0].path='m/0',
    b=>b.parameters.wallet.accounts.reverse(),
    b=>b.parameters.wallet.accounts.push(clone(b.parameters.wallet.accounts[0])),
  ]){
    const scope=clone(config.scope),body=JSON.parse(scope.body);mutate(body);scope.body=handoff.canonical(body);scope.request_sha256=await handoff.sha(scope.body);
    await assert.rejects(handoff.validateRequest(scope,now));
  }
});
test('changed public key, enrollment, body digest, duplicate JSON keys and authority fields are rejected',async()=>{
  const {config}=await fixture();
  for(const mutate of [s=>s.browser_public_key='04'+'0'.repeat(128),s=>s.enrollment_id=s.scope_id,s=>s.request_sha256='0'.repeat(64),s=>s.new_provider_permission=true,s=>s.financial_authority=true,s=>s.extra=true]){
    const scope=clone(config.scope);mutate(scope);await assert.rejects(handoff.validateRequest(scope,now));
  }
  const scope=clone(config.scope);scope.body=scope.body.replace('{','{"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8",');scope.request_sha256=await handoff.sha(scope.body);await assert.rejects(handoff.validateRequest(scope,now));
});
test('expiry and the 15-minute ceiling cannot be extended by local or changed scope time',async()=>{
  const {config}=await fixture();await assert.rejects(handoff.validateRequest(config.scope,now-1));await assert.rejects(handoff.validateRequest(config.scope,now+840));
  const scope=clone(config.scope);scope.expires_epoch=now+901;await assert.rejects(handoff.validateRequest(scope,now));
});
test('native options use the exact UTF8 SHA256 hex challenge and one pinned root credential',async()=>{
  const {config}=await fixture();const options=await handoff.nativeOptions(config,now);
  assert.equal(new TextDecoder().decode(options.challenge),config.scope.request_sha256);assert.equal(options.challenge.byteLength,64);assert.equal(options.rpId,'turnkey.com');assert.equal(options.userVerification,'required');assert.equal(options.allowCredentials.length,1);
  const changed=clone(config);changed.root_credential_ids=[handoff.b64(new Uint8Array(32).fill(8))];await assert.rejects(handoff.nativeOptions(changed,now));
});
test('origin, challenge, RP and user verification substitutions reject native context',async()=>{
  const {config,stamp}=await fixture();
  for(const change of [v=>v.origin='https://api.turnkey.com',v=>v.challenge=handoff.b64(new Uint8Array(32)),v=>v.crossOrigin=true,v=>v.topOrigin='https://other.invalid']){
    const bad=clone(stamp),client=JSON.parse(new TextDecoder().decode(handoff.unb64(bad.clientDataJson,4096)));change(client);bad.clientDataJson=handoff.b64(new TextEncoder().encode(JSON.stringify(client)));await assert.rejects(handoff.validateStamp(config.scope,bad));
  }
  for(const index of [0,32]){const bad=clone(stamp),auth=handoff.unb64(bad.authenticatorData,2048);auth[index]=0;bad.authenticatorData=handoff.b64(auth);await assert.rejects(handoff.validateStamp(config.scope,bad));}
});
test('WebCrypto envelope decrypts only with exact scope AAD; ciphertext and key substitutions fail',async()=>{
  const {config,pair,stamp}=await fixture();const encrypted=await handoff.encryptEnvelope(config,{body:config.scope.body,stamp},now);
  const raw=await crypto.subtle.decrypt({name:'RSA-OAEP'},pair.privateKey,handoff.unb64(encrypted.wrapped_key,256));
  const aes=await crypto.subtle.importKey('raw',raw,{name:'AES-GCM'},false,['decrypt']);
  const decrypt=(data,aad)=>crypto.subtle.decrypt({name:'AES-GCM',iv:handoff.unb64(encrypted.iv,12),additionalData:aad,tagLength:128},aes,data);
  const plaintext=await decrypt(handoff.unb64(encrypted.ciphertext,45000),handoff.aad(config));assert.deepEqual(JSON.parse(new TextDecoder().decode(plaintext)),{body:config.scope.body,stamp});
  const data=handoff.unb64(encrypted.ciphertext,45000);data[0]^=1;await assert.rejects(decrypt(data,handoff.aad(config)));
  const changed=clone(config);changed.nonce='b'.repeat(32);await assert.rejects(decrypt(handoff.unb64(encrypted.ciphertext,45000),handoff.aad(changed)));
  const other=(await fixture()).pair;await assert.rejects(crypto.subtle.decrypt({name:'RSA-OAEP'},other.privateKey,handoff.unb64(encrypted.wrapped_key,256)));
});
test('unarmed card and synthetic clicks cannot invoke a native credential request',async()=>{
  const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../../../..');const require=createRequire(path.join(root,'apps/web/package.json'));const {JSDOM}=require('jsdom');
  const dom=new JSDOM('<!doctype html><body></body>',{url:handoff.ORIGIN});Object.defineProperty(dom.window,'isSecureContext',{value:true});
  const saved={};for(const name of ['window','document','location','navigator','sessionStorage','setInterval','clearInterval'])saved[name]=Object.getOwnPropertyDescriptor(globalThis,name);
  let requested=0;Object.defineProperty(dom.window.navigator,'userActivation',{value:{isActive:true}});Object.defineProperty(dom.window.navigator,'credentials',{value:{get:()=>{requested++;throw Error('Synthetic click must never open a native prompt');}}});
  for(const [name,value] of Object.entries({window:dom.window,document:dom.window.document,location:dom.window.location,navigator:dom.window.navigator,sessionStorage:dom.window.sessionStorage,setInterval:()=>1,clearInterval:()=>{}}))Object.defineProperty(globalThis,name,{value,writable:true,configurable:true});
  try{
    const {config}=await fixture(Math.floor(Date.now()/1000));const state=await handoff.installUnarmedCard(config);assert.equal(state.phase,'unarmed');const button=document.querySelector('button');assert.equal(button.disabled,true);button.click();assert.equal(requested,0);
    await window.azumsBrowserNativeController.arm();assert.equal(button.disabled,false);button.click();await new Promise(resolve=>setTimeout(resolve,10));assert.equal(requested,0);await assert.rejects(window.azumsBrowserNativeController.arm());
  }finally{for(const [name,value]of Object.entries(saved)){if(value)Object.defineProperty(globalThis,name,value);else delete globalThis[name];}dom.window.close();}
});
