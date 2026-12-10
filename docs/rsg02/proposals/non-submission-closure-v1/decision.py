"""Reviewable local model only; not imported by Azums and grants no authority.

Trust assumption: a founder explicitly reviews the pinned operator's historical
non-submission account. This is not a Turnkey rejection or cryptographic proof
of a human's past non-action. No absence-only or general unknown-result retry.
"""
import datetime
import hashlib
import json
import re

ATTEMPT = 'f1577464-b68b-43c1-abc2-da162d1b7f17'
ORG = 'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
OWNER = '163af4f1-ed18-4aad-ba8f-a791e2464c2e'
PARENT = '60d45888-5f74-48f4-bfcf-104c6ff09050'
SOURCE_SHA = '783d5abbbc90fd08db5e369ef0a6af54fd6f40fcefe258be0cc32e9ff893062b'
INTENT_SHA = '72fc761e535710e6f9316a6314679702633328e0f556d708ba5390465ab98ff7'
DECISION = 'REVIEWED_NOT_SUBMITTED'


class Held(ValueError):
    pass


def need(condition, reason):
    if not condition:
        raise Held(reason)


def exact_int(value):
    return isinstance(value, int) and not isinstance(value, bool)


def evaluate(original_bytes, snapshot, owner_review, now):
    need(hashlib.sha256(original_bytes).hexdigest() == SOURCE_SHA, 'retained operator record changed')
    history = json.loads(original_bytes)
    guard = history['retained_state']['guards'][0]
    reserved = history['replacement-reserved-status-20261120.json']
    need(len(history['retained_state']['guards']) == 1 and guard['id'] == ATTEMPT,
         'only the reviewed historical case is supported')
    need(guard['state'] == 'unknown' and guard['dispatch_attempts'] == 1,
         'original consumed history must be preserved')
    need(reserved['intent_sha256'] == INTENT_SHA and reserved['organization_id'] == ORG
         and reserved['provider_parent'] == PARENT, 'original customer target changed')
    need(history['status'] == 'NOT_COMPLETED_NO_PROVIDER_SUBMISSION'
         and history['actual_provider_submissions_by_helper'] == 0
         and history['provider_submission_execution_marker_exists'] is False
         and history['durable_reservations_consumed'] == 1
         and history['retained_state']['scope_configured'] is False
         and history['retained_state']['native_accounts'] == 0,
         'positive reviewed non-submission history missing')
    expiry = datetime.datetime.fromisoformat(guard['expires_at']).timestamp()
    need(now >= expiry + 3600 + 300, 'original signed-request validity window has not closed')
    # Expiry alone cannot cancel an accepted activity. Full current inventories
    # and the independent historical witness are required as well.
    need(snapshot.get('provider_parent') == PARENT and snapshot.get('attempt_id') == ATTEMPT
         and snapshot.get('original_intent_sha256') == INTENT_SHA, 'provider observation target differs')
    observed = snapshot.get('observed_epoch')
    need(exact_int(observed) and now-60 <= observed <= now, 'fresh observation required')
    for field in ['complete_activity_inventory', 'complete_child_inventory',
                  'complete_credential_lookup', 'child_inventory_unchanged',
                  'platform_reader_outside_original_root', 'original_root_quorum_unchanged']:
        need(snapshot.get(field) is True, 'missing or incomplete '+field)
    for field in ['matching_activity_count', 'credential_binding_count', 'delegated_allow_policy_count']:
        need(exact_int(snapshot.get(field)) and snapshot[field] == 0, 'conflicting '+field)
    need(exact_int(snapshot.get('activities_scanned')) and 0 <= snapshot['activities_scanned'] < 100,
         'bounded complete activity inventory required')
    need(exact_int(snapshot.get('children_scanned')) and snapshot['children_scanned'] == 1,
         'original single historical control child must remain unchanged')
    need(isinstance(owner_review, dict), 'fresh explicit owner review is missing')
    for field, expected in [('attempt_id', ATTEMPT), ('organization_id', ORG), ('owner_id', OWNER),
                            ('provider_parent', PARENT), ('original_intent_sha256', INTENT_SHA),
                            ('operator_record_sha256', SOURCE_SHA), ('decision', DECISION)]:
        need(owner_review.get(field) == expected, 'owner review does not bind '+field)
    need(owner_review.get('attests_no_turnkey_creation_approval_for_this_case') is True,
         'owner non-submission attestation required; a saved Azums passkey is not this attestation')
    issued, expires = owner_review.get('issued_epoch'), owner_review.get('expires_epoch')
    need(exact_int(issued) and exact_int(expires) and issued <= now < expires
         and 0 < expires-issued <= 900, 'owner review is stale, future or unbounded')
    need(isinstance(owner_review.get('approval_sha256'), str)
         and re.fullmatch('[a-f0-9]{64}', owner_review['approval_sha256']) is not None,
         'attributed owner decision digest required')
    return {'disposition': DECISION, 'retained_guard_state': 'unknown',
            'retained_reservation_count': 1, 'provider_rejected_asserted': False,
            'provider_confirmation_asserted': False,
            'operator_statement_is_a_trust_dependency': True,
            'eligible_for_append_only_disposition_review': True,
            'live_database_change_authorized': False, 'new_creation_authorized': False,
            'signing_or_funding_authorized': False, 'dispatch_allowed': False}
