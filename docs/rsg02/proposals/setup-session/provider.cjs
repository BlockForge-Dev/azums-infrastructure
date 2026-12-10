// Dedicated genuine Chrome device surface. No existing profile/session copied.
// Native authorization remains ciphertext in the operator evidence folder.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const ROOT='C:/Users/hp/God';
const scope=JSON.parse(fs.readFileSync(__dirname+'/scope.json','utf8'));const ordinal=Number(process.argv.includes('--preparation')?process.argv[process.argv.indexOf('--preparation')+1]:1);const transport=Number(process.argv.includes('--transport-run')?process.argv[process.argv.indexOf('--transport-run')+1]:1);assert(Number.isInteger(ordinal)&&ordinal>=1&&ordinal<=3&&Number.isInteger(transport)&&transport>=1&&transport<=3);const CASE=ROOT+'/.local/rsg02/20261121T222247Z-5e023960/setup-session-local/native-create-'+scope.preparations[ordinal-1].window_id+'-transport-'+transport;
const folder=CASE+(process.argv.includes('--workflow')?'/provider-browser-workflow':process.argv.includes('--readiness')?'/provider-browser-ready':process.argv.includes('--diagnostic')?'/provider-browser-diagnostic':'/provider-browser');
assert(!fs.existsSync(folder),'Preserve prior provider browser');fs.mkdirSync(folder);
const {chromium}=require(ROOT+'/.local/qa/node_modules/playwright');
const state={phase:'starting',native_prompt_requested:false,provider_submission_from_browser:false,profile_copied:false};
let context,page,busy=false;
function save(){fs.writeFileSync(folder+'/state.json',JSON.stringify({...state,observed_utc:new Date().toISOString()},null,2));}
async function command(value){
 if(value.action==='notice'){
  const messages={checking:'Checking your founder session and the original provider result. No wallet has been submitted.',login:'Please sign in only in the Azums customer window. This card remains unarmed.',approve:'The server checks passed. Click Approve one unfunded customer workspace above and complete the real Turnkey passkey prompt. Enter any PIN only in the native prompt.',ownership:'Turnkey creation was verified. In the Azums customer window, click Verify with my wallet passkey to prove ownership.',accepted:'Your customer wallet creation and saved-passkey ownership proof are verified. No funds were moved.',held:'The workflow stopped safely. Do not repeat creation. The original result and evidence must be reviewed.'};
  assert(Object.hasOwn(messages,value.phase));
  await page.evaluate(message=>{let node=document.getElementById('azums-flow-notice');if(!node){node=document.createElement('p');node.id='azums-flow-notice';document.getElementById('azums-native-create').append(node)}node.textContent=message},messages[value.phase]);
  return {notice_displayed:value.phase};
 }
 if(value.action==='focus'){await page.bringToFront();return {focus_requested:true};}
 if(value.action==='arm'){
  const review=JSON.parse(fs.readFileSync(CASE+'/active-review.json','utf8'));
  const heartbeat=JSON.parse(fs.readFileSync(CASE+'/cleanup-heartbeat.json','utf8'));
  assert.equal(heartbeat.window_id,review.window_id);assert.equal(heartbeat.nonce,review.nonce);assert(Math.abs(Date.now()/1000-heartbeat.observed_epoch)<3);
  const marker=folder+'/arm-once.json';assert(!fs.existsSync(marker));fs.writeFileSync(marker,JSON.stringify({window_id:review.window_id,request_sha256:review.request_sha256}),{flag:'wx'});
  await page.evaluate(review=>document.getElementById('azums-native-create').dispatchEvent(new CustomEvent('azums-arm-native-create',{detail:review})),review);
  await page.getByRole('button',{name:'Approve one unfunded customer workspace',exact:true}).waitFor();
  await page.waitForFunction(()=>!document.querySelector('#azums-native-create button').disabled);
  return {armed:true,window_id:review.window_id,expires_epoch:review.expires_epoch};
 }
 if(value.action==='request'){
  assert(value.foreground_verified===true&&value.browser_pid===state.browser_pid&&Math.abs(Date.now()-value.proof_epoch_ms)<5000);
  const heartbeat=JSON.parse(fs.readFileSync(CASE+'/cleanup-heartbeat.json','utf8'));
  assert(Math.abs(Date.now()/1000-heartbeat.observed_epoch)<3);
  const marker=folder+'/native-prompt-once.json';assert(!fs.existsSync(marker));fs.writeFileSync(marker,JSON.stringify({at:new Date().toISOString()}),{flag:'wx'});
  await page.getByRole('button',{name:'Approve one unfunded customer workspace',exact:true}).click();state.native_prompt_requested=true;save();
  return {native_prompt_requested:true};
 }
 if(value.action==='capture'){
  const field=page.getByRole('textbox',{name:'Encrypted one-workspace creation capsule',exact:true});await field.waitFor();
  const raw=await field.inputValue();assert(raw.length<=65536);
  const encrypted=JSON.parse(raw),review=JSON.parse(fs.readFileSync(CASE+'/active-review.json','utf8'));
  assert.equal(encrypted.window_id,review.window_id);assert.equal(encrypted.nonce,review.nonce);
  fs.writeFileSync(CASE+'/creation-capsule.json',raw,{flag:'wx'});
  return {encrypted_capsule_captured:true,plaintext_authorization_exported:false};
 }
 if(value.action==='status'){
  const result=await page.locator('#azums-native-create-result').textContent();
  return {phase:result.split('\n')[0],native_prompt_requested:state.native_prompt_requested};
 }
 if(value.action==='close'){await context.close();return {closed:true};}
 throw Error('Unsupported provider device action');
}
(async()=>{
 context=await chromium.launchPersistentContext(folder+'/profile',{channel:'chrome',headless:false,chromiumSandbox:true,viewport:null,acceptDownloads:false,serviceWorkers:'block',args:['--start-maximized'],ignoreDefaultArgs:['--password-store=basic','--use-mock-keychain']});
 const cdp=await context.browser().newBrowserCDPSession();const info=await cdp.send('SystemInfo.getProcessInfo');state.browser_pid=info.processInfo.find(x=>x.type==='browser').id;await cdp.detach();
 await context.route('**/*',route=>{let url;try{url=new URL(route.request().url())}catch{return route.abort()}return url.origin==='https://app.turnkey.com'?route.continue():route.abort()});
 page=context.pages()[0]??await context.newPage();page.setDefaultTimeout(15000);
 state.phase='opening_official_origin';save();
 await page.goto('https://app.turnkey.com/users',{waitUntil:'domcontentloaded',timeout:60000});
 state.phase='official_origin_loaded';save();
 await page.waitForTimeout(1500);assert.equal(new URL(page.url()).origin,'https://app.turnkey.com');
 state.phase='installing_unarmed_card';save();
 const source=fs.readFileSync(CASE+'/install-unarmed.js','utf8');await page.evaluate(source);
 if(process.argv.includes('--readiness')||process.argv.includes('--workflow')){
  await page.exposeFunction('azumsOwnerDeviceReady',()=>{state.user_device_ready=true;state.device_ready_epoch_ms=Date.now();save();});
  await page.evaluate(()=>{
   const card=document.getElementById('azums-native-create');
   const note=document.createElement('p');note.textContent='Step 1: Click Ready below when you are at your device. Step 2: After the server checks pass, approve the one unfunded workspace using your Turnkey passkey. Step 3: Verify ownership on Azums using your saved wallet passkey. Ready does not authorize a transaction or start a device prompt.';
   const button=document.createElement('button');button.textContent='I am ready \u2014 begin wallet setup';button.style.cssText='display:block;margin:16px 0;padding:18px;background:#2563eb;color:white;font:inherit;border:0;border-radius:8px';
   button.onclick=event=>{if(!event.isTrusted)return;button.disabled=true;button.textContent='Ready received \u2014 preparing your secure approval';window.azumsOwnerDeviceReady();};
   card.append(note,button);
  });
 }
 await page.getByRole('heading',{name:'Azums private one-time customer wallet setup',exact:true}).waitFor();
 const review=JSON.parse(fs.readFileSync(CASE+'/unarmed-card.json','utf8'));
 assert((await page.locator('#azums-native-create-result').textContent()).includes(review.nonce));
 assert(await page.getByRole('button',{name:'Approve one unfunded customer workspace',exact:true}).isDisabled());
 state.platform_authenticator_available=await page.evaluate(()=>PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable());
 await page.bringToFront();state.phase='unarmed_card_visible';save();console.log(JSON.stringify({...state}));
 const timer=setInterval(async()=>{
  if(busy)return;const next=fs.readdirSync(folder).filter(n=>/^\d+\.command\.json$/.test(n)).sort()[0];if(!next)return;
  busy=true;const input=folder+'/'+next,working=input.replace('.command.json','.processing.json');fs.renameSync(input,working);
  try{const value=JSON.parse(fs.readFileSync(working,'utf8'));const result=await command(value);fs.writeFileSync(working.replace('.processing.json','.result.json'),JSON.stringify({status:'complete',action:value.action,result},null,2));}
  catch(error){fs.writeFileSync(working.replace('.processing.json','.result.json'),JSON.stringify({status:'held',error_type:error.name,details_omitted:true}));}
  finally{busy=false;save();}
 },200);
 // An unarmed card carries no provider authorization. Keep it available for
 // the human; active authority still expires in Rust and the independent key
 // cleanup worker. Close the device view after that bounded activity ends.
 const lifetime=process.argv.includes('--workflow')?setInterval(()=>{
  if(fs.existsSync(CASE+'/active-review.json')){const review=JSON.parse(fs.readFileSync(CASE+'/active-review.json','utf8'));if(Date.now()>review.expires_epoch*1000+15*60*1000)context.close();}
 },1000):setTimeout(()=>context.close(),60*60*1000);
 context.on('close',()=>{clearInterval(timer);clearTimeout(lifetime);clearInterval(lifetime);state.phase='closed';save();process.exit(0)});
})().catch(error=>{const failed_phase=state.phase;state.phase='held';state.failed_phase=failed_phase;state.error_type=error.name;fs.writeFileSync(folder+'/error.private.txt',String(error.stack),{flag:'wx'});save();console.log(JSON.stringify({phase:'held',failed_phase,error_type:error.name}));process.exit(1)});
