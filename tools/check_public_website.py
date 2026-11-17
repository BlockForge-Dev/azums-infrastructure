"""Read-only public website checks; never authenticates or calls financial APIs."""
from pathlib import Path
from datetime import datetime, timezone
import argparse
import hashlib
import json
import socket
import ssl
import urllib.error
import urllib.parse
import urllib.request

ROOT = Path(__file__).resolve().parents[1]


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--origin', default='https://getazums.com')
    parser.add_argument('--output', default='.local/launch/public-http-validation.json')
    parser.add_argument('--require-cloudflare', action='store_true')
    args = parser.parse_args()
    origin = urllib.parse.urlsplit(args.origin)
    if origin.scheme != 'https' or origin.username or origin.password or origin.port or origin.path or origin.query or origin.fragment:
        raise ValueError('Use one HTTPS hostname without credentials, port or path')
    opener = urllib.request.build_opener(NoRedirect())
    checks = []
    for path, expected in [('/', 200), ('/docs', 200), ('/azums-mark.svg', 200), ('/openapi.json', 200), ('/sdk/azums-sdk.zip', 200), ('/app', 404), ('/v1/auth/me', 404), ('/checkout/example', 404), ('/admin', 404)]:
        request = urllib.request.Request(args.origin + path, headers={'User-Agent': 'Azums-Website-Verification/1.0'})
        try:
            response = opener.open(request, timeout=25)
        except urllib.error.HTTPError as error:
            response = error
        with response:
            body = response.read(8 * 1024 * 1024 + 1)
            assert response.status == expected, (path, response.status, expected)
            assert len(body) <= 8 * 1024 * 1024
            row = {'path': path, 'status': response.status, 'sha256': hashlib.sha256(body).hexdigest()}
            row['cloudflare_proxy_verified'] = bool(response.headers.get('CF-Ray'))
            if args.require_cloudflare:
                assert row['cloudflare_proxy_verified'], 'Request did not pass through Cloudflare: ' + path
            if path in ['/', '/docs']:
                assert 'sha256-' in response.headers.get('Content-Security-Policy', '')
                assert response.headers.get('X-Frame-Options') == 'DENY'
                assert not response.headers.get('Set-Cookie')
                assert 'no-transform' in response.headers.get('Cache-Control', '')
                row['hashed_script_csp'] = True
            source = {'/openapi.json': 'docs/contracts/real-service.openapi.json', '/sdk/azums-sdk.zip': 'apps/developer/azums-sdk.zip'}.get(path)
            if source:
                assert body == (ROOT / source).read_bytes(), 'Published document differs: ' + path
                row['matches_repository_bytes'] = True
            if path == '/':
                assert b'mailto:support@getazums.com' in body
                row['contact_verified'] = True
            checks.append(row)
    for prefix, target in [('http://' + origin.hostname, args.origin + '/'), ('https://www.' + origin.hostname, args.origin + '/')]:
        try:
            request = urllib.request.Request(prefix + '/', headers={'User-Agent': 'Azums-Website-Verification/1.0'})
            response = opener.open(request, timeout=25)
        except urllib.error.HTTPError as error:
            response = error
        with response:
            assert response.status in [301, 308] and response.headers['Location'] == target, (prefix, response.status)
            checks.append({'origin': prefix, 'status': response.status, 'location': response.headers['Location']})
    certificates = []
    for hostname in [origin.hostname, 'www.' + origin.hostname]:
        with socket.create_connection((hostname, 443), timeout=20) as connection:
            with ssl.create_default_context().wrap_socket(connection, server_hostname=hostname) as tls:
                cert = tls.getpeercert()
                certificates.append({'hostname': hostname, 'trusted_hostname_verified': True, 'protocol': tls.version(), 'issuer': cert['issuer'], 'not_after': cert['notAfter'], 'sha256': hashlib.sha256(tls.getpeercert(binary_form=True)).hexdigest()})
    result = {'verified_at': datetime.now(timezone.utc).isoformat(), 'origin': args.origin, 'passed': True, 'financial_api_exposed': False, 'checks': checks, 'certificates': certificates}
    destination = (ROOT / args.output).resolve()
    if not destination.is_relative_to(ROOT / '.local'):
        raise ValueError('Detailed live validation belongs under ignored .local')
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    print('Public HTTPS, redirects, document integrity and private-route isolation passed: ' + args.origin)


if __name__ == '__main__':
    main()
