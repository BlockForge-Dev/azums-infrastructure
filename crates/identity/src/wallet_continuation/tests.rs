use super::*;

pub(super) fn original_fixture() -> Original {
    let before = vec![Uuid::from_u128(5)];
    let intent = json!({"subOrganizationName":"Azums staging control proof original","rootUsers":[{"authenticators":[{"attestation":{"credentialId":"synthetic-public-credential"}}]}]});
    Original {
        id: Uuid::from_u128(1),
        org: Uuid::from_u128(2),
        owner: Uuid::from_u128(3),
        parent: Uuid::from_u128(4),
        state: "expired".into(),
        dispatches: 0,
        closed: true,
        intent_sha: crypto::hash(&intent.to_string()),
        intent,
        before_sha: crypto::hash(
            &serde_json::to_string(&before).unwrap_or_else(|_| panic!("fixture")),
        ),
        before,
        activity: None,
        armed_ms: 900_000,
        expires_ms: 990_000,
        root: Uuid::from_u128(6),
    }
}
fn rejected(g: &Original) -> Value {
    json!({"id":Uuid::from_u128(7),"organizationId":g.parent,"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","status":"ACTIVITY_STATUS_REJECTED","intent":{"createSubOrganizationIntentV8":g.intent},"createdAt":{"seconds":"950","nanos":0},"result":null})
}
#[test]
fn unreserved_expired_original_can_have_a_separate_continuation_proof() {
    let g = original_fixture();
    let proof = judge(&g, &[], &g.before, true, true, 1000).unwrap_or_else(|_| panic!("proof"));
    assert_eq!(proof.kind, "expired_without_reservation");
    assert!(proof.activity.is_none());
    assert_eq!(g.dispatches, 0);
}
#[test]
fn absent_activity_never_resolves_a_consumed_unknown_reservation() {
    let mut g = original_fixture();
    g.state = "unknown".into();
    g.dispatches = 1;
    assert!(judge(&g, &[], &g.before, true, true, 1000).is_err());
    assert_eq!(g.dispatches, 1);
    assert_eq!(g.state, "unknown");
}
#[test]
fn consumed_original_needs_exact_rejected_activity_without_any_result() {
    let mut g = original_fixture();
    g.state = "unknown".into();
    g.dispatches = 1;
    let a = rejected(&g);
    let proof = judge(&g, std::slice::from_ref(&a), &g.before, true, true, 1000)
        .unwrap_or_else(|_| panic!("rejection"));
    assert_eq!(proof.kind, "provider_rejected_before_execution");
    assert_eq!(proof.activity, Some(Uuid::from_u128(7)));
    let mut with_result = a;
    with_result["result"] =
        json!({"createSubOrganizationResultV8":{"subOrganizationId":Uuid::from_u128(8)}});
    assert!(judge(&g, &[with_result], &g.before, true, true, 1000).is_err());
}
#[test]
fn pending_failed_completed_and_ambiguous_creation_results_are_not_no_effect() {
    let mut g = original_fixture();
    g.state = "unknown".into();
    g.dispatches = 1;
    for status in [
        "ACTIVITY_STATUS_CREATED",
        "ACTIVITY_STATUS_PENDING",
        "ACTIVITY_STATUS_CONSENSUS_NEEDED",
        "ACTIVITY_STATUS_AUTHENTICATORS_NEEDED",
        "ACTIVITY_STATUS_FAILED",
        "ACTIVITY_STATUS_COMPLETED",
    ] {
        let mut a = rejected(&g);
        a["status"] = json!(status);
        assert!(
            judge(&g, &[a], &g.before, true, true, 1000).is_err(),
            "{status}"
        );
    }
    let a = rejected(&g);
    assert!(judge(&g, &[a.clone(), a], &g.before, true, true, 1000).is_err());
}
#[test]
fn partial_conflicting_and_changed_inventory_cannot_grant_continuation() {
    let g = original_fixture();
    assert!(judge(&g, &[], &g.before, true, false, 1000).is_err());
    assert!(judge(&g, &[], &g.before, false, true, 1000).is_err());
    assert!(judge(&g, &[], &[Uuid::from_u128(9)], true, true, 1000).is_err());
    assert!(judge(&g, &[], &[g.before[0], g.before[0]], true, true, 1000).is_err());
    assert!(judge(&g, &vec![json!({}); 100], &g.before, true, true, 1000).is_err());
    assert!(judge(&g, &[], &g.before, true, true, 989).is_err());
}
#[test]
fn exact_old_intent_parent_activity_and_window_remain_bound() {
    let mut g = original_fixture();
    g.state = "unknown".into();
    g.dispatches = 1;
    for field in ["organizationId", "type", "intent", "createdAt"] {
        let mut a = rejected(&g);
        a[field] = match field {
            "organizationId" => json!(Uuid::from_u128(99)),
            "type" => json!("ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V7"),
            "intent" => {
                json!({"createSubOrganizationIntentV8":{"subOrganizationName":g.intent["subOrganizationName"],"extra":true}})
            }
            _ => json!({"seconds":"990","nanos":0}),
        };
        assert!(
            judge(&g, &[a], &g.before, true, true, 1000).is_err(),
            "{field}"
        );
    }
    g.activity = Some(Uuid::from_u128(99));
    assert!(judge(&g, &[rejected(&g)], &g.before, true, true, 1000).is_err());
}
#[test]
fn founder_approval_cannot_expand_tenant_parent_owner_or_expiry() {
    let mut a:Approval=serde_json::from_value(json!({"id":Uuid::from_u128(30),"predecessor_id":Uuid::from_u128(31),"candidate_id":Uuid::from_u128(32),"organization_id":"ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8","owner_id":"163af4f1-ed18-4aad-ba8f-a791e2464c2e","provider_parent":"60d45888-5f74-48f4-bfcf-104c6ff09050","issued_epoch":1000,"expires_epoch":1900,"founder_approval_sha256":"a".repeat(64)})).unwrap_or_else(|_|panic!("approval"));
    assert!(a.validate(1000).is_ok());
    for field in ["organization_id", "owner_id", "provider_parent"] {
        let mut v = serde_json::to_value(&a).unwrap_or_else(|_| panic!("approval"));
        v[field] = json!(Uuid::from_u128(99));
        let changed: Approval = serde_json::from_value(v).unwrap_or_else(|_| panic!("approval"));
        assert!(changed.validate(1000).is_err());
    }
    assert!(a.validate(999).is_err());
    assert!(a.validate(1900).is_err());
    a.expires_epoch = 1901;
    assert!(a.validate(1000).is_err());
    a.expires_epoch = 1900;
    a.candidate_id = a.predecessor_id;
    assert!(a.validate(1000).is_err());
}
#[test]
fn legacy_manual_scope_serialization_retains_its_original_digest_shape() {
    let raw = json!({"attempt_id":"ff2cd097-f846-4453-b395-a2c944c85771","organization_id":"ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8","owner_id":"163af4f1-ed18-4aad-ba8f-a791e2464c2e","provider_parent":"60d45888-5f74-48f4-bfcf-104c6ff09050","issued_epoch":1000,"expires_epoch":1900});
    let scope: super::super::manual_wallets::Scope =
        serde_json::from_value(raw.clone()).unwrap_or_else(|_| panic!("scope"));
    assert!(scope.continuation_id.is_none());
    assert_eq!(
        serde_json::to_value(&scope).unwrap_or_else(|_| panic!("scope")),
        raw
    );
    assert_eq!(
        serde_json::to_string(&scope).unwrap_or_else(|_| panic!("scope")),
        r#"{"attempt_id":"ff2cd097-f846-4453-b395-a2c944c85771","organization_id":"ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8","owner_id":"163af4f1-ed18-4aad-ba8f-a791e2464c2e","provider_parent":"60d45888-5f74-48f4-bfcf-104c6ff09050","issued_epoch":1000,"expires_epoch":1900}"#
    );
}
