/* Real local Chromium QA. No traces or screenshots of credential/MFA screens. */
const fs=require('node:fs');
const path=require('node:path');
const crypto=require('node:crypto');
const assert=require('node:assert/strict');
const {spawnSync}=require('node:child_process');
const ROOT=path.resolve(__dirname,'..');
const {chromium}=require(path.join(ROOT,'.local/qa/node_modules/playwright'));
const BASE='http://127.0.0.1:18080';
const CHECKS=[];
const secrets=[];
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
function otp(seed){
 const alphabet='ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';let bits='';
 for(const c of seed)bits+=alphabet.indexOf(c).toString(2).padStart(5,'0');
 const raw=[];for(let i=0;i+8<=bits.length;i+=8)raw.push(parseInt(bits.slice(i,i+8),2));
 const counter=Buffer.alloc(8);counter.writeBigUInt64BE(BigInt(Math.floor(Date.now()/30000)));
 const digest=crypto.createHmac('sha1',Buffer.from(raw)).update(counter).digest();
 return ((digest.readUInt32BE(digest[19]&15)&0x7fffffff)%1000000).toString().padStart(6,'0');
}
function mailbox(email){
 const p=spawnSync('docker',['compose','exec','-T','api','azums-api','local-mailbox',email],{cwd:ROOT,encoding:'utf8',timeout:60000});
 assert.equal(p.status,0,'local mailbox fixture failed (output omitted)');
 const value=JSON.parse(p.stdout.trim().split(/\r?\n/).at(-1));secrets.push(value.token);return value.token;
}
async function visible(locator){await locator.waitFor({state:'visible',timeout:20000});}
async function check(name,work){await work();CHECKS.push({name,status:'PASS'});console.log('PASS '+name);}

(async()=>{
 const fixturePath=path.join(ROOT,'.local/m07-fixtures.json');
 const fixtures=JSON.parse(fs.readFileSync(fixturePath,'utf8'));
 const browser=await chromium.launch({headless:true,args:['--no-proxy-server']});
 const errors=[];const assets=[];const csp=[];
 const contexts=[];
 async function context(viewport){
  const ctx=await browser.newContext({viewport});contexts.push(ctx);
  await ctx.route('**/*',route=>route.request().url().startsWith(BASE)||route.request().url().startsWith('data:')?route.continue():route.abort());
  ctx.on('page',p=>{
   p.on('pageerror',e=>errors.push(e.message));
   p.on('response',r=>{if(r.url().includes('/assets/')&&!r.ok())assets.push(r.status());});
   p.on('console',m=>{if(m.type()==='error'&&/Content Security Policy|Refused to/.test(m.text()))csp.push(m.text());});
  });return ctx;
 }
 const ctxA=await context({width:1440,height:1000});const page=await ctxA.newPage();
 const suffix=crypto.randomBytes(5).toString('hex');
 const email='browser-'+suffix+'@example.test';const password='Browser-fixture-'+crypto.randomBytes(16).toString('hex');secrets.push(password);
 let org,keySecret,rotatedSecret;
 try{
  await check('browser registration, email verification and authenticator enrollment',async()=>{
   const response=await page.goto(BASE);assert.equal(response.status(),200);
   assert.ok(response.headers()['content-security-policy'].includes("script-src 'self'"));
   await visible(page.getByRole('heading',{name:'Start building with Azums'}));
   await page.getByLabel('Your name').fill('Cedar Builder');await page.getByLabel('Work email').fill(email);await page.getByLabel('Password',{exact:true}).fill(password);
   await page.getByRole('button',{name:'Create your account'}).click();
   await visible(page.getByRole('heading',{name:'Verify your email'}));
   const token=mailbox(email);await page.getByLabel('Email verification token').fill(token);await page.getByRole('button',{name:'Verify email'}).click();
   await visible(page.getByRole('heading',{name:'Secure your account'}));await page.getByRole('button',{name:'Set up authenticator'}).click();
   await visible(page.locator('#setup-secret'));const seed=(await page.locator('#setup-secret').textContent()).trim();secrets.push(seed);
   await page.getByLabel('Authenticator code',{exact:true}).fill(otp(seed));await page.getByRole('button',{name:'Confirm and continue'}).click();
   await visible(page.getByRole('heading',{name:'Save your recovery codes'}));
   const recovery=await page.locator('#recovery-codes span').allTextContents();assert.equal(recovery.length,8);secrets.push(...recovery);
   await page.getByRole('button',{name:'I’ve saved my codes'}).click();await visible(page.getByRole('heading',{name:'Your first workspace'}));
   await page.getByLabel('Organization name').fill('Cedar Labs');await page.getByRole('button',{name:'Create sandbox workspace'}).click();
   await visible(page.getByRole('heading',{name:'Workspace overview'}));
   const me=await (await ctxA.request.get(BASE+'/v1/auth/me')).json();org=me.organizations.find(o=>o.name==='Cedar Labs').id;
   assert.equal(await page.locator('#setup-secret').count(),0);assert.equal(await page.locator('#recovery-codes').count(),0);
   const cookies=await ctxA.cookies();const session=cookies.find(c=>c.name==='azums_session');assert.ok(session.httpOnly&&session.sameSite==='Strict');
   assert.ok(!(await page.evaluate(()=>document.cookie)).includes('azums_session'));
  });
  await check('scoped key creation, one-time display, clipboard-independent dismissal and rotation',async()=>{
   await page.locator('[data-new-key]').first().click();await page.getByLabel('Key name').fill('Browser integration');
   await page.getByLabel('jobs:read',{exact:true}).check();await page.getByLabel('jobs:write',{exact:true}).check();
   await page.getByRole('button',{name:'Create sandbox key',exact:true}).click();await visible(page.locator('#key-secret'));
   keySecret=(await page.locator('#key-secret').textContent()).trim();secrets.push(keySecret);
   await page.getByRole('button',{name:'I’ve saved it'}).click();
   assert.ok(!(await page.locator('body').textContent()).includes(keySecret));
   await page.locator('nav').getByRole('button',{name:/API credentials/}).click();await visible(page.getByRole('heading',{name:'API credentials'}));
   await page.getByRole('button',{name:'Rotate',exact:true}).first().click();await visible(page.locator('#key-secret'));
   rotatedSecret=(await page.locator('#key-secret').textContent()).trim();secrets.push(rotatedSecret);assert.ok(keySecret!==rotatedSecret,'rotation returned the same credential (value omitted)');
   await page.getByRole('button',{name:'I’ve saved it'}).click();
   assert.equal((await ctxA.request.get(BASE+'/v1/organizations/'+org,{headers:{Authorization:'Bearer '+keySecret}})).status(),401);
   assert.equal((await ctxA.request.get(BASE+'/v1/organizations/'+org,{headers:{Authorization:'Bearer '+rotatedSecret}})).status(),200);
   assert.equal(await page.evaluate(()=>localStorage.length+sessionStorage.length),0);
  });
  const ctxB=await context({width:1440,height:1000});const other=await ctxB.newPage();
  const auditor=fixtures.auditor;const recovery=auditor.recovery.shift();secrets.push(auditor.password,auditor.seed,recovery,...auditor.recovery);
  fs.writeFileSync(fixturePath,JSON.stringify(fixtures,null,2));
  await check('second browser account login with MFA and cross-organization UI/API isolation',async()=>{
   await other.goto(BASE);await other.getByRole('button',{name:'Sign in',exact:true}).click();
   await other.getByLabel('Work email').fill(auditor.email);await other.getByLabel('Password',{exact:true}).fill(auditor.password);await other.getByRole('button',{name:'Continue',exact:false}).click();
   await visible(other.getByRole('heading',{name:'Verify it’s you'}));await other.getByRole('button',{name:'Use a recovery code'}).click();
   await other.getByLabel('Recovery code',{exact:true}).fill(recovery);await other.getByRole('button',{name:'Open workspace'}).click();
   await visible(other.getByRole('heading',{name:'Workspace overview'}));
   const options=await other.locator('#org-switch option').evaluateAll(items=>items.map(item=>item.value));assert.ok(!options.includes(org));
   assert.equal((await ctxB.request.get(BASE+'/v1/organizations/'+org)).status(),404);
   assert.equal((await ctxA.request.get(BASE+'/v1/organizations/'+fixtures.org_a)).status(),404);
   assert.equal(await other.locator('nav').getByRole('button',{name:/API credentials/}).count(),0);
   assert.equal(await other.locator('[data-new-key]').count(),0);
  });
  await check('team invitation, explicit recipient acceptance and read-only auditor controls',async()=>{
   await page.locator('nav').getByRole('button',{name:'Team & access'}).click();await page.getByRole('button',{name:'Invite member'}).click();
   await page.getByLabel('Email address').fill(auditor.email);await page.getByLabel('Workspace role').selectOption('auditor');await page.getByRole('button',{name:'Create invitation'}).click();
   await page.waitForFunction(()=>!document.querySelector('.modal-backdrop'));
   const token=mailbox(auditor.email);
   await other.locator('nav').getByRole('button',{name:'Team & access'}).click();await other.getByRole('button',{name:'Accept invitation'}).click();
   await other.getByLabel('Invitation token').fill(token);await other.getByRole('button',{name:'Join organization'}).click();
   await other.locator('#org-switch option[value="'+org+'"]').waitFor({state:'attached'});await other.getByLabel('Organization',{exact:true}).selectOption(org);
   await visible(other.getByRole('heading',{name:'Workspace overview'}));
   assert.equal(await other.locator('[data-new-key]').count(),0);
   assert.equal((await ctxB.request.post(BASE+'/v1/organizations/'+org+'/keys',{headers:{'X-Azums-CSRF':'1'},data:{name:'Forbidden browser key',scopes:['organization:read'],environment:'sandbox',expires_in_seconds:60}})).status(),403);
   await page.reload();await visible(page.getByRole('heading',{name:'Workspace overview'}));
   await page.locator('nav').getByRole('button',{name:'Team & access'}).click();await visible(page.getByText(auditor.email,{exact:true}));
  });
  await check('USDT sandbox diagnostic completes through the dashboard',async()=>{
   await page.locator('nav').getByRole('button',{name:'Sandbox activity'}).click();await page.getByRole('button',{name:'Run diagnostic',exact:false}).click();
   await page.locator('#diagnostic-form select[name=pair]').selectOption('solana:USDT');await page.getByRole('button',{name:'Run diagnostic',exact:true}).click();
   await page.waitForFunction(()=>document.querySelector('td .status.completed'),null,{timeout:20000});
   assert.ok((await page.locator('tbody').textContent()).includes('USDT'));
  });
  const out=path.resolve(ROOT,process.env.AZUMS_EVIDENCE_DIRECTORY||'evidence/m07');assert.ok(!path.relative(ROOT,out).startsWith('..')&&!path.isAbsolute(path.relative(ROOT,out)),'evidence must remain inside workspace');fs.mkdirSync(out,{recursive:true});
  await check('responsive desktop and mobile layouts, CSP and zero unhandled application errors',async()=>{
   await page.locator('nav').getByRole('button',{name:'Overview',exact:true}).click();
   await visible(page.getByRole('heading',{name:'Workspace overview'}));await page.screenshot({path:path.join(out,'dashboard-desktop.png'),fullPage:true});
   await page.setViewportSize({width:390,height:844});await sleep(200);
   await visible(page.getByLabel('Organization',{exact:true}));await visible(page.locator('#mobile-logout'));
   const dimensions=await page.evaluate(()=>({width:innerWidth,scroll:document.documentElement.scrollWidth}));assert.ok(dimensions.scroll<=dimensions.width,'mobile page has horizontal overflow');
   await page.screenshot({path:path.join(out,'dashboard-mobile.png'),fullPage:true});
   assert.equal(errors.length,0,'unhandled application JavaScript error');assert.equal(assets.length,0,'dashboard asset failed');assert.equal(csp.length,0,'dashboard CSP violation');
   for(const secret of secrets){assert.ok(!(await page.locator('body').textContent()).includes(secret),'secret remained in dashboard DOM');}
  });
  fs.writeFileSync(path.join(out,'browser-checks.json'),JSON.stringify({milestone:'M07',checked_at_utc:new Date().toISOString(),browser:'Chromium via Playwright 1.58.2',scope:'local desktop/mobile onboarding and cross-tenant UI',checks:CHECKS,unhandled_application_errors:errors.length,csp_errors:csp.length,credentials_recorded:false,mainnet_enabled:false},null,2)+'\n');
  console.log('M07 browser: '+CHECKS.length+' check groups PASS; no credentials printed.');
 }finally{for(const ctx of contexts)await ctx.close();await browser.close();}
})().catch(e=>{let message=e.stack||String(e);for(const value of secrets)if(value)message=message.split(value).join('[redacted]');console.error('Browser verification failed:',message);process.exitCode=1;});
