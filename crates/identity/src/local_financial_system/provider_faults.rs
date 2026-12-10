//! Named provider timeout proofs, using real handlers and the loopback transport.
use super::*;
use std::time::Instant;
fn record(folder: &std::path::Path, evidence: Value) {
    let path = folder.join("rsg01-provider-faults.json");
    let mut rows: Vec<Value> = if path.exists() {
        need(serde_json::from_slice(&need(std::fs::read(&path))))
    } else {
        Vec::new()
    };
    rows.push(evidence);
    need(std::fs::write(path, need(serde_json::to_vec_pretty(&rows))));
}
pub(super) struct Enrollment<'a> {
    pub org: Uuid,
    pub id: Uuid,
    pub headers: &'a HeaderMap,
    pub body: Value,
}
pub(super) async fn enrollment(
    state: &IdentityState,
    server: &server::Server,
    folder: &std::path::Path,
    input: Enrollment<'_>,
) -> Value {
    let Enrollment {
        org,
        id,
        headers: h,
        body,
    } = input;
    server.custody_fault(
        "/public/v1/submit/create_sub_organization",
        "after_commit_timeout",
    );
    let start = Instant::now();
    let unknown = need(
        native_wallets::route(
            state,
            &Method::POST,
            org,
            &["wallet-enrollments", &id.to_string(), "credential"],
            h,
            body.clone(),
            Uuid::new_v4(),
        )
        .await,
    );
    assert!(
        start.elapsed().as_secs_f64() >= 2.5,
        "actual transport deadline must fire"
    );
    assert!(!server.custody_fault_pending());
    assert_eq!(unknown["state"], "unknown_outcome");
    assert_eq!(unknown["dispatch_attempts"], 1);
    assert_eq!(server.snapshot()["customer_workspaces_created"], 1);
    let replay = need(
        native_wallets::route(
            state,
            &Method::POST,
            org,
            &["wallet-enrollments", &id.to_string(), "credential"],
            h,
            body,
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(replay["state"], "unknown_outcome");
    assert_eq!(server.snapshot()["customer_workspaces_created"], 1);
    let recovered = need(
        native_wallets::route(
            state,
            &Method::POST,
            org,
            &["wallet-enrollments", &id.to_string(), "reconcile"],
            h,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(recovered["state"], "connected");
    assert_eq!(recovered["dispatch_attempts"], 1);
    assert_eq!(server.snapshot()["customer_workspaces_created"], 1);
    record(
        folder,
        json!({"case":"wallet_creation_reply_timeout_after_provider_commit","status":"PASS",
        "enrollment_id":id,"provider_suborganization":recovered["provider_suborganization"],
        "provider_workspaces_created":1,"dispatch_attempts":1,"retry_did_not_repeat_creation":true,
        "original_customer_reconciled":true,"elapsed_seconds":start.elapsed().as_secs_f64(),"real_provider_requests":0}),
    );
    recovered
}
pub(super) struct Signing<'a> {
    pub org: Uuid,
    pub id: Uuid,
    pub headers: &'a HeaderMap,
    pub key: &'a test_passkeys::Passkey,
    pub counter: u32,
}
pub(super) async fn signing(
    state: &IdentityState,
    server: &server::Server,
    folder: &std::path::Path,
    input: Signing<'_>,
) -> Value {
    let Signing {
        org,
        id,
        headers: h,
        key,
        counter,
    } = input;
    let path = format!("/v1/organizations/{org}/native/payouts/{id}");
    let request = need(
        native_financial::route(
            state,
            &Method::GET,
            &format!("{path}/signing-request"),
            h,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    let original = need(request["original_body"].as_str().ok_or("original request"));
    let body = need(serde_json::to_value(
        key.assertion(original.as_bytes(), counter),
    ));
    let before = server.snapshot();
    server.custody_fault("customer_assertion", "after_commit_timeout");
    let start = Instant::now();
    assert!(
        native_financial::route(
            state,
            &Method::POST,
            &format!("{path}/sign"),
            h,
            body.clone(),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    assert!(
        start.elapsed().as_secs_f64() >= 2.5,
        "actual signing transport deadline must fire"
    );
    assert!(!server.custody_fault_pending());
    let (status,attempts):(String,i32)=need(db::query_as("SELECT state,signing_attempts FROM native_transfers WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!((status.as_str(), attempts), ("signing_unknown", 1));
    assert!(
        native_financial::route(
            state,
            &Method::POST,
            &format!("{path}/sign"),
            h,
            body,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    let activity = server.original_signing_activity(&need(serde_json::from_str(original)));
    let signed = need(
        native_financial::route(
            state,
            &Method::POST,
            &format!("{path}/signature"),
            h,
            activity["activity"]["result"]["signRawPayloadResult"].clone(),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(signed["transfers"][0]["state"], "signed");
    assert_eq!(
        need(
            server.snapshot()["customer_signatures"]
                .as_u64()
                .ok_or("signatures")
        ) - need(before["customer_signatures"].as_u64().ok_or("signatures")),
        1
    );
    record(
        folder,
        json!({"case":"delayed_signing_reply_retains_one_original_signature","status":"PASS",
        "transfer_id":id,"provider_activity_id":activity["activity"]["id"],"original_request_sha256":crypto::hash(original),
        "signing_attempts":1,"provider_signatures":1,"unsafe_resigning_denied":true,"original_signature_recovered":true,
        "elapsed_seconds":start.elapsed().as_secs_f64(),"real_provider_requests":0}),
    );
    need(
        native_financial::route(
            state,
            &Method::POST,
            &format!("{path}/dispatch"),
            h,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    )
}
