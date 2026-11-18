// Public website gateway. There is deliberately no Rust/API upstream here.
import http from 'node:http';
import { pathToFileURL } from 'node:url';
import { readFile } from 'node:fs/promises';
import { htmlCsp } from './frontend-html-policy.mjs';

export function publicWebsitePath(path) {
  return ['/', '/site', '/pricing', '/docs', '/developers', '/azums-mark.svg', '/favicon.ico', '/robots.txt', '/openapi.json', '/sdk/azums-sdk.zip'].includes(path)
    || /^\/site\/(?:products(?:\/[a-z0-9-]+)?|solutions(?:\/[a-z0-9-]+)?|developers|pricing|security|faq|contact|legal)\/?$/.test(path)
    || /^\/assets\/[A-Za-z0-9_.+-]+\.(?:js|css|svg|png|webp|woff2?)$/.test(path);
}
export function createWebsiteServer({ origin, port, rendererPort, rendererHost = '127.0.0.1' }) {
  const parsed = new URL(origin);
  if (!['http:', 'https:'].includes(parsed.protocol) || parsed.username || parsed.password || parsed.pathname !== '/' || parsed.search || parsed.hash) throw Error('A single website origin is required');
  if (!['127.0.0.1','web'].includes(rendererHost) || !Number.isInteger(rendererPort) || rendererPort < 1 || rendererPort > 65535) throw Error('Invalid fixed renderer');
  return http.createServer((req, res) => {
    const finish = status => { res.writeHead(status, {'content-type':'text/plain; charset=utf-8','cache-control':'no-store, no-transform','referrer-policy':'no-referrer'}); res.end(status === 404 ? 'Not found' : 'Request unavailable'); };
    if (req.headers.host !== parsed.host || !req.url?.startsWith('/') || req.url.startsWith('//')) return finish(400);
    if (!['GET','HEAD'].includes(req.method)) return finish(405);
    let url;
    try { url = new URL(req.url, origin); } catch { return finish(400); }
    if (!publicWebsitePath(url.pathname)) return finish(404);
    // These unchanged Rust contract/SDK bytes are copied after the renderer
    // build, so serve them here rather than relying on Nitro's asset manifest.
    const document = {
      '/openapi.json': {file:new URL('../.output/public/openapi.json',import.meta.url),mime:'application/json'},
      '/sdk/azums-sdk.zip': {file:new URL('../.output/public/sdk/azums-sdk.zip',import.meta.url),mime:'application/zip'},
    }[url.pathname];
    if(document){
      readFile(document.file).then(bytes=>{res.writeHead(200,{'content-type':document.mime,'content-length':String(bytes.length),'cache-control':'no-store, no-transform','referrer-policy':'no-referrer','x-content-type-options':'nosniff'});res.end(req.method==='HEAD'?undefined:bytes);}).catch(()=>finish(503));
      return;
    }
    // No cookies, Authorization, forwarding headers, request bodies or URL query
    // parameters reach the renderer. Public form POSTs are routed separately
    // by trusted Caddy ingress to the existing Rust API.
    const upstream = http.request({host:rendererHost,port:rendererPort,method:req.method,path:url.pathname,headers:{host:parsed.host,accept:req.headers.accept || '*/*','accept-encoding':'identity'},timeout:20000}, response => {
      // Preserve HTML and exact downloads through the CDN, including the
      // email links and the script bytes covered by the hydration CSP.
      const headers = {...response.headers,'cache-control':'no-store, no-transform','referrer-policy':'no-referrer','x-content-type-options':'nosniff','x-frame-options':'DENY'};
      for (const name of ['connection','transfer-encoding','set-cookie']) delete headers[name];
      if ((headers['content-type'] || '').includes('text/html') && req.method !== 'HEAD') {
        const chunks=[];let size=0;
        response.on('data', chunk => { size+=chunk.length; if(size>8*1024*1024){upstream.destroy();res.destroy();}else chunks.push(chunk); });
        response.on('end',()=>{if(res.destroyed)return;const body=Buffer.concat(chunks);headers['content-security-policy']=htmlCsp(body.toString('utf8'));headers['content-length']=String(body.length);res.writeHead(response.statusCode,headers);res.end(body);});
      } else {res.writeHead(response.statusCode,headers);response.pipe(res);}
      response.on('error',()=>res.destroy());
    });
    upstream.on('timeout',()=>upstream.destroy());
    upstream.on('error',()=>{if(!res.headersSent)finish(502);else res.destroy();});
    req.on('aborted',()=>upstream.destroy());
    upstream.end();
  });
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const port=Number(process.env['AZUMS_WEBSITE_PORT'] || 8080);
  const server=createWebsiteServer({origin:process.env['AZUMS_WEBSITE_ORIGIN'],port,rendererPort:Number(process.env['AZUMS_RENDERER_PORT'] || 3000),rendererHost:process.env['AZUMS_RENDERER_HOST'] || 'web'});
  server.listen(port,process.env['AZUMS_WEBSITE_BIND'] || '0.0.0.0',()=>console.log('Azums public website ready; application APIs are unavailable on this deployment.'));
  for(const signal of ['SIGTERM','SIGINT'])process.on(signal,()=>server.close(()=>process.exit(0)));
}
