"""Public CSP preflight only. Never proves provider/creation acceptance."""
import argparse
import hashlib
import http.client
import json
import ssl
from urllib.parse import urlsplit

APP = 'https://app.turnkey.com'
TARGET = 'https://api.turnkey.com/public/v1/submit/create_sub_organization'


def source_matches(token, source, target):
    if token == "'self'":
        return (source.scheme, source.hostname, source.port or 443) == (target.scheme, target.hostname, target.port or 443)
    if token == '*':
        return True
    if token == 'https:':
        return target.scheme == 'https'
    if not token.startswith('https://'):
        return False
    rule=urlsplit(token)
    if rule.username or rule.password or rule.query or rule.fragment:
        return False
    host=rule.hostname or ''
    hostname=(target.hostname or '').lower()
    matches=hostname==host or (host.startswith('*.') and hostname.endswith(host[1:]) and hostname!=host[2:])
    path_matches=(not rule.path or rule.path=='/' or target.path==rule.path
                  or (rule.path.endswith('/') and target.path.startswith(rule.path)))
    return matches and target.scheme=='https' and (rule.port or 443)==(target.port or 443) and path_matches


def permits(policy, source=APP, destination=TARGET):
    directives={}
    for part in policy.split(';'):
        bits=part.split()
        if bits and bits[0].lower() not in directives:
            directives[bits[0].lower()]=bits[1:]
    tokens=directives.get('connect-src',directives.get('default-src'))
    if tokens is None:
        return True
    return any(source_matches(t,urlsplit(source),urlsplit(destination)) for t in tokens)


def probe():
    connection=http.client.HTTPSConnection('app.turnkey.com',timeout=12,context=ssl.create_default_context())
    try:
        connection.request('HEAD','/users',headers={'User-Agent':'Azums-public-CSP-preflight/1'})
        response=connection.getresponse()
        assert response.status==200,'Public origin not accepted; no device prompt'
        policies=[v for k,v in response.getheaders() if k.lower()=='content-security-policy']
        assert policies,'Missing enforcement evidence; do not assume transport readiness'
        allowed=all(permits(p) for p in policies)
        return {'status':'CSP_PERMITS_TARGET_OTHER_TRANSPORT_CHECKS_REQUIRED' if allowed else 'BLOCKED_BY_ENFORCED_CSP_NO_DEVICE_PROMPT',
                'app_origin':APP,'target':TARGET,'csp_allows_direct_target':allowed,
                'public_policy_sha256':hashlib.sha256(json.dumps(policies,separators=(',',':')).encode()).hexdigest(),
                'public_policies':policies,'account_session_used':False,'provider_api_calls':0,
                'device_prompt_requested':False,'wallet_creation_authorized':False}
    finally:
        connection.close()


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--public-head',action='store_true')
    args=parser.parse_args()
    print(json.dumps(probe() if args.public_head else {'status':'INERT_CSP_PREFLIGHT_ONLY'}))
