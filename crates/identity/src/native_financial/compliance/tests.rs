use super::*;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated native compliance: {e:?}"))
}
pub(crate) async fn assert_storage(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    wallet: Uuid,
    transfer: Uuid,
    h: &HeaderMap,
    limited: &HeaderMap,
) -> Value {
    let mut headers = h.clone();
    headers.insert(
        "idempotency-key",
        need("native_compliance_original".parse()),
    );
    let body = json!({"wallet_id":wallet,"recipient":null,"reason":"Customer requested review of outgoing wallet activity."});
    let (a, b) = tokio::join!(
        create(state, org, user, &headers, body.clone(), Uuid::new_v4()),
        create(state, org, user, &headers, body.clone(), Uuid::new_v4())
    );
    let a = need(a);
    let mut held_tx = need(state.pool.begin().await);
    assert!(check_original(&mut held_tx, org, transfer).await.is_err());
    need(held_tx.rollback().await);
    assert!(
        transfers::list(state, org, Some(transfer)).await.is_ok(),
        "monitoring remains readable under a hold"
    );
    assert_eq!(a["id"], need(b)["id"]);
    let id = need(uid(need(a["id"].as_str().ok_or("id"))));
    assert!(
        create(
            state,
            Uuid::new_v4(),
            user,
            &headers,
            body.clone(),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    let mut changed = body;
    changed["reason"] = json!("A changed reason cannot replace the original request.");
    assert!(
        create(state, org, user, &headers, changed, Uuid::new_v4())
            .await
            .is_err()
    );
    let mut tx = need(state.pool.begin().await);
    assert!(check(&mut tx, org, wallet, "any_recipient").await.is_err());
    need(tx.rollback().await);
    // Placement/release never makes provider or sanctions clearance true.
    let view = need(list(state, org).await);
    assert_eq!(view["financial_clearance"], false);
    assert_eq!(view["supported_financial_screening_networks"], json!([]));
    assert_eq!(view["cases"][0]["disposition"], "held");
    let before: String = need(
        db::query_scalar("SELECT state FROM native_transfers WHERE organization_id=$1 AND id=$2")
            .bind(org)
            .bind(transfer)
            .fetch_one(&state.pool)
            .await,
    );
    assert!(transfers::sign(state,org,transfer,json!({"credentialId":"test","authenticatorData":"test","clientDataJson":"test","signature":"test"})).await.is_err());
    assert_eq!(
        before,
        need(
            db::query_scalar::<_, String>(
                "SELECT state FROM native_transfers WHERE organization_id=$1 AND id=$2"
            )
            .bind(org)
            .bind(transfer)
            .fetch_one(&state.pool)
            .await
        )
    );
    let path = format!("/v1/organizations/{org}/native/compliance");
    assert!(route(state,&Method::POST,&path,limited,json!({"wallet_id":wallet,"reason":"Scoped key cannot place financial reviewer holds."}),Uuid::new_v4()).await.is_err());
    let held = need(list(state, org).await);
    let mut review_headers = h.clone();
    review_headers.insert("idempotency-key", need("native_compliance_review".parse()));
    let action = json!({"expected_revision":0,"disposition":"released","reason":"Reviewed the original request; release this manual hold only."});
    let (a, b) = tokio::join!(
        review(
            state,
            org,
            user,
            id,
            &review_headers,
            action.clone(),
            Uuid::new_v4()
        ),
        review(
            state,
            org,
            user,
            id,
            &review_headers,
            action.clone(),
            Uuid::new_v4()
        )
    );
    need(a);
    need(b);
    let mut tx = need(state.pool.begin().await);
    need(check(&mut tx, org, wallet, "any_recipient").await);
    need(tx.rollback().await);
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_compliance_reviews WHERE organization_id=$1 AND case_id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    review_headers.insert("idempotency-key", need("native_compliance_stale".parse()));
    assert!(
        review(
            state,
            org,
            user,
            id,
            &review_headers,
            action,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    for sql in [
        "DELETE FROM native_compliance_cases WHERE organization_id=$1",
        "UPDATE native_compliance_cases SET reason='replacement reason is forbidden' WHERE organization_id=$1",
        "DELETE FROM native_compliance_reviews WHERE organization_id=$1",
        "UPDATE native_compliance_reviews SET disposition='held' WHERE organization_id=$1",
    ] {
        assert!(db::query(sql).bind(org).execute(&state.pool).await.is_err());
    }
    let view = need(list(state, org).await);
    assert_eq!(view["cases"][0]["disposition"], "released");
    assert_eq!(
        view["cases"][0]["history"][0]["reviewed_by"],
        user.to_string()
    );
    assert_eq!(view["financial_clearance"], false);
    if let Ok(path) = std::env::var("AZUMS_TEST_NATIVE_COMPLIANCE_EVIDENCE") {
        need(std::fs::write(
            path,
            need(serde_json::to_vec(&json!({"held":held,"released":view}))),
        ));
    }
    view
}
