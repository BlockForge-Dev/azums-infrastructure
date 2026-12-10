"""One approved, read-only Turnkey reconciliation. Default: print scope only.

No VPS, database connection, provider submission, permission mutation or retry.
Provider response bodies and public registration stay in private local storage.
"""
import argparse
import base64
import datetime
import hashlib
import http.client
import json
import re
import ssl
import time
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PARENT = '60d45888-5f74-48f4-bfcf-104c6ff09050'
OWNER = '163af4f1-ed18-4aad-ba8f-a791e2464c2e'
ORG = 'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
DEVICE = '97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
ATTEMPT = 'f1577464-b68b-43c1-abc2-da162d1b7f17'
EARLIER = 'ff2cd097-f846-4453-b395-a2c944c85771'
INTENT = '72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7'
SCOPE = {'operation': 'RSG02-WALLET-ORIGINAL-READBACK-20261122',
         'attempt_id': ATTEMPT, 'organization_id': ORG, 'provider_parent': PARENT,
         'provider_queries_max': 7, 'provider_wallet_signatures': 0,
         'expected_incremental_cost_usd': '0.00', 'proposed_cost_ceiling_usd': '0.01',
         'private_account_usage_independently_verified': False,
         'request_timeout_seconds': 8, 'total_query_deadline_seconds': 90,
         'response_bytes_max_each': 2_000_000, 'page_limit': 100,
         'retries': 0, 'vps_access': False, 'database_writes': False,
         'provider_mutations': False, 'wallet_creation': False,
         'device_prompts': False, 'deploy_or_push': False,
         'approval_status': 'REQUIRED_BEFORE_EXECUTION'}
SIMPLE = {'whoami', 'get_organization_configs', 'list_policies'}


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()


def valid_uuid(value):
    try:
        return isinstance(value, str) and str(uuid.UUID(value)) == value and uuid.UUID(value).int != 0
    except ValueError:
        return False


def bounded(path, limit):
    with path.open('rb') as stream:
        raw = stream.read(limit + 1)
    assert len(raw) <= limit
    return raw


def allowed(method, parameters):
    if method in SIMPLE:
        return parameters == {}
    if method == 'list_activities':
        return parameters == {'paginationOptions': {'limit': '100'}}
    if method == 'get_activity':
        return set(parameters) == {'activityId'} and valid_uuid(parameters['activityId'])
    if method == 'list_suborgs':
        if parameters == {'paginationOptions': {'limit': '100'}}:
            return True
        return (set(parameters) == {'paginationOptions', 'filterType', 'filterValue'}
                and parameters['paginationOptions'] == {'limit': '100'}
                and parameters['filterType'] == 'CREDENTIAL_ID'
                and isinstance(parameters['filterValue'], str)
                and re.fullmatch(r'[A-Za-z0-9_-]{20,2048}', parameters['filterValue']) is not None)
    return False


class Reader:
    def __init__(self, credential):
        from cryptography.hazmat.primitives.serialization import load_der_private_key, Encoding, PublicFormat
        from cryptography.hazmat.primitives.asymmetric import ec
        assert credential['role'] == 'platform_staging' and credential['organization_id'] == PARENT
        self.key = load_der_private_key(base64.b64decode(credential['private_key_pkcs8'], validate=True), password=None)
        assert isinstance(self.key, ec.EllipticCurvePrivateKey) and isinstance(self.key.curve, ec.SECP256R1)
        self.public = self.key.public_key().public_bytes(Encoding.X962, PublicFormat.CompressedPoint).hex()
        assert self.public == credential['public_key']
        self.started = time.monotonic()
        self.calls = 0
        self.responses = []

    def call(self, method, **parameters):
        from cryptography.hazmat.primitives import hashes
        from cryptography.hazmat.primitives.asymmetric import ec
        assert allowed(method, parameters), 'non-query or unreviewed query parameters denied'
        remaining = 90 - (time.monotonic() - self.started)
        assert self.calls < 7 and remaining > 0, 'query budget exhausted'
        body = canonical({'organizationId': PARENT, **parameters})
        assert len(body) <= 32768
        stamp = canonical({'publicKey': self.public, 'signature': self.key.sign(body, ec.ECDSA(hashes.SHA256())).hex(),
                           'scheme': 'SIGNATURE_SCHEME_TK_API_P256'})
        header = base64.urlsafe_b64encode(stamp).rstrip(b'=').decode()
        connection = http.client.HTTPSConnection('api.turnkey.com', timeout=min(8, remaining), context=ssl.create_default_context())
        self.calls += 1  # Consume before any possible network dispatch; never retry.
        try:
            connection.request('POST', '/public/v1/query/' + method, body=body,
                               headers={'Content-Type': 'application/json', 'X-Stamp': header,
                                        'User-Agent': 'Azums-RSG02-original-readback/1'})
            response = connection.getresponse()
            assert response.status == 200, 'provider query not accepted'
            raw = bytearray()
            while True:
                remaining = 90 - (time.monotonic() - self.started)
                assert remaining > 0, 'query deadline exceeded'
                if connection.sock is not None:
                    connection.sock.settimeout(min(8, remaining))
                chunk = response.read1(min(65536, 2_000_001 - len(raw)))
                if not chunk:
                    break
                raw.extend(chunk)
                assert len(raw) <= 2_000_000, 'provider response exceeds bound'
            value = json.loads(raw)
            assert isinstance(value, dict)
            self.responses.append({'query': method, 'request_sha256': digest(body),
                                   'response_sha256': digest(raw), 'response': value})
            return value
        finally:
            connection.close()


def page(value, field, identities=False):
    values = value.get(field)
    assert isinstance(values, list) and len(values) < 100, 'missing or full page is incomplete'
    seen = set()
    for item in values:
        identity = item if identities else item.get('id')
        assert valid_uuid(identity) and identity not in seen, 'invalid or duplicate inventory identity'
        seen.add(identity)
        if not identities:
            assert item.get('organizationId') == PARENT, 'activity parent mismatch'
    return values


def read_case(reader, plan, before):
    identity = reader.call('whoami')
    assert identity.get('organizationId') == PARENT and valid_uuid(identity.get('userId'))
    config = reader.call('get_organization_configs')
    assert config.get('configs', {}).get('quorum') == {'threshold': 1, 'userIds': [DEVICE]}
    assert identity['userId'] != DEVICE, 'platform reader cannot be root'
    policies = reader.call('list_policies').get('policies')
    assert isinstance(policies, list) and len(policies) < 100
    assert all(isinstance(p, dict) and p.get('effect') == 'EFFECT_DENY' for p in policies), 'delegated or unrecognized policy'
    activities = page(reader.call('list_activities', paginationOptions={'limit': '100'}), 'activities')
    children = page(reader.call('list_suborgs', paginationOptions={'limit': '100'}), 'organizationIds', True)
    assert PARENT not in children
    credential = plan['parameters']['rootUsers'][0]['authenticators'][0]['attestation']['credentialId']
    bindings = page(reader.call('list_suborgs', paginationOptions={'limit': '100'}, filterType='CREDENTIAL_ID',
                                filterValue=credential), 'organizationIds', True)
    names = {f'Azums staging control proof {i}' for i in [ATTEMPT, EARLIER]}
    matches = [a for a in activities if any(isinstance(v, dict) and v.get('subOrganizationName') in names
                                           for v in a.get('intent', {}).values())]
    summary = {'status': 'READBACK_COMPLETE_UNKNOWN_REMAINS_HELD', 'activities_scanned': len(activities),
               'children_scanned': len(children), 'child_inventory_unchanged': sorted(children) == sorted(before),
               'credential_binding_count': len(bindings), 'matching_activity_count': len(matches),
               'activity_inventory_complete_within_bound': True, 'child_inventory_complete_within_bound': True,
               'continuation_authorized': False, 'database_state_reconciled': False,
               'original_live_database_rechecked': False, 'customer_ownership_proven': False,
               'case_source': 'retained 20 November original guard/intent; no live database access',
               'matching_activity': None}
    if len(matches) != 1:
        return summary
    a = matches[0]
    direct = reader.call('get_activity', activityId=a['id']).get('activity')
    assert isinstance(direct, dict)
    assert all(direct.get(k) == a.get(k) for k in ['id', 'organizationId', 'type', 'status', 'intent', 'result', 'createdAt']), 'activity readback conflict'
    exact = a.get('type') == 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8' and a.get('intent', {}).get('createSubOrganizationIntentV8') == plan['parameters']
    summary['matching_activity'] = {'id': a['id'], 'status': a.get('status'), 'exact_original_intent': exact,
                                    'provider_response_sha256': digest(canonical(direct))}
    summary['status'] = 'ORIGINAL_ACTIVITY_FOUND_REVIEW_RESULT_NO_RETRY'
    # Observation is deliberately not an authorization or a database resolution.
    return summary


def load_plan():
    path = ROOT/'.local/launch/provider-acceptance-private/wallet-replacement-20261120/frozen-plan.json'
    raw = bounded(path, 32768)
    plan = json.loads(raw)
    assert (plan['id'], plan['organization_id'], plan['owner_id'], plan['provider_parent']) == (ATTEMPT, ORG, OWNER, PARENT)
    assert digest(canonical(plan['parameters'])) == INTENT, 'retained original intent changed'
    original = json.loads((ROOT/'evidence/wallet-creation/2026-11-20/replacement-attempt.json').read_text())
    assert original['replacement-reserved-status-20261120.json']['intent_sha256'] == INTENT
    assert original['retained_state']['guards'][0]['state'] == 'unknown'
    inventory = json.loads((ROOT/'evidence/wallet-creation/2026-11-20/replacement-provider-inventory.json').read_text())
    assert inventory['inventory_complete'] is True
    return plan, inventory['child_ids'], digest(raw)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--execute', action='store_true')
    parser.add_argument('--approval-reference')
    args = parser.parse_args()
    if not args.execute:
        print(json.dumps({**SCOPE, 'operator_sha256': digest(Path(__file__).read_bytes())}, indent=2))
        return
    assert args.approval_reference, 'separate provider read-budget approval required'
    base = ROOT/'.local/rsg02/20261121T222247Z-5e023960'
    receipt = base/'wallet-original-readback-20261122-once.json'
    with receipt.open('x', encoding='utf-8') as sink:
        json.dump({'status': 'DISPATCH_RESERVED_ONCE_NO_RETRY', 'approval_reference': args.approval_reference, 'scope': SCOPE}, sink)
    from rsg01_baseline import protect_private
    folder = base/('wallet-original-readback-' + uuid.uuid4().hex[:10])
    folder.mkdir(); protect_private(folder)
    reader = None
    result = {'status': 'FAILED_NO_RETRY_UNKNOWN_REMAINS_HELD', 'provider_queries_attempted': 0,
              'scope': SCOPE, 'approval_reference': args.approval_reference,
              'observed_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
              'operator_sha256': digest(Path(__file__).read_bytes()), 'continuation_authorized': False}
    try:
        plan, before, plan_sha = load_plan()
        credential = json.loads(bounded(ROOT/'.local/provider-secrets/turnkey-staging.json', 8192))
        reader = Reader(credential)
        result.update(read_case(reader, plan, before), original_private_plan_sha256=plan_sha)
    except Exception as error:
        result.update(status='FAILED_NO_RETRY_UNKNOWN_REMAINS_HELD', failure_type=type(error).__name__)
    finally:
        if reader is not None:
            result['provider_queries_attempted'] = reader.calls
            (folder/'provider-responses.private.json').write_text(json.dumps(reader.responses), encoding='utf-8')
        (folder/'validation.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps({'status': result['status'], 'result': str((folder/'validation.json').relative_to(ROOT)),
                      'provider_queries_attempted': result['provider_queries_attempted'], 'continuation_authorized': False}))


if __name__ == '__main__':
    main()
