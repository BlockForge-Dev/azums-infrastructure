import {test} from 'node:test';
import assert from 'node:assert/strict';
import {installTransportProof} from './turnkey_transport_proof.mjs';
const parent='60d45888-5f74-48f4-bfcf-104c6ff09050',root='97c7d707-69c2-4a17-9bca-0e9b5cf67f2e';
const review={parent,root,credentials:['YQ'.repeat(16)],nonce:'a'.repeat(32)};
function setup(status=401){
 const elements=new Map(),storage=new Map();let calls=0,prompts=0,credentialHandler=async()=>{throw new Error('isolated device unavailable')},identity={organizationId:parent,userId:root};
 globalThis.location={origin:'https://api.turnkey.com'};
 globalThis.window=globalThis;globalThis.top=globalThis;globalThis.isSecureContext=true;
 globalThis.sessionStorage={getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v)};
 globalThis.document={getElementById:k=>elements.get(k),createElement:()=>({style:{},append(...children){for(const c of children){if(c.id)elements.set(c.id,c);this.children??=[];this.children.push(c)}}}),body:{prepend:e=>elements.set(e.id,e)}};
 Object.defineProperty(globalThis,'navigator',{configurable:true,value:{credentials:{get:async request=>{prompts++;return credentialHandler(request)}}}});
 globalThis.fetch=async(url,options)=>{calls++;assert.equal(url,'/public/v1/query/whoami');assert.equal(options.mode,'same-origin');assert.equal(options.credentials,'omit');assert.deepEqual(JSON.parse(options.body),{organizationId:parent});if(calls===1)return {status};assert(options.headers['X-Stamp-Webauthn']);return {status:200,ok:true,text:async()=>JSON.stringify(identity),headers:{get:()=>new Date().toUTCString()}};};
 return {elements,storage,calls:()=>calls,prompts:()=>prompts,credential:fn=>{credentialHandler=fn},identity:value=>{identity=value},button:()=>elements.get('azums-read-only-transport-proof').children.at(-1),result:()=>elements.get('azums-read-only-transport-result').textContent};
}
async function simulatedCredential({publicKey},overrides={}) {
 const auth=new Uint8Array(37);auth.set(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode('turnkey.com'))));auth[32]=5;
 const challenge=Buffer.from(publicKey.challenge).toString('base64url');
 const client={type:'webauthn.get',origin:'https://api.turnkey.com',challenge,...overrides};
 return {id:review.credentials[0],response:{authenticatorData:auth,clientDataJSON:new TextEncoder().encode(JSON.stringify(client)),signature:new Uint8Array([1,2])}};
}
test('network preflight does not invoke any device or create endpoint',async()=>{const x=setup();await installTransportProof(review);assert.equal(x.calls(),1);assert.equal(x.prompts(),0);assert.match(x.result(),/AWAITING_USER_DEVICE/)});
test('wrong origin and iframe rejected before network or device',async()=>{for(const kind of ['origin','frame']){const x=setup();if(kind==='origin')location.origin='https://app.turnkey.com';else globalThis.top={};await assert.rejects(installTransportProof(review));assert.equal(x.calls(),0);assert.equal(x.prompts(),0)}});
test('unverified or failed network never opens a prompt',async()=>{const x=setup(200);await installTransportProof(review);assert(x.button().disabled);assert.equal(x.prompts(),0);assert.match(x.result(),/UNSTAMPED_PREFLIGHT_NOT_ACCEPTED/)});
test('browser security failure stops before native prompt',async()=>{const x=setup();globalThis.fetch=async()=>{throw new Error('CSP simulation')};await installTransportProof(review);assert(x.button().disabled);assert.equal(x.prompts(),0);assert.match(x.result(),/NETWORK_PREFLIGHT_BLOCKED/)});
test('one prompt only and no retry after device cancellation',async()=>{const x=setup();await installTransportProof(review);await x.button().onclick();await x.button().onclick();assert.equal(x.prompts(),1);assert.equal(x.calls(),1);assert.match(x.result(),/NATIVE_DEVICE_UNAVAILABLE/)});
test('existing proof cannot be reopened or reset',async()=>{const x=setup();await installTransportProof(review);await assert.rejects(installTransportProof(review));assert.equal(x.calls(),1)});
test('changed parent or malformed credentials cannot use root passkey',async()=>{for(const v of [{...review,parent:'other'},{...review,credentials:[]},{...review,credentials:['not base64?']},{...review,nonce:'other'}]){const x=setup();await assert.rejects(installTransportProof(v));assert.equal(x.calls(),0)}});
test('simulated successful identity needs both network and native context',async()=>{const x=setup();x.credential(simulatedCredential);await installTransportProof(review);await x.button().onclick();assert.equal(x.calls(),2);assert.equal(x.prompts(),1);assert.match(x.result(),/PASS_REAL_NATIVE_READ_ONLY_TRANSPORT/);assert.match(x.result(),/"wallet_creation": false/)});
test('wrong origin challenge or cross-origin context cannot be sent',async()=>{for(const change of [{origin:'https://app.turnkey.com'},{challenge:'other'},{crossOrigin:true},{type:'webauthn.create'}]){const x=setup();x.credential(request=>simulatedCredential(request,change));await installTransportProof(review);await x.button().onclick();assert.equal(x.calls(),1);assert.doesNotMatch(x.result(),/PASS_REAL_NATIVE/);assert.match(x.result(),/CONTEXT_REJECTED/)}});
test('different provider identity cannot pass',async()=>{const x=setup();x.credential(simulatedCredential);x.identity({organizationId:parent,userId:'different'});await installTransportProof(review);await x.button().onclick();assert.equal(x.calls(),2);assert.doesNotMatch(x.result(),/PASS_REAL_NATIVE/)});
