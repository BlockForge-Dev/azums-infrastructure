import {test} from 'node:test';
import assert from 'node:assert/strict';
import {installDetachedWhoami} from './detached_whoami.mjs';
const fixtureKeys=await crypto.subtle.generateKey({name:'RSA-OAEP',modulusLength:2048,publicExponent:new Uint8Array([1,0,1]),hash:'SHA-256'},true,['encrypt','decrypt']);
const publicKey=await crypto.subtle.exportKey('jwk',fixtureKeys.publicKey);
const credentialId='YQ'.repeat(16);
function review(){return {parent:'60d45888-5f74-48f4-bfcf-104c6ff09050',credentials:[credentialId],nonce:'a'.repeat(32),public_key:publicKey,issued_epoch:Math.floor(Date.now()/1000)-1,expires_epoch:Math.floor(Date.now()/1000)+299}}
function setup(){
 const elements=new Map(),storage=new Map();let prompts=0,network=0,change={};
 globalThis.location={origin:'https://app.turnkey.com'};globalThis.window=globalThis;globalThis.top=globalThis;globalThis.isSecureContext=true;
 globalThis.sessionStorage={getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v)};
 globalThis.document={getElementById:k=>elements.get(k),createElement:()=>({style:{},setAttribute(){},addEventListener(name,fn){this.listeners??={};this.listeners[name]=fn},append(...children){for(const c of children){if(c.id)elements.set(c.id,c);this.children??=[];this.children.push(c)}}}),body:{prepend:e=>elements.set(e.id,e)}};
 globalThis.fetch=()=>{network++;throw Error('No browser request is permitted')};
 Object.defineProperty(globalThis,'navigator',{configurable:true,value:{credentials:{get:async({publicKey})=>{
  prompts++;if(change.cancel)throw Error('isolated cancelled');
  const auth=new Uint8Array(37);auth.set(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode('turnkey.com'))));auth[32]=change.noUv?1:5;
  const data={type:'webauthn.get',origin:'https://app.turnkey.com',challenge:Buffer.from(publicKey.challenge).toString('base64url'),...change.client};
  return {id:change.credential??credentialId,response:{authenticatorData:auth,clientDataJSON:new TextEncoder().encode(JSON.stringify(data)),signature:new TextEncoder().encode('isolated-simulated-signature')}};
 }}}});
 return {elements,prompts:()=>prompts,network:()=>network,change:v=>{change=v},button:()=>elements.get('azums-detached-whoami').children[3],result:()=>elements.get('azums-detached-whoami-result').textContent,capsule:()=>elements.get('azums-detached-whoami-capsule')?.value};
}
test('installation neither contacts network nor opens an authenticator',async()=>{const x=setup();await installDetachedWhoami(review());assert.equal(x.prompts(),0);assert.equal(x.network(),0)});
test('real local crypto roundtrip of simulated assertion is encrypted before DOM output',async()=>{
 const x=setup(),r=review();await installDetachedWhoami(r);await x.button().onclick();assert.equal(x.network(),0);assert.equal(x.prompts(),1);
 assert.match(x.result(),/ENCRYPTED_READ_ONLY_APPROVAL_READY/);const c=JSON.parse(x.capsule());
 assert(!x.capsule().includes(credentialId));assert(!x.capsule().includes('clientDataJson'));
 const aes=await crypto.subtle.decrypt('RSA-OAEP',fixtureKeys.privateKey,Buffer.from(c.key,'base64url'));
 const key=await crypto.subtle.importKey('raw',aes,'AES-GCM',false,['decrypt']);
 const raw=await crypto.subtle.decrypt({name:'AES-GCM',iv:Buffer.from(c.iv,'base64url'),additionalData:new TextEncoder().encode('AZUMS-READ-ONLY-WHOAMI:'+r.nonce)},key,Buffer.from(c.data,'base64url'));
 const value=JSON.parse(new TextDecoder().decode(raw));assert.deepEqual(JSON.parse(value.body),{organizationId:r.parent});assert.equal(value.stamp.credentialId,credentialId);
});
test('wrong origin or iframe is rejected before creating a card or prompt',async()=>{for(const kind of ['origin','frame']){const x=setup();if(kind==='origin')location.origin='https://api.turnkey.com';else globalThis.top={};await assert.rejects(installDetachedWhoami(review()));assert.equal(x.prompts(),0);assert.equal(x.network(),0)}});
test('expired future and overlong scopes do not open a prompt',async()=>{for(const changes of [{expires_epoch:0},{issued_epoch:Math.floor(Date.now()/1000)+10},{expires_epoch:Math.floor(Date.now()/1000)+301}]){const x=setup();await assert.rejects(installDetachedWhoami({...review(),...changes}));assert.equal(x.prompts(),0)}});
test('wrong parent credential count or supplied private key is rejected',async()=>{for(const changes of [{parent:'other'},{credentials:[]},{public_key:{...publicKey,d:'private-material'}}]){const x=setup();await assert.rejects(installDetachedWhoami({...review(),...changes}));assert.equal(x.prompts(),0)}});
test('cancelled device never exports a capsule or retries',async()=>{const x=setup();x.change({cancel:true});await installDetachedWhoami(review());await x.button().onclick();await x.button().onclick();assert.equal(x.prompts(),1);assert.equal(x.capsule(),undefined);assert.equal(x.network(),0)});
test('wrong credential UV origin challenge or top origin exports nothing',async()=>{for(const changes of [{credential:'other'},{noUv:true},{client:{origin:'https://api.turnkey.com'}},{client:{challenge:'wrong'}},{client:{crossOrigin:true}},{client:{topOrigin:'https://other.invalid'}}]){const x=setup();x.change(changes);await installDetachedWhoami(review());await x.button().onclick();assert.equal(x.capsule(),undefined);assert.equal(x.network(),0)}});
test('a prepared nonce or card cannot be installed again',async()=>{const x=setup(),r=review();await installDetachedWhoami(r);await assert.rejects(installDetachedWhoami(r));assert.equal(x.network(),0)});
test('tampering with ciphertext or AAD is detected by actual AES-GCM',async()=>{const x=setup(),r=review();await installDetachedWhoami(r);await x.button().onclick();const c=JSON.parse(x.capsule()),aes=await crypto.subtle.decrypt('RSA-OAEP',fixtureKeys.privateKey,Buffer.from(c.key,'base64url'));const key=await crypto.subtle.importKey('raw',aes,'AES-GCM',false,['decrypt']);await assert.rejects(crypto.subtle.decrypt({name:'AES-GCM',iv:Buffer.from(c.iv,'base64url'),additionalData:new TextEncoder().encode('different-scope')},key,Buffer.from(c.data,'base64url')))});
test('double click produces only one native approval',async()=>{const x=setup();await installDetachedWhoami(review());await Promise.all([x.button().onclick(),x.button().onclick()]);assert.equal(x.prompts(),1);assert.equal(x.network(),0)});
test('prepared card cannot prompt before a separately bound fresh activation',async()=>{const x=setup(),r={...review(),activation_pending:true};delete r.issued_epoch;delete r.expires_epoch;await installDetachedWhoami(r);assert(x.button().disabled);await x.button().onclick();assert.equal(x.prompts(),0);const arm=x.elements.get('azums-detached-whoami').listeners['azums-arm-detached-whoami'];arm({detail:{...review(),nonce:'b'.repeat(32),founder_decision_sha256:'c'.repeat(64)}});assert(x.button().disabled);arm({detail:{...review(),founder_decision_sha256:'c'.repeat(64)}});assert(!x.button().disabled);await x.button().onclick();assert.equal(x.prompts(),1);assert.equal(x.network(),0)});
test('an armed or consumed card cannot renew its expiry',async()=>{const x=setup();await installDetachedWhoami({...review(),activation_pending:true});const arm=x.elements.get('azums-detached-whoami').listeners['azums-arm-detached-whoami'];arm({detail:{...review(),founder_decision_sha256:'c'.repeat(64)}});await x.button().onclick();assert(x.button().disabled);arm({detail:{...review(),founder_decision_sha256:'c'.repeat(64)}});assert(x.button().disabled);assert.equal(x.prompts(),1)});
