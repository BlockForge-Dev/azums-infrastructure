// Private operator driver for the existing customer UI and exact existing API.
// No passwords, cookies, assertions, keys or public credentials are exported.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const ROOT='C:/Users/hp/God';
const BASE=ROOT+'/.local/rsg02/20261121T222247Z-5e023960/accepted-passkey-finalization-local';
const folder=BASE+'/customer-connection';
const origin='https://staging.getazums.com';
const org='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';
const owner='163af4f1-ed18-4aad-ba8f-a791e2464c2e';
const enrollment='9742feda-e642-423e-b492-e6fbecb075f3';
const state={phase:'inert',provider_creation_submitted:false,virtual_authenticator_used:false};
if(!process.argv.includes('--open')){console.log(JSON.stringify(state));process.exit(0);}
assert(!fs.existsSync(folder),'Preserve previous browser evidence; inspect before relaunching');
fs.mkdirSync(folder);
const {chromium}=require(ROOT+'/.local/qa/node_modules/playwright');
let context,page,busy=false;
function save(){fs.writeFileSync(folder+'/public-state.json',JSON.stringify({...state,observed_utc:new Date().toISOString()},null,2));}
async function identity(){
 const response=await context.request.get(origin+'/v1/auth/me',{timeout:15000,maxRedirects:0});
 if([401,403].includes(response.status()))return {founder_authenticated:false,mfa_verified:false,workspace_member:false};
 assert.equal(response.status(),200);const me=await response.json();
 return {founder_authenticated:me.user.id===owner,mfa_verified:me.user.mfa_verified===true,
         workspace_member:me.organizations.some(o=>o.id===org),owner_id:owner,organization_id:org};
}
async function requireOwner(){const value=await identity();assert(value.founder_authenticated&&value.mfa_verified&&value.workspace_member);return value;}
async function wallets(){
 const response=await context.request.get(origin+`/v1/organizations/${org}/wallets`,{timeout:15000,maxRedirects:0});
 assert.equal(response.status(),200);const value=await response.json();
 assert(Array.isArray(value.wallets));
 const rows=value.wallets.filter(w=>w.enrollment_id===enrollment);
 assert.equal(rows.length,2);assert.deepEqual(rows.map(w=>w.network).sort(),['base_sepolia','solana_devnet']);
 assert(rows.every(w=>w.state==='connected'&&typeof w.address==='string'&&w.address.length>20));
 return {connected_wallet_accounts:rows.length,networks:rows.map(w=>w.network).sort(),
         ownership_verified:rows.every(w=>w.ownership_verified===true),backend_state_verified:true};
}
async function command(value){
 if(value.action==='close'){await context.close();return {closed:true};}
 if(value.action==='focus'){await page.bringToFront();return {focus_requested:true};}
 if(value.action==='status'){const result=await identity();Object.assign(state,result);save();return result;}
 await requireOwner();
 if(value.action==='wallets')return wallets();
 if(value.action==='connect-original'){
  // Use the normal customer session, Origin and existing frontend CSRF header.
  // Rust still checks owner, MFA, tenant, original provider receipt and roots.
  const marker=folder+'/customer-reconcile-once.json';
  assert(!fs.existsSync(marker),'Original result must be read before any repetition');
  fs.writeFileSync(marker,JSON.stringify({enrollment_id:enrollment,at:new Date().toISOString()}),{flag:'wx'});
  const result=await page.evaluate(async({org,enrollment})=>{
   const r=await fetch(`/v1/organizations/${org}/wallet-enrollments/${enrollment}/reconcile`,{
    method:'POST',credentials:'same-origin',cache:'no-store',redirect:'error',
    headers:{Accept:'application/json','Content-Type':'application/json','X-Azums-CSRF':'1'},body:'{}'});
   const body=r.ok?await r.json():null;
   return {status:r.status(),connected:r.ok&&body.id===enrollment&&body.state==='connected'};
  },{org,enrollment});
  fs.writeFileSync(folder+'/customer-reconcile-result.json',JSON.stringify(result,null,2),{flag:'wx'});
  assert.equal(result.status,200);assert(result.connected);await page.reload({waitUntil:'domcontentloaded'});
  return {...result,...await wallets()};
 }
 if(value.action==='prepare-ownership'){
  const current=await wallets();assert(!current.ownership_verified);
  await page.reload({waitUntil:'domcontentloaded'});
  await page.getByRole('button',{name:'Verify wallet control',exact:true}).first().click();
  await page.getByRole('dialog').getByRole('button',{name:'Verify with my wallet passkey',exact:true}).waitFor();
  return {genuine_customer_control_challenge_prepared:true,authorizes_transactions:false};
 }
 if(value.action==='request-ownership'){
  assert(value.foreground_verified===true);
  assert.equal(value.browser_pid,state.browser_pid);
  assert(typeof value.proof_epoch_ms==='number'&&Math.abs(Date.now()-value.proof_epoch_ms)<5000);
  const marker=folder+'/ownership-prompt-once.json';assert(!fs.existsSync(marker));
  fs.writeFileSync(marker,JSON.stringify({at:new Date().toISOString(),fake_authenticator_used:false}),{flag:'wx'});
  await page.getByRole('dialog').getByRole('button',{name:'Verify with my wallet passkey',exact:true}).click();
  return {customer_native_prompt_requested:true,requires_customer_device:true,authorizes_transactions:false};
 }
 if(value.action==='verify-ownership'){
  const result=await wallets();assert(result.ownership_verified);return result;
 }
 throw new Error('Unsupported exact customer wallet action');
}
(async()=>{
 context=await chromium.launchPersistentContext(ROOT+'/.local/launch/provider-acceptance-private/wallet-visible/profile',{
  channel:'chrome',headless:false,chromiumSandbox:true,serviceWorkers:'block',acceptDownloads:false,
  viewport:null,args:['--start-maximized'],ignoreDefaultArgs:['--password-store=basic','--use-mock-keychain']});
 const cdp=await context.browser().newBrowserCDPSession();
 const info=await cdp.send('SystemInfo.getProcessInfo');state.browser_pid=info.processInfo.find(p=>p.type==='browser').id;await cdp.detach();
 await context.route('**/*',route=>{let url;try{url=new URL(route.request().url())}catch{return route.abort()}return url.origin===origin?route.continue():route.abort()});
 page=context.pages()[0]??await context.newPage();page.setDefaultTimeout(15000);
 await page.goto(origin+'/app/wallets',{waitUntil:'domcontentloaded',timeout:60000});
 await page.bringToFront();state.phase='customer_wallet_open';Object.assign(state,await identity());save();
 console.log(JSON.stringify({phase:state.phase,browser_pid:state.browser_pid,founder_authenticated:state.founder_authenticated,mfa_verified:state.mfa_verified}));
 const timer=setInterval(async()=>{
  if(busy)return;
  const next=fs.readdirSync(folder).filter(n=>/^\d+\.command\.json$/.test(n)).sort()[0];if(!next)return;
  busy=true;const input=folder+'/'+next,working=input.replace('.command.json','.processing.json');fs.renameSync(input,working);
  try{const value=JSON.parse(fs.readFileSync(working,'utf8'));const result=await command(value);
   fs.writeFileSync(working.replace('.processing.json','.result.json'),JSON.stringify({status:'complete',action:value.action,result,at:new Date().toISOString()},null,2));}
  catch(error){fs.writeFileSync(working.replace('.processing.json','.result.json'),JSON.stringify({status:'held',error_type:error.name,details_omitted:true},null,2));}
  finally{busy=false;save();}
 },400);
 const lifetime=setTimeout(()=>context.close(),60*60*1000);
 context.on('close',()=>{clearInterval(timer);clearTimeout(lifetime);state.phase='browser_closed';save();process.exit(0)});
})().catch(error=>{state.phase='browser_startup_failed';state.error_type=error.name;save();console.log(JSON.stringify({phase:state.phase,error_type:error.name}));process.exit(1)});
