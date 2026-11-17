import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { rustPath, htmlCsp } from './frontend-gateway.mjs';
test('Rust owns APIs, SDK, health and legacy assets; app and payer HTML belong to Start', () => {
  for (const path of ['/v1/auth/me','/v1/does-not-exist','/openapi.json','/sdk/azums-sdk.zip','/health/ready','/legacy','/assets/app.js','/assets/checkout.css']) assert.equal(rustPath(path),true,path);
  for (const path of ['/app','/app/wallets','/site','/docs','/checkout/'+'a'.repeat(64),'/assets/index-hash.js','/assets/app.index-hash.js','/assets/checkout._token-hash.js']) assert.equal(rustPath(path),false,path);
});
test('renderer CSP hashes exact inline hydration bytes without allowing arbitrary inline scripts', () => {
  const script = 'window.example="safe\u0000";\r\n';
  const csp = htmlCsp(`<html><script>${script}</script><script src="/assets/app.js"></script></html>`);
  assert.ok(csp.includes(`'sha256-${createHash('sha256').update(script.replace(/\r\n?/g,'\n').replace(/\u0000/g,'\uFFFD')).digest('base64')}'`));
  assert.ok(csp.includes("connect-src 'self'"));
  assert.ok(!csp.split(';').find(s=>s.includes('script-src')).includes('unsafe-inline'));
  assert.ok(!csp.includes('googleapis'));
});
