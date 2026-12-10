// Execute inside the candidate image with --network none; never contacts APIs.
import { spawn } from 'node:child_process';
import http from 'node:http';
import { createHostedRenderer } from '/app/tools/hosted-renderer.mjs';
const renderer=spawn(process.execPath,['.output/server/index.mjs'],{
  cwd:'/app',env:{...process.env,HOST:'127.0.0.1',PORT:'3010',NITRO_HOST:'127.0.0.1',NITRO_PORT:'3010'},stdio:'ignore',
});
const origin='https://staging.getazums.com';
const proxy=createHostedRenderer({origin,rendererHost:'127.0.0.1',rendererPort:3010});
const checks=[];
try {
  let ready=false;
  for(let i=0;i<80;i++){
    try{const r=await fetch('http://127.0.0.1:3010/site');if(r.status===200){ready=true;break}}catch{}
    await new Promise(r=>setTimeout(r,250));
  }
  if(!ready)throw Error('Compiled Linux presentation did not start');
  await new Promise(r=>proxy.listen(8080,'127.0.0.1',r));
  // Node fetch rewrites Host; use the actual ingress wire for this boundary test.
  const request=(path,{headers={},method='GET'}={})=>new Promise((resolve,reject)=>{
    const req=http.request({host:'127.0.0.1',port:8080,path,method,headers},res=>{
      const chunks=[];res.on('data',c=>chunks.push(c));res.on('error',reject);
      res.on('end',()=>resolve({status:res.statusCode,headers:new Headers(Object.fromEntries(Object.entries(res.headers).filter(([,v])=>typeof v==='string'))),text:async()=>Buffer.concat(chunks).toString('utf8')}));
    });req.on('error',reject);req.end();
  });
  const get=(path,extra={})=>request(path,{headers:{host:'staging.getazums.com',...extra}});
  for(const path of ['/site','/app','/internal']){
    const response=await get(path,{'cookie':'rsg02-canary=not-a-real-session','authorization':'Bearer rsg02-not-a-real-key'});
    const html=await response.text();
    if(response.status!==200 || !html.toLowerCase().includes('azums'))throw Error('Candidate route unavailable: '+JSON.stringify({path,status:response.status,location:response.headers.get('location'),body:html.slice(0,100)}));
    if(response.headers.has('set-cookie') || !response.headers.get('content-security-policy')?.includes('sha256-'))throw Error('Presentation boundary headers missing');
    if(html.includes('rsg02-canary=') || html.includes('Bearer rsg02-not-a-real-key'))throw Error('Request credentials leaked into SSR');
    checks.push({path,status:response.status,csp:true,request_credentials_reflected:false});
    if(path==='/site'){
      const asset=html.match(/(?:href|src)="(\/assets\/[^"?]+\.(?:css|js))"/);
      if(!asset || (await get(asset[1])).status!==200)throw Error('Compiled asset did not load');
      checks.push({check:'compiled_asset_delivery',status:200});
    }
  }
  if((await get('/v1/auth/me')).status!==404)throw Error('Presentation acquired an API route');
  if((await request('/site',{headers:{host:'wrong.invalid'}})).status!==400)throw Error('Wrong Host accepted');
  if((await request('/site',{method:'POST',headers:{host:'staging.getazums.com'}})).status!==405)throw Error('Mutation method accepted');
  console.log(JSON.stringify({status:'PASS_ISOLATED_LINUX_PRESENTATION_RUNTIME',checks,network:'none',provider_requests:0,backend_authority:false,public_admin_exposure_tested:false}));
}finally{
  proxy.closeAllConnections();await new Promise(r=>proxy.close(r));renderer.kill('SIGTERM');
}
