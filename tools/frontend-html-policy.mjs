import { createHash } from 'node:crypto';

export function htmlCsp(html) {
  const hashes = [];
  for (const [, attrs, body] of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi)) {
    // CSP hashes the HTML parser's text: newlines are normalized and NUL is
    // replaced by U+FFFD. Start's serialized match IDs contain actual NULs.
    const parsed = body.replace(/\r\n?/g, '\n').replace(/\u0000/g, '\uFFFD');
    if (!/\bsrc\s*=/i.test(attrs)) hashes.push(`'sha256-${createHash('sha256').update(parsed).digest('base64')}'`);
  }
  // Start emits inline hydration scripts; hash the exact rendered bytes. No third-party scripts.
  return `default-src 'self'; script-src 'self' ${hashes.join(' ')}; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'`;
}
