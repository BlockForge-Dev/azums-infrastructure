//! Disposable database proofs; these signatures certify no genuine provider run.
use super::*;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated native outcomes: {e:?}"))
}
pub(crate) async fn assert_storage(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    kind: &str,
    id: Uuid,
    status: Status,
) -> Value {
    let issuer = need(Issuer::from_seed("staging", &[91; 32]));
    let initial = need(preview(state, org, kind, id).await);
    let initial = initial["source"].clone();
    assert_eq!(
        initial["facts"]["status"],
        need(serde_json::to_value(&status))
    );
    let body = json!({"expected_source_sha256":initial["source_sha256"]});
    let mut headers = h.clone();
    headers.insert("idempotency-key", need(format!("receipt_{id}").parse()));
    let (a, b) = tokio::join!(
        issue_with(
            state,
            org,
            user,
            kind,
            id,
            &headers,
            body.clone(),
            Uuid::new_v4(),
            Some(&issuer)
        ),
        issue_with(
            state,
            org,
            user,
            kind,
            id,
            &headers,
            body.clone(),
            Uuid::new_v4(),
            Some(&issuer)
        )
    );
    let a = need(a);
    assert_eq!(a, need(b));
    let signed: Signed = need(serde_json::from_value(a["receipt"].clone()));
    need(signed.verify(org, "staging", id, kind, &issuer.public_key()));
    assert_eq!(signed.document.facts.status, status);
    assert!(
        !signed.document.customer_ledger_credit_verified
            && !signed.document.business_fulfillment_verified
            && !signed.document.independent_finality_certified
    );
    let receipt_id = signed.document.receipt_id;
    assert!(receipt(state, Uuid::new_v4(), receipt_id).await.is_err());
    let input = json!({"expected_source_sha256":initial["source_sha256"],"kind":"business_fulfillment","reference":"ISOLATED-LEDGER-REFERENCE","statement":"Business reports fulfillment. This is not an independently verified delivery.","supersedes":null});
    let mut ah = h.clone();
    ah.insert("idempotency-key", need(format!("assertion_{id}").parse()));
    let (x, y) = tokio::join!(
        assertion(
            state,
            org,
            user,
            kind,
            id,
            &ah,
            input.clone(),
            Uuid::new_v4()
        ),
        assertion(
            state,
            org,
            user,
            kind,
            id,
            &ah,
            input.clone(),
            Uuid::new_v4()
        )
    );
    let x = need(x);
    need(y);
    assert_eq!(x["source"]["assertions"].as_array().map(Vec::len), Some(1));
    assert_ne!(x["source"]["source_sha256"], initial["source_sha256"]);
    // A later business assertion cannot rewrite the original signed financial state.
    assert_eq!(need(receipt(state, org, receipt_id).await), a);
    assert_eq!(
        need(
            issue(
                state,
                org,
                user,
                kind,
                id,
                &headers,
                body.clone(),
                Uuid::new_v4()
            )
            .await
        ),
        a
    );
    let mut ah2 = h.clone();
    ah2.insert(
        "idempotency-key",
        need(format!("stale_receipt_{id}").parse()),
    );
    assert!(
        issue_with(
            state,
            org,
            user,
            kind,
            id,
            &ah2,
            body,
            Uuid::new_v4(),
            Some(&issuer)
        )
        .await
        .is_err()
    );
    let mut changed = input;
    changed["statement"] = json!("A replacement must use an explicit correction.");
    assert!(
        assertion(state, org, user, kind, id, &ah, changed, Uuid::new_v4())
            .await
            .is_err()
    );
    ah2.insert("idempotency-key", need(format!("correction_{id}").parse()));
    let corrected=need(assertion(state,org,user,kind,id,&ah2,json!({"expected_source_sha256":x["source"]["source_sha256"],"kind":"business_fulfillment","reference":"CORRECTION","statement":"Earlier business claim withdrawn by its author.","supersedes":x["source"]["assertions"][0]["id"]}),Uuid::new_v4()).await);
    assert_eq!(
        corrected["source"]["assertions"].as_array().map(Vec::len),
        Some(2)
    );
    ah2.insert("idempotency-key", need(format!("new_receipt_{id}").parse()));
    let new = need(
        issue_with(
            state,
            org,
            user,
            kind,
            id,
            &ah2,
            json!({"expected_source_sha256":corrected["source"]["source_sha256"]}),
            Uuid::new_v4(),
            Some(&issuer),
        )
        .await,
    );
    let signed: Signed = need(serde_json::from_value(new["receipt"].clone()));
    need(signed.verify(org, "staging", id, kind, &issuer.public_key()));
    for sql in [
        "DELETE FROM native_outcome_receipts WHERE organization_id=$1",
        "UPDATE native_outcome_receipts SET document='{}' WHERE organization_id=$1",
        "DELETE FROM native_business_assertions WHERE organization_id=$1",
        "UPDATE native_business_assertions SET kind='customer_ledger_credit' WHERE organization_id=$1",
    ] {
        assert!(db::query(sql).bind(org).execute(&state.pool).await.is_err());
    }
    if let Ok(path) = std::env::var("AZUMS_TEST_NATIVE_RECEIPT_EVIDENCE") {
        let mut values: Vec<Value> = std::fs::read(&path)
            .ok()
            .map(|b| need(serde_json::from_slice(&b)))
            .unwrap_or_default();
        values.push(json!({"expected_organization_id":org,"expected_source_id":id,"expected_source_kind":kind,"trusted_issuer_key":issuer.public_key(),"response":new}));
        need(std::fs::write(path, need(serde_json::to_vec(&values))));
    }
    new
}
