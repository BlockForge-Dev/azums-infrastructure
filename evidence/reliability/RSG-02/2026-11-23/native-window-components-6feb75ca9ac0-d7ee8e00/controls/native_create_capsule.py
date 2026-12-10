"""Private envelope transport into the existing Rust operator's bounded stdin.

This module has no HTTP, SSH, subprocess or database client. The caller supplies
the separately reviewed, pinned SSH transport. Financial dispatch authority and
one-attempt state stay in Rust/PostgreSQL. There is no executable live CLI.
"""
import base64
import hashlib
import json
import os
import re
import time
import uuid
from pathlib import Path
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import padding
from cryptography.hazmat.primitives.ciphers.aead import AESGCM
from cryptography.hazmat.primitives.serialization import load_der_private_key
from detached_transport import dpapi

PARENT = '60d45888-5f74-48f4-bfcf-104c6ff09050'
ATTEMPT = '314db30e-3943-47f9-9409-8db7f479451b'
INTENT = '98ec4471c74dcadf92280429ea4e877bedd7521c4f95d21375f763e7a4dc3f7d'
ORIGIN = 'https://app.turnkey.com'
BASE = Path(__file__).resolve().parents[4] / '.local/rsg02/20261121T222247Z-5e023960/native-stamp-completion-local'


def require(ok, message):
    if not ok:
        raise ValueError(message)


def unb64(value, limit):
    require(isinstance(value, str) and len(value) <= limit*2 and re.fullmatch('[A-Za-z0-9_-]+', value), 'bounded capsule encoding required')
    result = base64.b64decode(value+'='*(-len(value) % 4), altchars=b'-_', validate=True)
    require(0 < len(result) <= limit, 'capsule field exceeds bound')
    return result


def digest(value):
    return hashlib.sha256(value.encode()).hexdigest()


def checked_scope(review, epoch):
    require(review['environment'] == 'staging' and review['native_origin'] == ORIGIN and review['attempt_id'] == ATTEMPT, 'exact staging native window required')
    require(str(uuid.UUID(review['window_id'])) == review['window_id'] and review['window_id'] != ATTEMPT, 'separate valid window identity required')
    require(re.fullmatch('[a-f0-9]{32}', review['nonce']), 'scope nonce required')
    issued, expires = review['issued_epoch'], review['expires_epoch']
    require(type(issued) is int and type(expires) is int and issued <= epoch < expires-360 and 0 < expires-issued <= 900, 'live bounded native dispatch window required')
    require(review['encrypted_native_handoff_approved'] is True and review['one_unfunded_creation_only'] is True, 'specific creation method decision required')
    for field in ['founder_decision_sha256', 'reviewed_policy_sha256', 'root_credential_sha256', 'transport_evidence_sha256', 'request_sha256']:
        require(re.fullmatch('[a-f0-9]{64}', review[field]), 'review and evidence digests required')
    body = review['body']
    require(isinstance(body, str) and len(body.encode()) <= 32768 and digest(body) == review['request_sha256'], 'exact frozen body required')
    request = json.loads(body)
    require(set(request) == {'type', 'organizationId', 'timestampMs', 'parameters'} and request['type'] == 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8' and request['organizationId'] == PARENT and request['timestampMs'] == str(issued*1000), 'only frozen creation type, parent and timestamp permitted')
    params = json.dumps(request['parameters'], sort_keys=True, separators=(',', ':'), ensure_ascii=False)
    require(digest(params) == INTENT, 'only retained customer intent permitted')


def decrypt_capsule(raw, review, key, epoch):
    checked_scope(review, epoch)
    require(isinstance(raw, bytes) and len(raw) <= 65536, 'bounded ciphertext required')
    capsule = json.loads(raw)
    require(set(capsule) == {'version', 'nonce', 'window_id', 'key', 'iv', 'data'}, 'exact ciphertext envelope required')
    require(type(capsule['version']) is int and capsule['version'] == 1 and capsule['nonce'] == review['nonce'] and capsule['window_id'] == review['window_id'], 'capsule belongs to another scope')
    aes = key.decrypt(unb64(capsule['key'], 256), padding.OAEP(mgf=padding.MGF1(hashes.SHA256()), algorithm=hashes.SHA256(), label=None))
    iv = unb64(capsule['iv'], 12)
    require(len(aes) == 32 and len(iv) == 12, 'exact authenticated-encryption parameters required')
    aad = ('AZUMS-ONE-UNFUNDED-CREATE:'+review['window_id']+':'+review['nonce']).encode()
    payload = json.loads(AESGCM(aes).decrypt(iv, unb64(capsule['data'], 45000), aad))
    require(set(payload) == {'nonce', 'window_id', 'body', 'stamp'} and payload['nonce'] == review['nonce'] and payload['window_id'] == review['window_id'] and payload['body'] == review['body'], 'encrypted payload differs from frozen request')
    stamp = payload['stamp']
    require(set(stamp) == {'credentialId', 'authenticatorData', 'clientDataJson', 'signature'}, 'exact native stamp required')
    require(digest(stamp['credentialId']) == review['root_credential_sha256'], 'approved native root credential required')
    auth = unb64(stamp['authenticatorData'], 2048)
    require(len(auth) >= 37 and auth[:32] == hashlib.sha256(b'turnkey.com').digest() and auth[32] & 5 == 5, 'verified native RP context required')
    client = json.loads(unb64(stamp['clientDataJson'], 4096))
    expected = base64.urlsafe_b64encode(digest(review['body']).encode()).rstrip(b'=').decode()
    require(client['type'] == 'webauthn.get' and client['origin'] == ORIGIN and client['challenge'] == expected and client.get('crossOrigin', False) is False and client.get('topOrigin', ORIGIN) == ORIGIN, 'native context is not exact-body and origin bound')
    require(len(unb64(stamp['signature'], 1024)) >= 8, 'native assertion signature missing')
    return json.dumps({'body': payload['body'], 'stamp': stamp}, separators=(',', ':')).encode()


def expire_envelope(folder, review, epoch):
    """Cleanup only: cannot decrypt, contact a provider or extend a deadline."""
    folder = Path(folder).resolve(strict=True)
    require(folder.is_relative_to(BASE) and folder.name.startswith('native-create-'), 'exact private case required')
    checked_scope(review, review['issued_epoch'])
    if epoch < review['expires_epoch']-360:
        return False
    key_path = folder/'temporary-creation-envelope-key.dpapi'
    if key_path.exists():
        require(hashlib.sha256(key_path.read_bytes()).hexdigest() == review['temporary_key_sha256'], 'unexpected envelope key; refuse unrelated file deletion')
        key_path.unlink()
    receipt = folder/'envelope-expiry.json'
    if not receipt.exists():
        with receipt.open('x', encoding='utf-8') as output:
            json.dump({'window_id': review['window_id'], 'expired_at': epoch, 'temporary_envelope_key_removed': not key_path.exists(), 'provider_requests': 0, 'financial_state_changed': False}, output)
            output.flush()
            os.fsync(output.fileno())
    return True


def run_cleanup_watchdog(folder, review, *, clock=time.time, poll_seconds=.5):
    """Independent local cleanup worker. Start before requesting native approval.

    The caller must verify its fresh, matching heartbeat before arming the UI.
    The scope is immutable in this worker; no file can renew its lifetime.
    """
    folder = Path(folder).resolve(strict=True)
    require(folder.is_relative_to(BASE) and folder.name.startswith('native-create-'), 'exact private case required')
    checked_scope(review, review['issued_epoch'])
    require(0 < poll_seconds <= 1, 'bounded cleanup polling required')
    started = time.monotonic()
    key_path = folder/'temporary-creation-envelope-key.dpapi'
    require(key_path.exists(), 'prepared envelope key required before arming')
    while time.monotonic()-started <= 901:
        epoch = int(clock())
        item = {'window_id': review['window_id'], 'nonce': review['nonce'], 'observed_epoch': epoch, 'expires_epoch': review['expires_epoch'], 'provider_requests': 0}
        temporary = folder/('cleanup-heartbeat-'+uuid.uuid4().hex+'.tmp')
        with temporary.open('x', encoding='utf-8') as output:
            json.dump(item, output)
        os.replace(temporary, folder/'cleanup-heartbeat.json')
        if expire_envelope(folder, review, epoch) or not key_path.exists():
            return {'status': 'PASS_LOCAL_ENVELOPE_KEY_CLOSED', 'provider_requests': 0}
        time.sleep(poll_seconds)
    # A backward wall-clock jump cannot keep the local key alive forever.
    expire_envelope(folder, review, review['expires_epoch'])
    return {'status': 'PASS_LOCAL_ENVELOPE_KEY_CLOSED_MONOTONIC_LIMIT', 'provider_requests': 0}


def relay(folder, review, submit_once, *, epoch=None, unprotect=dpapi):
    """No retries, raw authorization files or success assumptions.

    submit_once receives (window UUID, bounded stdin bytes), forwards once into
    Rust's native-window-submit, and returns only that command's redacted result.
    The callback must never log stdin or retry an uncertain SSH/command outcome.
    """
    folder = Path(folder).resolve(strict=True)
    require(folder.is_relative_to(BASE) and folder.name.startswith('native-create-'), 'exact private native-creation case directory required')
    key_path = folder / 'temporary-creation-envelope-key.dpapi'
    marker = folder / 'relay-once.json'
    require(not marker.exists(), 'original relay already consumed; no retry')
    result = {'status': 'LOCAL_RELAY_UNCERTAIN_RECONCILE_WITHOUT_RETRY', 'wallet_accepted': False}
    remove_key = False
    claimed = False
    try:
        raw = (folder/'creation-capsule.json').read_bytes()
        require(len(raw) <= 65536, 'bounded ciphertext required')
        # Claim before decrypting. A competing process must not remove the key
        # or write a result belonging to the process that won this claim.
        with marker.open('x', encoding='utf-8') as output:
            claimed = True
            json.dump({'window_id': review['window_id'], 'capsule_sha256': hashlib.sha256(raw).hexdigest(), 'request_sha256': review['request_sha256'], 'retries': 0}, output)
            output.flush()
            os.fsync(output.fileno())
        protected = key_path.read_bytes()
        require(hashlib.sha256(protected).hexdigest() == review['temporary_key_sha256'], 'exact locally created envelope key required')
        remove_key = True
        key = load_der_private_key(unprotect(protected, False), password=None)
        body = decrypt_capsule(raw, review, key, int(time.time()) if epoch is None else epoch)
        response = submit_once(review['window_id'], body)
        require(isinstance(response, dict) and response.get('window_id') == review['window_id'] and response.get('provider_submissions') == 1 and response.get('wallet_accepted') is False, 'bounded Rust dispatch result required; reconcile without retry')
        result.update(status='RUST_DISPATCH_REPORTED_RECONCILIATION_REQUIRED', provider_activity=response.get('provider_activity'), http_status=response.get('http_status'), response_sha256=response.get('response_sha256'))
        return result
    finally:
        # Only our temporary encryption-envelope key, never a provider/passkey.
        if remove_key:
            key_path.unlink(missing_ok=True)
        if claimed:
            result['temporary_envelope_key_removed'] = not key_path.exists()
            result_path = folder / 'relay-result.json'
            with result_path.open('x', encoding='utf-8') as output:
                json.dump(result, output, indent=2)
