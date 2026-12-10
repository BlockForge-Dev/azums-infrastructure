// Display/session inspection only. No enrollment creation or credential request.
const fs=require('node:fs'),crypto=require('node:crypto');
const ROOT='C:/Users/hp/God',BASE=ROOT+'/.local/rsg02/20261121T222247Z-5e023960/preparation-replacement-local';
const folder=BASE+'/reopened-wallet-window-'+crypto.randomUUID();fs.mkdirSync(folder);
const origin='https://staging.getazums.com',owner='163af4f1-ed18-4aad-ba8f-a791e2464c2e',org='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8';
const state={phase:'opening',provider_queries:0,enrollment_request_submitted:false};
const save=()=>fs.writeFileSync(folder+'/public-state.json',JSON.stringify({...state,observed_utc:new Date().toISOString()},null,2));save();
const {chromium}=require(ROOT+'/.local/qa/node_modules/playwright');
(async()=>{
 const context=await chromium.launchPersistentContext(ROOT+'/.local/launch/provider-acceptance-private/wallet-visible/profile',{channel:'chrome',headless:false,chromiumSandbox:true,serviceWorkers:'block',acceptDownloads:false,viewport:null,ignoreDefaultArgs:['--password-store=basic','--use-mock-keychain']});
 const cdp=await context.browser().newBrowserCDPSession();state.browser_pid=(await cdp.send('SystemInfo.getProcessInfo')).processInfo.find(p=>p.type==='browser').id;await cdp.detach();
 await context.route('**/*',route=>{try{return new URL(route.request().url()).origin===origin?route.continue():route.abort()}catch{return route.abort()}});
 const page=context.pages()[0]??await context.newPage();
 try{const response=await page.goto(origin+'/app/wallets',{waitUntil:'domcontentloaded',timeout:60000});state.page_http_status=response?.status()}catch(error){state.navigation_failure_type=error.name}
 await page.bringToFront();
 const response=await context.request.get(origin+'/v1/auth/me',{timeout:15000});state.session_http_status=response.status();
 if(response.status()===200){const me=await response.json();state.founder_authenticated=me.user.id===owner;state.mfa_verified=me.user.mfa_verified===true;state.workspace_member=me.organizations.some(o=>o.id===org)}
 state.phase='wallet_window_open';save();console.log(JSON.stringify({...state,folder}));
 const timer=setTimeout(()=>context.close(),30*60*1000);
 context.on('close',()=>{clearTimeout(timer);state.phase='browser_closed';save();process.exit(0)});
})().catch(error=>{state.phase='held';state.error_type=error.name;save();console.log(JSON.stringify({...state,folder}));process.exit(1)});
