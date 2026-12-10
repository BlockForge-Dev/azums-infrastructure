/* Actual built public pages on loopback. External and API requests blocked. */
const path=require('node:path'),fs=require('node:fs'),assert=require('node:assert/strict');
const root=path.resolve(__dirname,'../../../..');
const {chromium}=require(path.join(root,'.local/qa/node_modules/playwright'));
const base=process.argv[2],out=path.resolve(process.argv[3]);
assert(new URL(base).hostname==='127.0.0.1');assert(out.startsWith(path.join(root,'.local/strategy')+path.sep));fs.mkdirSync(out,{recursive:true});
(async()=>{
 const browser=await chromium.launch({headless:true});const external=[],errors=[],screens=[];
 try{
  for(const [name,size] of [['desktop',{width:1440,height:1000}],['mobile',{width:390,height:844}]]){
   const ctx=await browser.newContext({viewport:size,reducedMotion:'reduce'});
   await ctx.route('**/*',route=>{const u=new URL(route.request().url());if(u.origin!==base){external.push(u.origin);return route.abort();}if(u.pathname.startsWith('/v1/')||u.pathname==='/openapi.json')return route.abort();return route.continue();});
   const page=await ctx.newPage();page.on('pageerror',e=>errors.push(e.name));
   for(const [slug,url,heading] of [['home','/site','Stablecoin infrastructure.'],['marketplace','/site/solutions/marketplaces','Collect from buyers. Pay sellers. Prove it.'],['fintech','/site/solutions/fintech','Connect wallets, deposits and payments with financial controls.']]){
    const response=await page.goto(base+url,{waitUntil:'networkidle'});assert.equal(response.status(),200);
    await page.getByRole('heading',{level:1}).waitFor();assert((await page.locator('h1').innerText()).replace(/\s+/g,' ').includes(heading));
    const overflow=await page.evaluate(()=>document.documentElement.scrollWidth>window.innerWidth+1);assert(!overflow,'horizontal overflow '+name+' '+slug);
    const file=name+'-'+slug+'.png';await page.screenshot({path:path.join(out,file),fullPage:true});screens.push({name:name+'-'+slug,file});
   }
   await ctx.close();
  }
  assert.equal(external.length,0);assert.equal(errors.length,0);
  fs.writeFileSync(path.join(out,'validation.json'),JSON.stringify({status:'PASS_LOCAL_BUILT_PUBLIC_UI',screens,external_requests:external,script_errors:errors,api_requests_blocked:true,hosted_or_customer_auth_tested:false,financial_execution_tested:false},null,2)+'\n');
  console.log('PASS six actual local built public-page screenshots');
 }finally{await browser.close();}
})().catch(e=>{console.error(e.name+': '+e.message);process.exitCode=1;});
