import { test } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { once } from 'node:events';
import { createWebsiteServer, publicWebsitePath } from './website-server.mjs';

test('only public site, documentation and hashed assets are exposed',()=>{
  for(const path of ['/','/site','/site/products/wallets','/site/solutions/fintech','/site/contact','/site/pricing','/docs','/developers','/azums-mark.svg','/openapi.json','/sdk/azums-sdk.zip','/assets/app.index-hash.js'])assert.equal(publicWebsitePath(path),true);
  for(const path of ['/internal','/internal/enforcement','/v1/internal/session','/site/../internal','/app','/app/wallets','/v1/auth/me','/v1/checkout/token','/checkout/token','/admin','/legacy','/jobs','/health/ready','/sdk/secret','/assets/../v1/auth/me'])assert.equal(publicWebsitePath(path),false);
});
test('public deployment never forwards credentials or mutations to its renderer',async()=>{
  const received=[];
  const renderer=http.createServer((req,res)=>{received.push({headers:req.headers,url:req.url});res.writeHead(200,{'content-type':'text/html','set-cookie':'not-for-public=1'});res.end('<html><script>window.publicPage=true;</script>Azums</html>');});
  renderer.listen(0,'127.0.0.1');await once(renderer,'listening');
  const server=createWebsiteServer({origin:'https://azums.example',port:0,rendererPort:renderer.address().port});server.listen(0,'127.0.0.1');await once(server,'listening');
  async function request(path, method='GET', extra={}){return new Promise((resolve,reject)=>{const req=http.request({hostname:'127.0.0.1',port:server.address().port,path,method,headers:{host:'azums.example',...extra}},res=>{const parts=[];res.on('data',p=>parts.push(p));res.on('end',()=>resolve({status:res.statusCode,headers:res.headers,body:Buffer.concat(parts).toString()}));});req.on('error',reject);req.end();});}
  try{
    const good=await request('/?tracking=discarded','GET',{cookie:'demo=1',authorization:'demo'});assert.equal(good.status,200);assert.ok(good.headers['content-security-policy'].includes("sha256-"));assert.equal(good.headers['set-cookie'],undefined);assert.equal(received[0].headers.cookie,undefined);assert.equal(received[0].headers.authorization,undefined);assert.equal(received[0].url,'/');
    assert.equal(good.headers['cache-control'],'no-store, no-transform');
    assert.equal((await request('/v1/auth/me')).status,404);assert.equal((await request('/app')).status,404);assert.equal((await request('/','POST')).status,405);assert.equal((await request('/','GET',{host:'invalid.example'})).status,400);assert.equal(received.length,1);
  }finally{await Promise.all([new Promise(r=>server.close(r)),new Promise(r=>renderer.close(r))]);}
});
