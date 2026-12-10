use super::*;
#[test]
fn restriction_transitions_require_a_recorded_reinstatement() {
    let states = [
        "active",
        "under_review",
        "restricted",
        "suspended",
        "reinstated",
    ];
    let allowed = [
        ("active", "under_review"),
        ("active", "restricted"),
        ("active", "suspended"),
        ("reinstated", "active"),
        ("reinstated", "under_review"),
        ("reinstated", "restricted"),
        ("reinstated", "suspended"),
        ("under_review", "restricted"),
        ("under_review", "suspended"),
        ("under_review", "reinstated"),
        ("restricted", "under_review"),
        ("restricted", "suspended"),
        ("restricted", "reinstated"),
        ("suspended", "under_review"),
        ("suspended", "reinstated"),
    ];
    for from in states {
        for to in states {
            assert_eq!(
                transition(from, to),
                allowed.contains(&(from, to)),
                "{from} -> {to}"
            );
        }
    }
    for invalid in ["closed", "unknown", "ACTIVE", "", "active\0"] {
        for state in states {
            assert!(!transition(state, invalid));
            assert!(!transition(invalid, state));
        }
    }
}
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("RSG-01 staff restriction: {e:?}"))
}
async fn fixture(state: &IdentityState, label: &str) -> (Uuid, Uuid, HeaderMap) {
    let user = Uuid::new_v4();
    let email = format!("rsg01-{user}@example.test");
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'RSG01 staff fixture','unusable-QA-hash',true,$3)").bind(user).bind(&email).bind(vec![1u8]).execute(&state.pool).await);
    need(
        access_operator(
            &state.pool,
            &state.config,
            vec![
                "grant-restrictions-reviewer".into(),
                email,
                format!("RSG01-fixture-review-{label}"),
            ],
        )
        .await,
    );
    let session = Uuid::new_v4();
    let token = crypto::random_token();
    need(db::query("INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified,audience,expires_at,staff_mfa_verified_at) VALUES($1,$2,$3,true,'staff',clock_timestamp()+interval '30 minutes',clock_timestamp())").bind(session).bind(user).bind(crypto::hash(&token)).execute(&state.pool).await);
    let mut h = HeaderMap::new();
    h.insert(
        "cookie",
        need(format!("__Host-azums_staging_staff={token}").parse()),
    );
    (user, session, h)
}
fn keyed(h: &HeaderMap, label: &str) -> HeaderMap {
    let mut h = h.clone();
    h.insert(
        "idempotency-key",
        need(format!("rsg01_restriction_{label}").parse()),
    );
    h
}
fn body(revision: i64, target: &str) -> Value {
    json!({"expected_revision":revision,"state":target,"reason":"RSG01 isolated local authorized restriction test","case_reference":"RSG01-local-case-01"})
}
async fn invoke(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    method: Method,
    input: Value,
) -> Result<Reply> {
    super::super::route(
        state,
        &method,
        &format!("/v1/internal/organizations/{org}/restrictions"),
        h,
        input,
        Uuid::new_v4(),
    )
    .await
}
async fn assert_held(state: &IdentityState, org: Uuid, customer: &HeaderMap) {
    let mut tx = need(state.pool.begin().await);
    assert!(
        native_financial::new_work(&mut tx, state, org)
            .await
            .is_err()
    );
    need(tx.rollback().await);
    assert!(
        native_financial::route(
            state,
            &Method::GET,
            &format!("/v1/organizations/{org}/native/records"),
            customer,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_ok()
    );
}
pub(in crate::staff) async fn assert_lifecycle(
    state: &IdentityState,
    org: Uuid,
    _customer_user: Uuid,
    customer: &HeaderMap,
) -> Value {
    let (a, session_a, ha) = fixture(state, "first").await;
    let (b, _session_b, hb) = fixture(state, "second").await;
    let before:Vec<(Uuid,String,i32,i32)>=need(db::query_as("SELECT id,state,signing_attempts,dispatch_attempts FROM native_transfers WHERE organization_id=$1 ORDER BY id").bind(org).fetch_all(&state.pool).await);
    let read = need(invoke(state, &ha, org, Method::GET, json!({})).await);
    assert_eq!(read.body["state"], "active");
    assert_eq!(read.body["revision"], 0);
    assert!(
        invoke(state, customer, org, Method::POST, body(0, "suspended"))
            .await
            .is_err()
    );
    let mut key = ha.clone();
    key.insert(
        "authorization",
        need("Bearer not-a-staff-credential".parse()),
    );
    assert!(
        invoke(state, &key, org, Method::POST, body(0, "suspended"))
            .await
            .is_err()
    );
    need(
        db::query(
            "UPDATE iam_sessions SET mfa_verified=false,staff_mfa_verified_at=NULL WHERE id=$1",
        )
        .bind(session_a)
        .execute(&state.pool)
        .await,
    );
    assert!(
        invoke(state, &ha, org, Method::GET, json!({}))
            .await
            .is_err()
    );
    need(db::query("UPDATE iam_sessions SET mfa_verified=true,staff_mfa_verified_at=clock_timestamp()-interval '6 minutes' WHERE id=$1").bind(session_a).execute(&state.pool).await);
    assert!(
        invoke(
            state,
            &keyed(&ha, "old_mfa"),
            org,
            Method::POST,
            body(0, "under_review")
        )
        .await
        .is_err()
    );
    assert_eq!(
        need(invoke(state, &ha, org, Method::GET, json!({})).await).body["can_write"],
        false
    );
    need(
        db::query("UPDATE iam_sessions SET staff_mfa_verified_at=clock_timestamp() WHERE id=$1")
            .bind(session_a)
            .execute(&state.pool)
            .await,
    );
    let first_headers = keyed(&ha, "first");
    let first_body = body(0, "under_review");
    let first =
        need(invoke(state, &first_headers, org, Method::POST, first_body.clone()).await).body;
    assert_eq!(first["revision"], 1);
    assert_eq!(first["state"], "under_review");
    assert_held(state, org, customer).await;
    let restricted = need(
        invoke(
            state,
            &keyed(&ha, "second"),
            org,
            Method::POST,
            body(1, "restricted"),
        )
        .await,
    )
    .body;
    assert_eq!(restricted["state"], "restricted");
    assert_held(state, org, customer).await;
    // Earlier replay stays exactly original even after a later restriction.
    assert_eq!(
        need(invoke(state, &first_headers, org, Method::POST, first_body.clone()).await).body,
        first
    );
    assert!(
        invoke(
            state,
            &first_headers,
            org,
            Method::POST,
            body(0, "suspended")
        )
        .await
        .is_err()
    );
    let h1 = keyed(&ha, "conflict_a");
    let h2 = keyed(&hb, "conflict_b");
    let (left, right) = tokio::join!(
        invoke(state, &h1, org, Method::POST, body(2, "suspended")),
        invoke(state, &h2, org, Method::POST, body(2, "under_review"))
    );
    assert_eq!(
        usize::from(left.is_ok()) + usize::from(right.is_ok()),
        1,
        "one conflicting administrator revision wins"
    );
    assert!(matches!(
        (&left, &right),
        (Ok(_), Err(Error(StatusCode::CONFLICT, _))) | (Err(Error(StatusCode::CONFLICT, _)), Ok(_))
    ));
    let current = need(invoke(state, &ha, org, Method::GET, json!({})).await).body;
    let mut revision = need(current["revision"].as_i64().ok_or("revision"));
    if current["state"] != "suspended" {
        need(
            invoke(
                state,
                &keyed(&ha, "suspend"),
                org,
                Method::POST,
                body(revision, "suspended"),
            )
            .await,
        );
        revision += 1;
    }
    assert_held(state, org, customer).await;
    // An out-of-band operational flag cannot override retained staff policy.
    need(
        db::query("UPDATE organizations SET status='active' WHERE id=$1")
            .bind(org)
            .execute(&state.pool)
            .await,
    );
    assert_held(state, org, customer).await;
    need(
        db::query("UPDATE organizations SET status='suspended' WHERE id=$1")
            .bind(org)
            .execute(&state.pool)
            .await,
    );
    need(
        invoke(
            state,
            &keyed(&ha, "reinstate"),
            org,
            Method::POST,
            body(revision, "reinstated"),
        )
        .await,
    );
    revision += 1;
    let mut tx = need(state.pool.begin().await);
    need(native_financial::new_work(&mut tx, state, org).await);
    need(tx.rollback().await);
    need(
        invoke(
            state,
            &keyed(&ha, "active"),
            org,
            Method::POST,
            body(revision, "active"),
        )
        .await,
    );
    revision += 1;
    // Audit failure must roll back both status and history. This temporary
    // fault exists only in the disposable QA database and is removed below.
    need(db::query("CREATE FUNCTION rsg01_reject_restriction_audit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.action='staff.organization_restriction_changed' THEN RAISE EXCEPTION 'RSG01 audit outage'; END IF;RETURN NEW;END;$$").execute(&state.pool).await);
    need(db::query("CREATE TRIGGER rsg01_audit_fault BEFORE INSERT ON iam_audit FOR EACH ROW EXECUTE FUNCTION rsg01_reject_restriction_audit()").execute(&state.pool).await);
    assert!(
        invoke(
            state,
            &keyed(&ha, "audit_fail"),
            org,
            Method::POST,
            body(revision, "under_review")
        )
        .await
        .is_err()
    );
    need(
        db::query("DROP TRIGGER rsg01_audit_fault ON iam_audit")
            .execute(&state.pool)
            .await,
    );
    need(
        db::query("DROP FUNCTION rsg01_reject_restriction_audit()")
            .execute(&state.pool)
            .await,
    );
    let current = need(invoke(state, &ha, org, Method::GET, json!({})).await).body;
    assert_eq!(current["revision"], revision);
    assert_eq!(current["state"], "active");
    // A live cookie cannot retain a revoked explicit capability.
    need(db::query("INSERT INTO iam_staff_restriction_grants(id,user_id,granted,operator_reference) VALUES($1,$2,false,'RSG01 revoked test grant')").bind(Uuid::new_v4()).bind(a).execute(&state.pool).await);
    assert!(
        invoke(
            state,
            &keyed(&ha, "revoked"),
            org,
            Method::POST,
            body(revision, "under_review")
        )
        .await
        .is_err()
    );
    assert!(
        invoke(state, &ha, org, Method::GET, json!({}))
            .await
            .is_ok()
    );
    let grant = need(
        crate::staff::access_operator(
            &state.pool,
            &state.config,
            vec![
                "grant-restrictions-reviewer".into(),
                format!("rsg01-{a}@example.test"),
                "RSG01 explicit bootstrap review".into(),
            ],
        )
        .await,
    );
    assert_eq!(grant["organization_restrictions_write"], true);
    assert!(
        invoke(state, &ha, org, Method::GET, json!({}))
            .await
            .is_err(),
        "new write grant invalidates old sessions"
    );
    let fresh = {
        let mut conn = need(state.pool.acquire().await);
        need(crate::staff::issue(&mut conn, a, true).await)
    };
    let mut fresh_headers = ha.clone();
    fresh_headers.insert(
        "cookie",
        need(format!("__Host-azums_staging_staff={fresh}").parse()),
    );
    assert_eq!(
        need(invoke(state, &fresh_headers, org, Method::GET, json!({})).await).body["can_write"],
        true
    );
    let reviewer_session = need(
        crate::staff::route(
            state,
            &Method::GET,
            "/v1/internal/session",
            &fresh_headers,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    )
    .body;
    assert_eq!(reviewer_session["role"], "organization_reviewer");
    assert!(
        reviewer_session["permissions"]
            .as_array()
            .is_some_and(|p| p.contains(&json!(PERMISSION)))
    );
    need(
        crate::staff::access_operator(
            &state.pool,
            &state.config,
            vec![
                "grant-platform-readonly".into(),
                format!("rsg01-{a}@example.test"),
            ],
        )
        .await,
    );
    assert!(
        invoke(state, &fresh_headers, org, Method::GET, json!({}))
            .await
            .is_err(),
        "downgrade revokes sessions and write scope"
    );
    let after:Vec<(Uuid,String,i32,i32)>=need(db::query_as("SELECT id,state,signing_attempts,dispatch_attempts FROM native_transfers WHERE organization_id=$1 ORDER BY id").bind(org).fetch_all(&state.pool).await);
    assert_eq!(
        before, after,
        "restriction/reinstatement cannot revive original financial attempts"
    );
    let audit:i64=need(db::query_scalar("SELECT count(*) FROM iam_audit WHERE organization_id=$1 AND action='staff.organization_restriction_changed' AND actor_id IN ($2,$3)").bind(org).bind(a).bind(b).fetch_one(&state.pool).await);
    assert_eq!(audit, revision);
    assert!(
        db::query("DELETE FROM organization_restriction_history WHERE organization_id=$1")
            .bind(org)
            .execute(&state.pool)
            .await
            .is_err()
    );
    assert!(
        db::query("UPDATE iam_staff_restriction_grants SET granted=true WHERE user_id=$1")
            .bind(a)
            .execute(&state.pool)
            .await
            .is_err()
    );
    json!({"status":"PASS","case":"approved_staff_restriction_lifecycle","states":["active","under_review","restricted","suspended","reinstated"],"transitions":revision,"conflicting_administrators":2,"immutable_original_replay":true,"stale_and_missing_mfa_rejected":true,"revocation_rechecked":true,"audit_failure_rolls_back":true,"monitoring_preserved":true,"no_financial_attempt_revived":true,"real_staff_grants_created":0,"view":current,"first_transition":first,"reviewer_session":reviewer_session})
}
