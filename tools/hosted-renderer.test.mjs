import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { once } from 'node:events';
import { createHostedRenderer, applicationPath } from './hosted-renderer.mjs';

test('presentation exposes screens and immutable assets, not privileged routes',()=>{
  for(const path of ['/','/pricing','/app','/app/wallets','/site/products/wallets','/site/contact','/site/pricing','/internal','/internal/enforcement','/checkout/backend_token','/assets/index-x.js'])assert.equal(applicationPath(path),true);
  for(const path of ['/v1/auth/me','/v1/internal/session','/site/../admin','/internal/enforcement/execute','/admin','/health/live','/legacy','/.env','/assets/../.env'])assert.equal(applicationPath(path),false);
});
test('presentation cannot pass credentials, query strings, bodies or cookies to SSR',async t=>{
  let seen;
  const renderer=http.createServer((req,res)=>{seen={headers:req.headers,url:req.url};res.writeHead(200,{'content-type':'text/html','set-cookie':'invalid=1'});res.end('<html><script>window.test=1</script></html>');});
  renderer.listen(0,'127.0.0.1');await once(renderer,'listening');t.after(()=>renderer.close());
  const gateway=createHostedRenderer({origin:'https://app.getazums.com',rendererHost:'127.0.0.1',rendererPort:renderer.address().port});
  gateway.listen(0,'127.0.0.1');await once(gateway,'listening');t.after(()=>gateway.close());
  const request=(path,method='GET')=>new Promise((resolve,reject)=>{http.request({host:'127.0.0.1',port:gateway.address().port,path,method,headers:{host:'app.getazums.com',cookie:'secret=fixture',authorization:'Bearer fixture','x-azums-client-ip':'198.51.100.1'}},res=>{let body='';res.on('data',c=>body+=c);res.on('end',()=>resolve({status:res.statusCode,headers:res.headers,body}));}).on('error',reject).end();});
  const response=await request('/app?token=never-forward');
  assert.equal(response.status,200);assert.equal(seen.url,'/app');
  for(const header of ['cookie','authorization','x-azums-client-ip'])assert.equal(seen.headers[header],undefined);
  assert.equal(response.headers['set-cookie'],undefined);
  assert.match(response.headers['content-security-policy'],/sha256-/);
  assert.equal(response.headers['cache-control'],'no-store, no-transform');
  assert.equal((await request('/v1/auth/me')).status,404);
  assert.equal((await request('/app','POST')).status,405);
});
