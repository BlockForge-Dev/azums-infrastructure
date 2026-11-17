import http from 'node:http';
import { htmlCsp } from './frontend-html-policy.mjs';
import { pathToFileURL } from 'node:url';

const port = Number(process.env.AZUMS_GATEWAY_PORT || 18080);
const apiPort = Number(process.env.AZUMS_FRONTEND_API_PORT || 18083);
const webPort = Number(process.env.AZUMS_FRONTEND_WEB_PORT || 18150);
if (![[18080,18083,18150],[18090,18093,18160]].some(tuple => tuple[0] === port && tuple[1] === apiPort && tuple[2] === webPort)) throw Error('Only isolated local/sandbox port sets are allowed');
const legacyAssets = new Set(['/assets/app.js','/assets/app.css','/assets/checkout.js','/assets/checkout.css','/assets/public.css','/assets/website.js','/assets/developer.js']);
export function rustPath(path) { return /^\/(v1(?:\/|$)|openapi\.json$|sdk(?:\/|$)|health(?:\/|$)|jobs(?:\/|$)|diagnostics(?:\/|$))/.test(path) || path === '/legacy' || legacyAssets.has(path); }
export { htmlCsp };

export function createGateway() { return http.createServer((req, res) => {
  if (![ `127.0.0.1:${port}`, `localhost:${port}` ].includes(req.headers.host)) { res.writeHead(400).end(); return; }
  let url;
  try { url = new URL(req.url, `http://127.0.0.1:${port}`); }
  catch { res.writeHead(400).end(); return; }
  if (req.url.startsWith('//') || url.origin !== `http://127.0.0.1:${port}`) { res.writeHead(400).end(); return; }
  const backend = rustPath(url.pathname);
  // Unknown privileged surfaces never become a React catch-all.
  if (/^\/(admin|operator)(?:\/|$)/.test(url.pathname)) { res.writeHead(404).end(); return; }
  if (!backend && !['GET','HEAD'].includes(req.method)) { res.writeHead(405).end(); return; }
  const headers = { ...req.headers };
  for (const name of ['connection','proxy-authorization','proxy-authenticate','forwarded','x-forwarded-for','x-forwarded-host','x-forwarded-proto','upgrade']) delete headers[name];
  // Origin, Cookie, CSRF and environment are forwarded unchanged. No elevated credential.
  headers.host = `127.0.0.1:${backend ? apiPort : webPort}`;
  if (!backend) { delete headers.cookie; delete headers.authorization; delete headers['x-azums-csrf']; delete headers['x-azums-environment']; }
  headers['accept-encoding'] = 'identity';
  const upstream = http.request({ host:'127.0.0.1', port:backend ? apiPort : webPort, method:req.method, path:url.pathname === '/legacy' ? '/' : url.pathname + url.search, headers, timeout:30000 }, response => {
    const out = { ...response.headers, 'cache-control':'no-store', 'referrer-policy':'no-referrer', 'x-content-type-options':'nosniff', 'x-frame-options':'DENY' };
    delete out['connection']; delete out['transfer-encoding'];
    if (!backend && (out['content-type'] || '').includes('text/html')) {
      const chunks = []; let size = 0;
      response.on('data', chunk => { size += chunk.length; if (size > 8 * 1024 * 1024) { upstream.destroy(); res.destroy(); } else chunks.push(chunk); });
      response.on('end', () => { if (res.destroyed) return; const body = Buffer.concat(chunks); out['content-security-policy'] = htmlCsp(body.toString('utf8')); out['content-length'] = String(body.length); res.writeHead(response.statusCode, out); res.end(req.method === 'HEAD' ? undefined : body); });
    } else { res.writeHead(response.statusCode, out); response.pipe(res); }
    response.on('error', () => res.destroy());
  });
  upstream.on('timeout', () => upstream.destroy());
  upstream.on('error', () => { if (!res.headersSent) res.writeHead(502, {'content-type':'application/json','cache-control':'no-store'}).end('{"code":"upstream_unavailable"}'); else res.destroy(); });
  let size = 0;
  req.on('data', chunk => { size += chunk.length; if (size > 1048576) { upstream.destroy(); if (!res.headersSent) res.writeHead(413).end(); req.destroy(); } });
  req.on('aborted', () => upstream.destroy()); req.pipe(upstream);
}); }
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const server = createGateway();
  server.listen(port, '127.0.0.1', () => console.log(`Azums local gateway ready on port ${port}; no live execution`));
  for (const signal of ['SIGTERM','SIGINT']) process.on(signal, () => server.close(() => process.exit(0)));
}
