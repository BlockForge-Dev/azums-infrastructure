// Presentation only. Caddy sends /v1 directly to Rust, never through this process.
import http from 'node:http';
import { pathToFileURL } from 'node:url';
import { htmlCsp } from './frontend-html-policy.mjs';

export function applicationPath(path) {
  return ['/', '/app', '/app/', '/site', '/pricing', '/docs', '/developers', '/azums-mark.svg', '/favicon.ico', '/robots.txt'].includes(path)
    || /^\/app\/[a-z][a-z0-9-]*$/.test(path)
    || /^\/(?:checkout|pay)\/[a-zA-Z0-9_-]{1,256}$/.test(path)
    || /^\/site\/(?:products(?:\/[a-z0-9-]+)?|solutions(?:\/[a-z0-9-]+)?|developers|pricing|security|faq|contact|legal)\/?$/.test(path)
    || /^\/internal(?:\/[a-z][a-z0-9-]*)?\/?$/.test(path)
    || /^\/assets\/[A-Za-z0-9_.+-]+\.(?:js|css|svg|png|webp|woff2?)$/.test(path);
}
export function createHostedRenderer({origin, rendererHost='web', rendererPort=3000}) {
  const url = new URL(origin);
  if (url.origin !== origin || url.protocol !== 'https:' || url.username || url.password || !url.hostname.includes('.')) throw Error('Exact HTTPS application origin required');
  if (!['127.0.0.1','web'].includes(rendererHost) || !Number.isInteger(rendererPort) || rendererPort < 1 || rendererPort > 65535) throw Error('Fixed private renderer required');
  return http.createServer((req,res)=>{
    const finish = status => {res.writeHead(status,{'content-type':'text/plain; charset=utf-8','cache-control':'no-store, no-transform','referrer-policy':'no-referrer'});res.end(status===404?'Not found':'Request unavailable');};
    if(req.headers.host!==url.host || !req.url?.startsWith('/') || req.url.startsWith('//'))return finish(400);
    if(!['GET','HEAD'].includes(req.method))return finish(405);
    let requested;try{requested=new URL(req.url,origin);}catch{return finish(400);}
    if(requested.pathname==='/'){res.writeHead(302,{location:'/app','cache-control':'no-store, no-transform'});return res.end();}
    if(!applicationPath(requested.pathname))return finish(404);
    // No session, auth, forwarding headers, request body or query reaches SSR.
    const upstream=http.request({host:rendererHost,port:rendererPort,method:req.method,path:requested.pathname,headers:{host:url.host,accept:req.headers.accept||'*/*','accept-encoding':'identity'},timeout:20000},response=>{
      const headers={...response.headers,'cache-control':'no-store, no-transform','referrer-policy':'no-referrer','x-content-type-options':'nosniff','x-frame-options':'DENY'};
      for(const name of ['connection','transfer-encoding','set-cookie'])delete headers[name];
      if((headers['content-type']||'').includes('text/html') && req.method!=='HEAD'){
        const chunks=[];let size=0;
        response.on('data',chunk=>{size+=chunk.length;if(size>8*1024*1024){upstream.destroy();res.destroy();}else chunks.push(chunk);});
        response.on('end',()=>{if(res.destroyed)return;const body=Buffer.concat(chunks);headers['content-security-policy']=htmlCsp(body.toString('utf8'));headers['content-length']=String(body.length);res.writeHead(response.statusCode,headers);res.end(body);});
      }else{res.writeHead(response.statusCode,headers);response.pipe(res);}
      response.on('error',()=>res.destroy());
    });
    upstream.on('timeout',()=>upstream.destroy());upstream.on('error',()=>{if(!res.headersSent)finish(502);else res.destroy();});
    req.on('aborted',()=>upstream.destroy());upstream.end();
  });
}
if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href){
  const server=createHostedRenderer({origin:process.env['AZUMS_HOSTED_ORIGIN'] || process.env['AZUMS_HOSTED_SANDBOX_ORIGIN']});
  server.listen(8080,'0.0.0.0',()=>console.log('Azums presentation ready; no API upstream or credentials.'));
  for(const signal of ['SIGINT','SIGTERM'])process.on(signal,()=>server.close(()=>process.exit(0)));
}
