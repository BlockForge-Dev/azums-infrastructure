// Private customer enrollment controller. It cannot open Turnkey or submit any
// provider request. Native customer passkey confirmation remains with the user.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const ROOT='C:/Users/hp/God',BASE=ROOT+'/.local/rsg02/20261121T222247Z-5e023960';
const folder=BASE+'/preparation-replacement-local/customer-enrollment-17ef648e-f797-4556-b96f-25e988862b78';
const origin='https://staging.getazums.com',owner='163af4f1-ed18-4aad-ba8f-a791e2464c2e',org='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';
const candidate='17ef648e-f797-4556-b96f-25e988862b78';
const state={phase:'inert',candidate_id:candidate,customer_passkey_requested:false,provider_requests:0,virtual_authenticator_used:false};
if(!process.argv.includes('--open')){console.log(JSON.stringify(state));process.exit(0);}
const auth=JSON.parse(fs.readFileSync(ROOT+'/docs/rsg02/wallet-enrollment69-clientfix-v2-authorization.json','utf8'));
assert.equal(auth.status,'APPROVED_EXACT_SCHEMA69_REPLACEMENT_PREPARATION_ONLY');
const sha=p=>require('node:crypto').createHash('sha256').update(fs.readFileSync(p)).digest('hex');
assert.equal(sha(ROOT+'/docs/rsg02/WALLET-ENROLLMENT69-CLIENTFIX-V2-APPROVAL.md'),auth.request_sha256);
assert.equal(sha(ROOT+'/docs/rsg02/wallet-enrollment69-clientfix-v2-inputs.json'),auth.inputs_sha256);
const frozen=JSON.parse(fs.readFileSync(ROOT+'/docs/rsg02/wallet-enrollment69-clientfix-v2-inputs.json','utf8'));
for(const [name,digest] of Object.entries(frozen.controls))assert.equal(sha(ROOT+'/'+name),digest);
assert.equal(frozen.candidate_id,candidate);
fs.mkdirSync(folder,{recursive:false});
const {chromium}=require(ROOT+'/.local/qa/node_modules/playwright');
let context,page,busy=false;
function save(){fs.writeFileSync(folder+'/public-state.json',JSON.stringify({...state,observed_utc:new Date().toISOString()},null,2));}
async function who(){
 const r=await context.request.get(origin+'/v1/auth/me',{timeout:15000});
 if([401,403].includes(r.status()))return {founder_authenticated:false,mfa_verified:false,workspace_member:false,access_blocked:r.status()===403};
 assert.equal(r.status(),200);const me=await r.json();
 return {founder_authenticated:me.user.id===owner,mfa_verified:me.user.mfa_verified===true,workspace_member:me.organizations.some(o=>o.id===org),owner_id:owner,organization_id:org};
}
async function requireOwner(){const identity=await who();assert(identity.founder_authenticated&&identity.mfa_verified&&identity.workspace_member);return identity;}
async function status(){
 const identity=await who();Object.assign(state,identity);save();
 fs.writeFileSync(folder+'/readiness-proof.json',JSON.stringify({...identity,observed_utc:new Date().toISOString(),virtual_authenticator_used:false},null,2));return identity;
}
async function command(value){
 if(value.action==='close'){await context.close();return {closed:true};}
 if(value.action==='status')return status();
 if(value.action==='focus'){await page.bringToFront();return {focus_requested:true};}
 await requireOwner();
 if(value.action==='capture'){
  assert.equal(new URL(page.url()).pathname,'/app/wallets');await page.screenshot({path:folder+'/wallet-authenticated.png',fullPage:true});return {authenticated_wallet_capture:true};
 }
 const opened=JSON.parse(fs.readFileSync(BASE+'/preparation-replacement-local/enrollment-'+candidate+'/open-result.json','utf8'));
 assert.equal(opened.status,'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN');
 assert(opened.expires_epoch*1000>Date.now()+30000);
 if(value.action==='begin'){
  assert(!fs.existsSync(folder+'/begin-once.json'));await page.reload({waitUntil:'networkidle'});
  const caps=await context.request.get(origin+'/v1/organizations/'+org+'/wallets/capabilities');assert.equal(caps.status(),200);assert.equal((await caps.json()).manual_enrollment_available,true);
  await page.getByRole('button',{name:'Create wallet',exact:true}).click();
  const approved=page.getByRole('button',{name:'Start approved wallet setup',exact:true});
  if(await approved.count())await approved.click();
  await page.getByRole('textbox',{name:'Wallet reference',exact:true}).fill('founder_unfunded_17ef648e');
  fs.writeFileSync(folder+'/begin-once.json',JSON.stringify({candidate_id:candidate,at:new Date().toISOString()}),{flag:'wx'});
  await page.getByRole('dialog').getByRole('button',{name:'Continue',exact:true}).click();await page.getByRole('button',{name:'Create wallet passkey',exact:true}).waitFor();
  return {customer_enrollment_admitted:true,provider_submission:false};
 }
 if(value.action==='request_passkey'){
  const proof=JSON.parse(fs.readFileSync(folder+'/foreground-proof.json','utf8'));
  assert.equal(proof.controlled_browser_pid,state.browser_pid);assert.equal(proof.foreground_matches_controlled_chrome,true);
  assert(Date.now()-Date.parse(proof.observed_utc)>=0&&Date.now()-Date.parse(proof.observed_utc)<5000);
  assert(!fs.existsSync(folder+'/passkey-once.json'));fs.writeFileSync(folder+'/passkey-once.json',JSON.stringify({candidate_id:candidate,at:new Date().toISOString()}),{flag:'wx'});
  await page.bringToFront();state.customer_passkey_requested=true;save();await page.getByRole('button',{name:'Create wallet passkey',exact:true}).click();return {native_customer_passkey_prompt_requested:true};
 }
 if(value.action==='verify_saved'){
  await page.getByRole('button',{name:'Check wallet approval',exact:true}).waitFor({timeout:10000});return {customer_registration_acknowledged:true,provider_creation_submitted:false};
 }
 throw new Error('Unsupported bounded customer action');
}
(async()=>{
 context=await chromium.launchPersistentContext(ROOT+'/.local/launch/provider-acceptance-private/wallet-visible/profile',{channel:'chrome',headless:false,chromiumSandbox:true,serviceWorkers:'block',acceptDownloads:false,viewport:null,ignoreDefaultArgs:['--password-store=basic','--use-mock-keychain']});
 const cdp=await context.browser().newBrowserCDPSession();
 const processes=await cdp.send('SystemInfo.getProcessInfo');state.browser_pid=processes.processInfo.find(p=>p.type==='browser').id;await cdp.detach();
 await context.route('**/*',route=>{let url;try{url=new URL(route.request().url())}catch{return route.abort()}return url.origin===origin?route.continue():route.abort()});
 page=context.pages()[0]??await context.newPage();page.setDefaultTimeout(15000);try{const response=await page.goto(origin+'/app/wallets',{waitUntil:'domcontentloaded',timeout:60000});state.page_http_status=response?.status();}catch(error){state.navigation_failure_type=error.name;}await page.bringToFront();state.phase='customer_page_open';try{await status();}catch(error){Object.assign(state,{founder_authenticated:false,mfa_verified:false,workspace_member:false,session_check_failure_type:error.name});save();}
 console.log(JSON.stringify({phase:state.phase,visible_browser:true,provider_requests:0,founder_authenticated:state.founder_authenticated}));
 const timer=setInterval(async()=>{
  if(busy)return;const next=fs.readdirSync(folder).filter(n=>/^\d+\.command\.json$/.test(n)).sort()[0];if(!next)return;busy=true;
  const input=folder+'/'+next,working=input.replace('.command.json','.processing.json');fs.renameSync(input,working);
  try{const value=JSON.parse(fs.readFileSync(working,'utf8'));const result=await command(value);fs.writeFileSync(working.replace('.processing.json','.result.json'),JSON.stringify({status:'complete',action:value.action,result,at:new Date().toISOString()},null,2));}
  catch(error){fs.writeFileSync(working.replace('.processing.json','.result.json'),JSON.stringify({status:'held',error_type:error.name,details_omitted:true},null,2));}
  finally{busy=false;save();}
 },400);
 const lifetime=setTimeout(()=>context.close(),30*60*1000);
 context.on('close',()=>{clearInterval(timer);clearTimeout(lifetime);state.phase='browser_closed';save();process.exit(0)});
})().catch(error=>{state.phase='browser_startup_failed';state.error_type=error.name;save();console.log(JSON.stringify({phase:state.phase,error_type:error.name,provider_requests:0}));process.exit(1)});
