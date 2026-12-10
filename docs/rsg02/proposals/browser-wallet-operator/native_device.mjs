// Local encrypted handoff only. This module has no fetch, provider or browser-automation API.
export const PARENT = '60d45888-5f74-48f4-bfcf-104c6ff09050';
export const ROOT = '97c7d707-69c2-4a17-9bca-0e9b5cf67f2e';
export const ORIGIN = 'https://app.turnkey.com';
export const PURPOSE = 'AZUMS_BROWSER_ONEOFF_NATIVE_CAPSULE_V1';
const encoder = new TextEncoder();
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const HASH = /^[0-9a-f]{64}$/;
const PUBLIC = /^04[0-9a-f]{128}$/;
const scopeKeys = ['scope_id','enrollment_id','body','root_credential_sha256','browser_public_key','issued_epoch','expires_epoch','request_sha256','new_provider_permission','financial_authority'];
function require(ok, message) { if (!ok) throw new Error(message); }
function exact(value, names) {
  require(value && typeof value === 'object' && !Array.isArray(value), 'Expected exact object');
  require(Object.keys(value).length === names.length && Object.keys(value).every(k => names.includes(k)), 'Unexpected fields');
}
export function canonical(value) {
  if (Array.isArray(value)) return '['+value.map(canonical).join(',')+']';
  if (value && typeof value === 'object') return '{'+Object.keys(value).sort().map(k=>JSON.stringify(k)+':'+canonical(value[k])).join(',')+'}';
  return JSON.stringify(value);
}
export function b64(bytes) {
  return btoa(String.fromCharCode(...new Uint8Array(bytes))).replaceAll('+','-').replaceAll('/','_').replaceAll('=','');
}
export function unb64(text, limit) {
  require(typeof text === 'string' && text.length <= limit*2 && /^[A-Za-z0-9_-]+$/.test(text), 'Invalid bounded encoding');
  const raw = Uint8Array.from(atob(text.replaceAll('-','+').replaceAll('_','/')+'='.repeat((4-text.length%4)%4)), c=>c.charCodeAt(0));
  require(raw.length > 0 && raw.length <= limit && b64(raw) === text, 'Noncanonical or oversized encoding');
  return raw;
}
export async function sha(text) {
  const raw = await crypto.subtle.digest('SHA-256',typeof text === 'string' ? encoder.encode(text) : text);
  return Array.from(new Uint8Array(raw), b=>b.toString(16).padStart(2,'0')).join('');
}
function time(scope, epoch) {
  require(Number.isSafeInteger(epoch) && Number.isSafeInteger(scope.issued_epoch) && Number.isSafeInteger(scope.expires_epoch), 'Exact scope time required');
  require(scope.issued_epoch > 0 && scope.issued_epoch <= epoch && epoch < scope.expires_epoch-60 && scope.expires_epoch-scope.issued_epoch > 60 && scope.expires_epoch-scope.issued_epoch <= 900, 'Scope expired, future or exceeds fifteen minutes');
}
async function customerPublic(publicKey) {
  require(typeof publicKey === 'string' && PUBLIC.test(publicKey), 'Canonical customer P256 public key required');
  const raw = Uint8Array.from(publicKey.match(/../g), h=>parseInt(h,16));
  // Use the standard curve implementation; no home-grown elliptic-curve checks.
  await crypto.subtle.importKey('raw',raw,{name:'ECDSA',namedCurve:'P-256'},false,['verify']);
  return (raw[64]&1 ? '03' : '02')+publicKey.slice(2,66);
}
export async function expectedParameters(enrollment, publicKey) {
  require(typeof enrollment === 'string' && UUID.test(enrollment) && enrollment !== '00000000-0000-0000-0000-000000000000', 'Exact enrollment UUID required');
  return {
    subOrganizationName:'Azums browser '+enrollment, rootQuorumThreshold:1,
    rootUsers:[{userName:'Customer wallet owner',apiKeys:[{apiKeyName:'Customer browser key',publicKey:await customerPublic(publicKey),curveType:'API_KEY_CURVE_P256'}],authenticators:[],oauthProviders:[]}],
    disableEmailRecovery:true,disableEmailAuth:true,disableSmsAuth:true,disableOtpEmailAuth:true,
    wallet:{walletName:'Customer wallets',accounts:[
      {curve:'CURVE_ED25519',pathFormat:'PATH_FORMAT_BIP32',path:"m/44'/501'/0'/0'",addressFormat:'ADDRESS_FORMAT_SOLANA'},
      {curve:'CURVE_SECP256K1',pathFormat:'PATH_FORMAT_BIP32',path:"m/44'/60'/0'/0/0",addressFormat:'ADDRESS_FORMAT_ETHEREUM'},
    ]},
  };
}
export async function validateRequest(scope, epoch=Math.floor(Date.now()/1000)) {
  exact(scope,scopeKeys);time(scope,epoch);
  require(UUID.test(scope.scope_id) && scope.scope_id !== scope.enrollment_id && scope.scope_id !== '00000000-0000-0000-0000-000000000000', 'Separate exact scope UUID required');
  require(HASH.test(scope.request_sha256) && HASH.test(scope.root_credential_sha256) && scope.new_provider_permission === false && scope.financial_authority === false, 'No reusable or financial authority permitted');
  require(typeof scope.body === 'string' && encoder.encode(scope.body).length <= 32768 && await sha(scope.body) === scope.request_sha256, 'Original body digest differs');
  const original = JSON.parse(scope.body);
  const expected = {type:'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',organizationId:PARENT,timestampMs:String(scope.issued_epoch*1000),parameters:await expectedParameters(scope.enrollment_id,scope.browser_public_key)};
  // Rust exports a canonical ASCII Value. Requiring its exact form also rejects
  // duplicate JSON keys, extra fields and alternate interpretations.
  require(canonical(expected) === scope.body && canonical(original) === scope.body, 'Only the exact sole-customer-key creation is permitted');
  return {scope_id:scope.scope_id,enrollment_id:scope.enrollment_id,request_sha256:scope.request_sha256,
    customer_public_key_sha256:await sha(scope.browser_public_key),provider_parent:PARENT,provider_root:ROOT,
    effective_expiry_epoch:scope.expires_epoch-60,authorizes_funds:false,new_provider_permission:false};
}
async function publicEnvelope(jwk) {
  exact(jwk,['kty','n','e','alg','ext','key_ops']);
  require(jwk.kty === 'RSA' && jwk.e === 'AQAB' && jwk.alg === 'RSA-OAEP-256' && jwk.ext === true && canonical(jwk.key_ops) === '["encrypt"]', 'Exact public RSA-OAEP envelope key required');
  const n=unb64(jwk.n,256);require(n.length === 256 && (n[0]&128)!==0,'RSA2048 envelope key required');
  return crypto.subtle.importKey('jwk',jwk,{name:'RSA-OAEP',hash:'SHA-256'},false,['encrypt']);
}
export async function validateConfig(config, epoch=Math.floor(Date.now()/1000)) {
  exact(config,['version','purpose','scope','nonce','root_credential_ids','envelope_public_jwk','envelope_public_key_sha256']);
  require(config.version === 1 && config.purpose === PURPOSE && /^[0-9a-f]{32}$/.test(config.nonce), 'Exact encrypted handoff required');
  const summary=await validateRequest(config.scope,epoch);
  require(Array.isArray(config.root_credential_ids) && config.root_credential_ids.length === 1,'One pinned parent root credential required');
  const credential=config.root_credential_ids[0];unb64(credential,2048);
  require(await sha(credential) === config.scope.root_credential_sha256,'Parent native credential differs from reviewed pin');
  require(HASH.test(config.envelope_public_key_sha256) && await sha(canonical(config.envelope_public_jwk)) === config.envelope_public_key_sha256,'Envelope public key changed');
  await publicEnvelope(config.envelope_public_jwk);
  return summary;
}
export async function nativeOptions(config, epoch=Math.floor(Date.now()/1000)) {
  await validateConfig(config,epoch);
  return {rpId:'turnkey.com',challenge:encoder.encode(config.scope.request_sha256),userVerification:'required',
    allowCredentials:[{type:'public-key',id:unb64(config.root_credential_ids[0],2048)}],
    timeout:Math.max(1,Math.min(120000,(config.scope.expires_epoch-60-epoch)*1000))};
}
export async function validateStamp(scope, stamp) {
  exact(stamp,['credentialId','authenticatorData','clientDataJson','signature']);
  require(await sha(stamp.credentialId) === scope.root_credential_sha256,'Wrong parent root credential');
  unb64(stamp.credentialId,2048);
  const auth=unb64(stamp.authenticatorData,2048);
  require(auth.length>=37 && (auth[32]&5)===5 && await sha('turnkey.com')===Array.from(auth.slice(0,32),b=>b.toString(16).padStart(2,'0')).join(''),'Verified native RP context required');
  const client=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(unb64(stamp.clientDataJson,4096)));
  require(client.type==='webauthn.get' && client.origin===ORIGIN && client.challenge===b64(encoder.encode(scope.request_sha256)) && (client.crossOrigin===undefined || client.crossOrigin===false) && (client.topOrigin===undefined || client.topOrigin===ORIGIN),'Native origin and exact SHA256-hex challenge required');
  require(unb64(stamp.signature,1024).length>=8,'Native assertion signature required');
}
export function aad(config) {
  return encoder.encode(PURPOSE+':'+config.scope.scope_id+':'+config.nonce+':'+config.scope.request_sha256+':'+config.envelope_public_key_sha256);
}
export async function encryptEnvelope(config, envelope, epoch=Math.floor(Date.now()/1000)) {
  await validateConfig(config,epoch);exact(envelope,['body','stamp']);
  require(envelope.body===config.scope.body,'Exact original body required');
  await validateStamp(config.scope,envelope.stamp);
  const raw=crypto.getRandomValues(new Uint8Array(32)),iv=crypto.getRandomValues(new Uint8Array(12));
  const plain=encoder.encode(JSON.stringify(envelope));
  try {
    const aes=await crypto.subtle.importKey('raw',raw,{name:'AES-GCM'},false,['encrypt']);
    const wrapped=await crypto.subtle.encrypt({name:'RSA-OAEP'},await publicEnvelope(config.envelope_public_jwk),raw);
    const data=await crypto.subtle.encrypt({name:'AES-GCM',iv,additionalData:aad(config),tagLength:128},aes,plain);
    return {version:1,purpose:PURPOSE,scope_id:config.scope.scope_id,nonce:config.nonce,
      request_sha256:config.scope.request_sha256,envelope_public_key_sha256:config.envelope_public_key_sha256,
      wrapped_key:b64(wrapped),iv:b64(iv),ciphertext:b64(data)};
  } finally {raw.fill(0);plain.fill(0);}
}
function nativeOrigin() {
  require(location.origin===ORIGIN && window.top===window.self && window.isSecureContext,'Only the genuine top-level Turnkey origin is permitted');
}
export async function installUnarmedCard(input) {
  nativeOrigin();
  const config=JSON.parse(JSON.stringify(input));
  const summary=await validateConfig(config);
  require(!document.getElementById('azums-browser-native'),'An existing native card must not be replaced');
  const card=document.createElement('section');card.id='azums-browser-native';
  card.style.cssText='position:fixed;inset:24px;z-index:2147483647;overflow:auto;padding:28px;background:#08131c;color:#edf7f1;border:2px solid #139774;border-radius:16px;font:16px/1.5 system-ui';
  const title=document.createElement('h1');title.textContent='Approve one unfunded customer wallet workspace';
  const details=document.createElement('p');details.textContent='One customer browser-key root. Solana Devnet and Base Sepolia accounts. No reusable permission, signing authority or money movement. Customer wallet access uses their browser key; this prompt authorizes only the parent creation.';
  const identity=document.createElement('p');identity.textContent='Enrollment: '+summary.enrollment_id+'\nRequest: '+summary.request_sha256+'\nCustomer key fingerprint: '+summary.customer_public_key_sha256;
  identity.style.whiteSpace='pre-wrap';
  const deadline=document.createElement('p');deadline.textContent='Effective expiry: '+new Date(summary.effective_expiry_epoch*1000).toISOString();
  const state=document.createElement('p');state.id='azums-browser-native-status';state.textContent='Prepared and unarmed. No device prompt has started.';
  const button=document.createElement('button');button.textContent='Approve one unfunded customer workspace';button.disabled=true;
  button.style.cssText='padding:16px 22px;background:#139774;color:white;border:0;border-radius:9px;font:inherit;cursor:pointer';
  card.append(title,details,identity,deadline,state,button);document.body.prepend(card);
  let phase='unarmed',requested=false,armed=false,abort,armedOptions;
  const marker='azums-browser-native-once:'+config.scope.scope_id;
  const timer=setInterval(()=>{if(Date.now()>=summary.effective_expiry_epoch*1000){button.disabled=true;abort?.abort();if(phase!=='encrypted'){phase='expired';state.textContent='This approval window expired. No creation was submitted from this page.';}clearInterval(timer);}},500);
  button.onclick=async event=>{
    if(!event.isTrusted || !navigator.userActivation?.isActive || !armed || requested)return;
    requested=true;button.disabled=true;phase='checking';
    try {
      nativeOrigin();require(document.visibilityState==='visible' && document.hasFocus(),'Visible user-initiated Turnkey approval required');
      time(config.scope,Math.floor(Date.now()/1000));
      require(armedOptions,'Validated native options required before the click');
      require(!sessionStorage.getItem(marker),'This native request was already consumed');
      sessionStorage.setItem(marker,config.scope.request_sha256);
      require(sessionStorage.getItem(marker)===config.scope.request_sha256,'One-use native request marker unavailable');
      require(typeof PublicKeyCredential==='function' && navigator.credentials?.get,'Genuine browser WebAuthn is required');
      abort=new AbortController();phase='native_prompt';state.textContent='Complete the native Turnkey device prompt. Enter a PIN only in the native prompt.';
      // Invoke the genuine API before the first await in this trusted click.
      const pending=navigator.credentials.get({publicKey:{...armedOptions,timeout:Math.max(1,Math.min(120000,summary.effective_expiry_epoch*1000-Date.now()))},signal:abort.signal});
      const credential=await pending;
      require(credential instanceof PublicKeyCredential && credential.type==='public-key' && credential.response instanceof AuthenticatorAssertionResponse,'Genuine native credential response required');
      require(credential.id===config.root_credential_ids[0] && b64(credential.rawId)===credential.id,'Native root credential substitution rejected');
      await validateConfig(config);
      const response=credential.response;
      const stamp={credentialId:credential.id,authenticatorData:b64(response.authenticatorData),clientDataJson:b64(response.clientDataJSON),signature:b64(response.signature)};
      const capsule=await encryptEnvelope(config,{body:config.scope.body,stamp});
      await validateConfig(config);
      const label=document.createElement('label');label.textContent='Encrypted one-wallet creation capsule';
      const output=document.createElement('textarea');output.readOnly=true;output.setAttribute('aria-label','Encrypted one-wallet creation capsule');output.value=JSON.stringify(capsule);output.style.cssText='display:block;width:100%;height:100px;margin-top:12px';label.append(output);card.append(label);
      phase='encrypted';state.textContent='Device approval encrypted locally. No provider request was sent from this browser. The private operator must reconcile the original scope after its single dispatch.';
    } catch {phase='held';state.textContent='Approval did not complete. The original scope remains held; inspect it before another attempt.';}
  };
  const controller=Object.freeze({
    arm:async()=>{nativeOrigin();require(!armed && !requested && phase==='unarmed','This card cannot be armed again');armedOptions=await nativeOptions(config);armed=true;phase='armed';button.disabled=false;state.textContent='Ready. Your physical click opens the genuine parent-device approval.';return {armed:true,scope_id:summary.scope_id,effective_expiry_epoch:summary.effective_expiry_epoch};},
    status:()=>({phase,scope_id:summary.scope_id,native_prompt_requested:requested,provider_submission_from_browser:false}),
  });
  Object.defineProperty(window,'azumsBrowserNativeController',{value:controller,writable:false,configurable:false});
  return controller.status();
}
