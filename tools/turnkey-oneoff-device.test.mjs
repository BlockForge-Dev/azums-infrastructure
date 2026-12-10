import test from 'node:test';
import assert from 'node:assert/strict';
import {createContext, runInContext} from 'node:vm';
import {webcrypto, createHash} from 'node:crypto';
import {approveOneoff} from './turnkey-oneoff-device.mjs';

// Isolated operator tests. These do not contact Turnkey, create a real passkey,
// authenticate a customer, or provide evidence of a hosted provider operation.
const epoch = Date.parse('2026-11-19T15:00:00Z');
const digest = v => createHash('sha256').update(v).digest('hex');
const canonical = v => JSON.stringify(v, (_, x) => x && typeof x === 'object' && !Array.isArray(x) ? Object.fromEntries(Object.keys(x).sort().map(k => [k,x[k]])) : x);
const credentialId = Buffer.alloc(32,7).toString('base64url');
function review() {
  const id='ff2cd097-f846-4453-b395-a2c944c85771', org='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8', parent='60d45888-5f74-48f4-bfcf-104c6ff09050';
  const parameters={subOrganizationName:`Azums staging control proof ${id}`,rootQuorumThreshold:1,rootUsers:[{userName:'Customer wallet owner',apiKeys:[],oauthProviders:[],authenticators:[{authenticatorName:'Isolated public attestation fixture'}]}],disableEmailRecovery:true,disableEmailAuth:true,disableSmsAuth:true,disableOtpEmailAuth:true,wallet:{walletName:'Customer wallets',accounts:[{curve:'CURVE_ED25519',pathFormat:'PATH_FORMAT_BIP32',path:"m/44'/501'/0'/0'",addressFormat:'ADDRESS_FORMAT_SOLANA'},{curve:'CURVE_SECP256K1',pathFormat:'PATH_FORMAT_BIP32',path:"m/44'/60'/0'/0/0",addressFormat:'ADDRESS_FORMAT_ETHEREUM'}]}};
  return {plan:{id,organization_id:org,owner_id:'163af4f1-ed18-4aad-ba8f-a791e2464c2e',provider_parent:parent,parameters},reservation:{id,organization_id:org,provider_parent:parent,activity_type:'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',state:'reserved',dispatch_attempts:1,closed_at:null,new_provider_permission_granted:false,armed_at_utc:'2026-11-19T14:59:00',expires_at_utc:'2026-11-19T15:10:00',intent_sha256:digest(canonical(parameters))},rootCredentials:[credentialId]};
}
function harness(options={}) {
  const seen={get:0,fetch:[],out:[],confirm:0}, storage=new Map();
  let clock=options.now ?? epoch;
  const window={location:{origin:options.origin ?? 'https://app.turnkey.com'},confirm:() => {seen.confirm++;return options.confirm ?? true;}};window.top=window;
  const realm={window,TextEncoder,TextDecoder,crypto:webcrypto,atob,btoa,Uint8Array,AbortSignal,
    Date:class extends Date {static now(){return clock;}},
    sessionStorage:{getItem:k=>storage.get(k) ?? null,setItem:(k,v)=>storage.set(k,v)},
    document:{createElement:()=>({}),body:{prepend:o=>seen.out.push(o.textContent)}},
    navigator:{credentials:{get:async ({publicKey:p})=>{
      seen.get++;if(options.cancel)throw new Error('Isolated device cancellation');
      assert.equal(p.rpId,'turnkey.com');assert.equal(p.userVerification,'required');
      if(options.late)clock=epoch+900_000;
      const auth=Buffer.concat([createHash('sha256').update(options.wrongRp?'wrong.example':'turnkey.com').digest(),Buffer.from([options.noUV?1:5,0,0,0,1])]);
      const client=Buffer.from(JSON.stringify({type:'webauthn.get',origin:'https://app.turnkey.com',challenge:options.wrongChallenge?'wrong':Buffer.from(p.challenge).toString('base64url'),crossOrigin:false}));
      return {id:credentialId,response:{authenticatorData:auth,clientDataJSON:client,signature:Buffer.alloc(72,8)}};
    }}},fetch:async (url,args)=>{
      seen.fetch.push({url,args});if(options.unknown)throw new Error('Isolated lost reply');
      return {ok:true,text:async()=>JSON.stringify({activity:{id:'11111111-1111-4111-8111-111111111111'}})};
    }};
  const context=createContext(realm);runInContext('globalThis.run='+approveOneoff.toString(),context);
  return {run:v=>context.run(v),seen,storage};
}
test('rejects wrong origins, changed frozen targets, expired guards and unexpected parameters without device or provider calls',async()=>{
  for(const change of [v=>{v.plan.owner_id='wrong';},v=>{v.plan.parameters.rootUsers[0].apiKeys=[{publicKey:'unapproved'}];},v=>{v.plan.parameters.extra='unapproved';},v=>{v.plan.parameters.wallet.accounts[0].path="m/44'/501'/9'/0'";},v=>{v.reservation.state='prepared';},v=>{v.reservation.dispatch_attempts=0;},v=>{v.reservation.expires_at_utc='2026-11-19T14:59:59';},v=>{v.reservation.expires_at_utc='2026-11-19T16:00:00';},v=>{v.reservation.intent_sha256='a'.repeat(64);}]){
    const h=harness(),v=review();change(v);await assert.rejects(h.run(v));assert.equal(h.seen.get,0);assert.equal(h.seen.fetch.length,0);
  }
  const outside=harness({origin:'https://staging.getazums.com'});await assert.rejects(outside.run(review()));assert.equal(outside.seen.get,0);
});
test('review decline never requests a credential or consumes a browser attempt',async()=>{
  const h=harness({confirm:false});assert.equal((await h.run(review())).state,'not_submitted');assert.equal(h.storage.size,0);assert.equal(h.seen.get,0);assert.equal(h.seen.fetch.length,0);
});
test('cancelled device approval consumes this original browser attempt and never retries',async()=>{
  const h=harness({cancel:true});assert.equal((await h.run(review())).state,'not_submitted_device_unavailable');await assert.rejects(h.run(review()),/already opened/);assert.equal(h.seen.get,1);assert.equal(h.seen.fetch.length,0);
});
test('wrong RP, missing verification, changed challenge or approval after expiry cannot submit',async()=>{
  for(const options of [{wrongRp:true},{noUV:true},{wrongChallenge:true},{late:true}]){
    const h=harness(options);assert.equal((await h.run(review())).state,'not_submitted_device_unavailable');assert.equal(h.seen.fetch.length,0);
  }
});
test('one exact WebAuthn-approved body uses the fixed provider endpoint and retains only reconciliation metadata',async()=>{
  const h=harness(),v=review(),result=await h.run(v);assert.equal(result.state,'submitted_requires_rust_reconciliation');assert.equal(h.seen.fetch.length,1);
  const {url,args}=h.seen.fetch[0];assert.equal(url,'https://api.turnkey.com/public/v1/submit/create_sub_organization');assert.equal(args.method,'POST');assert.equal(args.credentials,'omit');assert.equal(args.redirect,'error');
  const body=JSON.parse(args.body);assert.equal(body.type,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8');assert.equal(body.organizationId,v.plan.provider_parent);assert.equal(canonical(body.parameters),canonical(v.plan.parameters));assert.equal(result.request_sha256,digest(args.body));
  assert(!h.seen.out.join().includes('signature'));assert(![...h.storage.values()].join().includes('authenticatorData'));
  await assert.rejects(h.run(v),/already opened/);assert.equal(h.seen.fetch.length,1);
});
test('a lost provider reply is unknown and cannot be retried',async()=>{
  const h=harness({unknown:true});assert.equal((await h.run(review())).state,'unknown_outcome');await assert.rejects(h.run(review()),/already opened/);assert.equal(h.seen.fetch.length,1);
});

test('a reviewed replacement has the same single-workspace boundary and cannot reuse any consumed case',async()=>{
  const id='f1577464-b68b-43c1-abc2-da162d1b7f17';
  const v=review();v.plan.id=id;v.reservation.id=id;v.plan.parameters.subOrganizationName=`Azums staging control proof ${id}`;v.reservation.intent_sha256=digest(canonical(v.plan.parameters));
  const h=harness();assert.equal((await h.run(v)).state,'submitted_requires_rust_reconciliation');
  await assert.rejects(h.run(review()),/already opened/);assert.equal(h.seen.fetch.length,1);
  const outside=harness(),bad=review();bad.plan.id='22222222-2222-4222-8222-222222222222';
  await assert.rejects(outside.run(bad),/reviewed/);assert.equal(outside.seen.get,0);assert.equal(outside.seen.fetch.length,0);
  const legacy=harness();legacy.storage.set('azums-oneoff-device:ff2cd097-f846-4453-b395-a2c944c85771','consumed');
  await assert.rejects(legacy.run(v),/already opened/);assert.equal(legacy.seen.get,0);
});

function continuationReview(kind='expired_without_reservation') {
  const v=review(),id='22222222-2222-4222-8222-222222222222';
  v.plan.id=id;v.reservation.id=id;v.plan.parameters.subOrganizationName=`Azums staging control proof ${id}`;
  const registration={credentialId:'synthetic-public-credential',clientDataJson:'synthetic-public-context',attestationObject:'synthetic-public-object',transports:[]};
  v.plan.parameters.rootUsers[0].authenticators[0].attestation=registration;
  v.reservation.intent_sha256=digest(canonical(v.plan.parameters));
  v.reservation.continuation={authorization_id:'33333333-3333-4333-8333-333333333333',predecessor_id:'ff2cd097-f846-4453-b395-a2c944c85771',candidate_id:id,organization_id:v.plan.organization_id,owner_id:v.plan.owner_id,provider_parent:v.plan.provider_parent,proof_kind:kind,original_state:kind==='expired_without_reservation'?'expired':'unknown',original_dispatch_attempts:kind==='expired_without_reservation'?0:1,original_activity_id:kind==='expired_without_reservation'?null:'44444444-4444-4444-8444-444444444444',original_activity_status:kind==='expired_without_reservation'?'not_submitted':'ACTIVITY_STATUS_REJECTED',predecessor_closed:true,complete_activity_inventory:true,complete_child_inventory:true,credential_lookup_empty:true,evidence_sha256:'a'.repeat(64),registration_sha256:digest(JSON.stringify(registration)),scope_approval_sha256:'b'.repeat(64),intent_approval_sha256:'c'.repeat(64),intent_sha256:v.reservation.intent_sha256,scope_expires_epoch:(epoch+600000)/1000,intent_expires_epoch:(epoch+600000)/1000};
  return v;
}
test('a verified continuation consumes one candidate without clearing historical markers',async()=>{
  const h=harness(),v=continuationReview('provider_rejected_before_execution');
  const key='azums-oneoff-workspace:'+v.plan.organization_id;
  const old=JSON.stringify({state:'consumed',attempt_id:v.reservation.continuation.predecessor_id});
  h.storage.set(key,old);h.storage.set('azums-oneoff-device:'+v.reservation.continuation.predecessor_id,'retained');
  assert.equal((await h.run(v)).state,'submitted_requires_rust_reconciliation');
  assert.equal(h.storage.get(key),old);assert.equal(h.storage.get('azums-oneoff-device:'+v.reservation.continuation.predecessor_id),'retained');
  await assert.rejects(h.run(v),/already opened/);assert.equal(h.seen.fetch.length,1);
  await assert.rejects(h.run(review()),/already opened/);
});
test('invalid continuation evidence never opens a device prompt',async()=>{
  const changes=[v=>{delete v.reservation.continuation;},v=>{v.reservation.continuation.complete_activity_inventory=false;},v=>{v.reservation.continuation.complete_child_inventory=false;},v=>{v.reservation.continuation.credential_lookup_empty=false;},v=>{v.reservation.continuation.original_dispatch_attempts=1;},v=>{v.reservation.continuation.original_activity_status='ACTIVITY_STATUS_PENDING';},v=>{v.reservation.continuation.intent_sha256='f'.repeat(64);},v=>{v.reservation.continuation.registration_sha256='f'.repeat(64);},v=>{v.reservation.continuation.owner_id='wrong';},v=>{v.reservation.continuation.scope_expires_epoch=(epoch-1000)/1000;},v=>{v.reservation.continuation.intent_approval_sha256=v.reservation.continuation.scope_approval_sha256;}];
  for(const change of changes){const h=harness(),v=continuationReview();change(v);await assert.rejects(h.run(v));assert.equal(h.seen.get,0);assert.equal(h.seen.fetch.length,0);}
});
test('pre-reservation no-effect evidence cannot ignore a consumed browser marker',async()=>{
  const h=harness(),v=continuationReview();h.storage.set('azums-oneoff-device:'+v.reservation.continuation.predecessor_id,'retained');
  await assert.rejects(h.run(v),/already opened/);assert.equal(h.seen.get,0);
});
test('another historical consumed case blocks continuation and remains retained',async()=>{
  const h=harness(),v=continuationReview('provider_rejected_before_execution');
  const key='azums-oneoff-device:f1577464-b68b-43c1-abc2-da162d1b7f17';h.storage.set(key,'retained');
  await assert.rejects(h.run(v),/already opened/);assert.equal(h.storage.get(key),'retained');assert.equal(h.seen.get,0);
});
test('continuation cancellation and lost response each consume one browser allowance',async()=>{
  for(const options of [{cancel:true},{unknown:true}]){const h=harness(options),v=continuationReview();const r=await h.run(v);assert.equal(r.state,options.cancel?'not_submitted_device_unavailable':'unknown_outcome');await assert.rejects(h.run(v),/already opened/);assert.equal(h.seen.get,1);assert.equal(h.seen.fetch.length,options.cancel?0:1);}
});

function closedWindowReview(){
  const now=Date.parse('2026-11-22T09:00:00Z'),v=continuationReview();
  Object.assign(v.reservation,{armed_at_utc:'2026-11-22T08:59:00',expires_at_utc:'2026-11-22T09:10:00'});
  Object.assign(v.reservation.continuation,{proof_kind:'bounded_original_request_not_accepted',predecessor_id:'f1577464-b68b-43c1-abc2-da162d1b7f17',original_state:'unknown',original_dispatch_attempts:1,original_activity_id:null,original_activity_status:'no_accepted_original_activity',all_activity_states_checked:true,includes_parent_inception_activity:true,dispatcher_audit_sha256:'319d71b8496dc5197bf8a082657e9108f8c71dd3a79c213d71a333cecd7946cf',request_timestamp_upper_bound_ms:1795157922213,provider_date_header:'Sun, 22 Nov 2026 08:59:00 GMT',provider_clock_epoch:(now-60000)/1000,original_case_disposition_id:'55555555-5555-4555-8555-555555555555',disposition_approval_sha256:'d'.repeat(64),scope_expires_epoch:(now+600000)/1000,intent_expires_epoch:(now+600000)/1000});
  return {now,v};
}
test('bounded original nonacceptance preserves history without asserting a provider rejection',async()=>{
  const {now,v}=closedWindowReview(),h=harness({now});const key='azums-oneoff-device:'+v.reservation.continuation.predecessor_id;h.storage.set(key,'retained');
  assert.equal((await h.run(v)).state,'submitted_requires_rust_reconciliation');assert.equal(h.storage.get(key),'retained');assert.equal(h.seen.fetch.length,1);
  await assert.rejects(h.run(v),/already opened/);assert.equal(h.seen.fetch.length,1);
});
test('missing original bound, provider clock or complete coverage never opens a device prompt',async()=>{
  for(const change of [c=>{c.all_activity_states_checked=false;},c=>{c.includes_parent_inception_activity=false;},c=>{c.provider_date_header='invalid';},c=>{c.provider_clock_epoch+=901;},c=>{c.request_timestamp_upper_bound_ms+=1;},c=>{c.original_activity_status='ACTIVITY_STATUS_PENDING';},c=>{c.disposition_approval_sha256=c.scope_approval_sha256;},c=>{c.dispatcher_audit_sha256='f'.repeat(64);},c=>{c.predecessor_id='ff2cd097-f846-4453-b395-a2c944c85771';}]){
    const {now,v}=closedWindowReview(),h=harness({now});change(v.reservation.continuation);await assert.rejects(h.run(v));assert.equal(h.seen.get,0);assert.equal(h.seen.fetch.length,0);
  }
});
