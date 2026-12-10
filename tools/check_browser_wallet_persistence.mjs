/** Real headless Chrome IndexedDB/WebCrypto test; no service/provider credentials. */
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
const root = resolve(import.meta.dirname, '..');
const require = createRequire(join(root, 'apps/web/package.json'));
const ts = require('typescript');
const source = readFileSync(join(root, 'apps/web/src/lib/wallet-browser-key.ts'), 'utf8');
const moduleJs = ts.transpileModule(source, {compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText;
const folder=join(root,'.local/rsg02','browser-key-chrome-'+Date.now()); mkdirSync(folder,{recursive:true});
const browser=['C:/Program Files (x86)/Google/Chrome/Application/chrome.exe','C:/Program Files/Google/Chrome/Application/chrome.exe'].find(existsSync);
if(!browser)throw Error('Installed Chrome required');
const script=String.raw`
import {ensureWalletBrowserKey,getWalletBrowserKey,signWalletBody,restoreWalletBrowserKey} from '/key.js';
const scope={origin:location.origin,userId:'11111111-1111-4111-8111-111111111111',organizationId:'22222222-2222-4222-8222-222222222222',enrollmentId:'33333333-3333-4333-8333-333333333333'};
const phrase='isolated browser proof phrase 2026'; const facts=[];
const check=(value,label)=>{if(!value)throw Error(label);facts.push(label)};
async function verify(proof,body){const bytes=Uint8Array.from(proof.public_key.match(/../g),x=>parseInt(x,16));const key=await crypto.subtle.importKey('raw',bytes,{name:'ECDSA',namedCurve:'P-256'},false,['verify']);const sig=Uint8Array.from(atob(proof.signature.replaceAll('-','+').replaceAll('_','/')),c=>c.charCodeAt(0));return crypto.subtle.verify({name:'ECDSA',hash:'SHA-256'},key,sig,new TextEncoder().encode(body))}
try{
 if(!sessionStorage.getItem('fixture-phase')){
  const [a,b]=await Promise.all([ensureWalletBrowserKey(scope,phrase),ensureWalletBrowserKey(scope,phrase)]);
  check(a.public_key===b.public_key,'concurrent transactions retain one key');check(a.reused!==b.reused,'only one concurrent insertion wins');
  sessionStorage.setItem('fixture-phase',JSON.stringify({public:a.public_key,backup:a.encrypted_backup,facts}));location.reload();
 }else{
  const first=JSON.parse(sessionStorage.getItem('fixture-phase')); facts.push(...first.facts);
  const current=await getWalletBrowserKey(scope);check(current.public_key===first.public,'actual page reload preserves same IndexedDB key');
  const proof=await signWalletBody(scope,'exact customer request');check(await verify(proof,'exact customer request'),'stored private key signs and verifies after reload');check(!(await verify(proof,'substituted request')),'signature rejects altered request');
  const db=await new Promise((yes,no)=>{const r=indexedDB.open('azums-customer-wallet-keys-v1');r.onsuccess=()=>yes(r.result);r.onerror=()=>no(r.error)});
  const records=await new Promise((yes,no)=>{const t=db.transaction('keys','readonly');const r=t.objectStore('keys').getAll();t.oncomplete=()=>yes(r.result);t.onerror=()=>no(t.error)});db.close();
  check(records.length===1&&!records[0].privateKey.extractable,'IndexedDB holds one nonextractable CryptoKey');
  let denied=false;try{await crypto.subtle.exportKey('pkcs8',records[0].privateKey)}catch{denied=true}check(denied,'persisted private key export denied');
  const foreign={...scope,organizationId:'44444444-4444-4444-8444-444444444444'};check((await getWalletBrowserKey(foreign))===undefined,'other tenant cannot load key');
  denied=false;try{await restoreWalletBrowserKey(foreign,first.public,first.backup,phrase)}catch{denied=true}check(denied,'backup cannot be transplanted to another tenant');
  await new Promise((yes,no)=>{const r=indexedDB.deleteDatabase('azums-customer-wallet-keys-v1');r.onsuccess=yes;r.onerror=()=>no(r.error);r.onblocked=()=>no(Error('unexpected open database'))});
  check((await getWalletBrowserKey(scope))===undefined,'simulated local key loss leaves no key');
  denied=false;try{await restoreWalletBrowserKey(scope,first.public,first.backup,'incorrect local passphrase')}catch{denied=true}check(denied,'wrong passphrase cannot recover key');
  const restored=await restoreWalletBrowserKey(scope,first.public,first.backup,phrase);check(restored.public_key===first.public,'encrypted backup restores original identity');
  check(await verify(await signWalletBody(scope,'after recovery'),'after recovery'),'restored key signs successfully');
  await fetch('/result',{method:'POST',body:JSON.stringify({status:'PASS_REAL_CHROME_KEY_PERSISTENCE',checks:facts,provider_requests:0,persisted_private_key_exportable:false})});
 }
}catch(error){await fetch('/result',{method:'POST',body:JSON.stringify({status:'FAIL_REAL_CHROME_KEY_PERSISTENCE',checks:facts,error:String(error)})})}
`;
let finish;
const done=new Promise(resolve=>{finish=resolve});
const server=createServer((req,res)=>{
 if(req.method==='POST'&&req.url==='/result'){
  let body='';req.on('data',part=>{body+=part;if(body.length>16384)req.destroy()});req.on('end',()=>{try{const result=JSON.parse(body);res.end('ok');finish(result)}catch{res.writeHead(400).end()}});return;
 }
 if(req.url==='/key.js'){res.setHeader('content-type','text/javascript');res.end(moduleJs);return}
 if(req.url==='/'){res.setHeader('content-type','text/html');res.end('<!doctype html><title>Isolated wallet persistence proof</title><script type="module">'+script+'</script>');return}
 res.writeHead(404).end();
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
let child;
let timer;
try{
 const url='http://127.0.0.1:'+server.address().port+'/';
 child=spawn(browser,['--headless=new','--disable-gpu','--disable-background-networking','--no-first-run','--no-default-browser-check','--user-data-dir='+join(folder,'chrome-profile'),url],{windowsHide:true,stdio:'ignore'});
 child.on('error',e=>finish({status:'FAIL_REAL_CHROME_KEY_PERSISTENCE',error:e.message}));
 const result=await Promise.race([done,new Promise(resolve=>{timer=setTimeout(()=>resolve({status:'NOT_TESTED_CHROME_TIMEOUT'}),90000)})]);
 result.module_sha256=createHash('sha256').update(source).digest('hex');
 writeFileSync(join(folder,'result.json'),JSON.stringify(result,null,2));
 console.log(JSON.stringify({status:result.status,checks:result.checks?.length??0,folder}));
 if(result.status!=='PASS_REAL_CHROME_KEY_PERSISTENCE')process.exitCode=1;
}finally{clearTimeout(timer);child?.kill();server.closeAllConnections();server.close()}
