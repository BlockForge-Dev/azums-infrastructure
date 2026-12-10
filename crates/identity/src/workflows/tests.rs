use super::*;

fn source(kind: &str, state: &str) -> Source {
    Source {
        id: Uuid::new_v4(),
        kind: kind.into(),
        state: state.into(),
        created_at: "2026-11-20T00:00:00Z".into(),
        created_us: 1,
        amount_raw: None,
        currency: None,
        receipt_id: None,
        parent_id: None,
        guard_closed: false,
        unexpired: true,
        proof_exists: false,
    }
}
#[test]
fn cross_chain_parent_observations_do_not_certify_business_settlement_or_internal_legs() {
    let mut parent = source("native_cross_chain", "completed");
    assert_eq!(phase(&parent), "needs_review");
    parent.proof_exists = true;
    let doc = document(&parent).unwrap_or_else(|_| panic!("isolated parent projection"));
    assert_eq!(doc["source_href"], "/app/cross-chain");
    assert_eq!(doc["phase"], "recorded");
    assert_eq!(doc["stablecoin_settlement_asserted"], false);
    assert_eq!(doc["customer_ledger_credit_asserted"], false);
    parent.state = "awaiting_destination".into();
    assert_eq!(phase(&parent), "in_progress");
    parent.state = "completed_fee_review".into();
    assert_eq!(phase(&parent), "needs_review");
    parent.state = "unknown_outcome".into();
    assert_eq!(phase(&parent), "needs_review");
    parent.state = "closed_before_burn".into();
    assert_eq!(phase(&parent), "cancelled");
}
#[test]
fn acceptance_submission_verification_and_business_fulfillment_stay_distinct() {
    let mut s = source("subscription_payment", "paid");
    assert_eq!(phase(&s), "needs_review");
    s.proof_exists = true;
    assert_eq!(phase(&s), "verified");
    s.state = "reversed".into();
    assert_eq!(phase(&s), "reversed");
    s.state = "initialization_unknown".into();
    assert_eq!(phase(&s), "needs_review");
    let mut wallet = source("wallet_enrollment", "awaiting_manual_approval");
    assert_eq!(phase(&wallet), "awaiting_authorization");
    wallet.guard_closed = true;
    assert_eq!(phase(&wallet), "needs_review");
    wallet.guard_closed = false;
    wallet.unexpired = false;
    assert_eq!(phase(&wallet), "expired");
    wallet.state = "connected".into();
    assert_eq!(phase(&wallet), "needs_review");
    wallet.proof_exists = true;
    assert_eq!(phase(&wallet), "verified");
    for state in ["connected", "new_unrecognized_state"] {
        let s = source("subscription_setup", state);
        assert_ne!(phase(&s), "verified");
    }
    let mut amount = source("subscription_payment", "paid");
    amount.proof_exists = true;
    amount.amount_raw = Some("9007199254740993".into());
    amount.currency = Some("NGN".into());
    let d = document(&amount).unwrap_or_else(|_| panic!("isolated exact amount"));
    assert_eq!(d["amount"]["raw"], "9007199254740993");
    assert_eq!(d["amount"]["decimals"], 2);
    assert_eq!(d["stablecoin_settlement_asserted"], false);
    assert_eq!(d["customer_ledger_credit_asserted"], false);
    amount.amount_raw = Some("09007199254740993".into());
    assert!(document(&amount).is_err());
}
#[test]
fn native_activity_preserves_token_precision_and_never_claims_business_settlement() {
    let mut s = source("native_deposit", "finalized_observation");
    s.amount_raw = Some(
        "115792089237316195423570985008687907853269984665640564039457584007913129639935".into(),
    );
    s.currency = Some("USDC".into());
    let value = document(&s).unwrap_or_else(|_| panic!("native exact amount"));
    assert_eq!(value["amount"]["decimals"], 6);
    assert_eq!(value["amount"]["kind"], "token_raw");
    assert_eq!(value["service"], "collections");
    assert_eq!(value["phase"], "recorded");
    assert_eq!(value["stablecoin_settlement_asserted"], false);
    s.currency = Some("USD".into());
    assert!(document(&s).is_err());
    let mut t = source("native_transfer", "finalized");
    assert_eq!(phase(&t), "needs_review");
    t.proof_exists = true;
    assert_eq!(phase(&t), "recorded");
    t.state = "finalized_failed".into();
    assert_eq!(phase(&t), "failed");
}
#[test]
fn read_routes_and_cursors_never_create_authority_or_cross_tenants() {
    let org = Uuid::new_v4();
    let base = format!("/v1/organizations/{org}");
    for route in [
        "services",
        "workflows",
        "workflows/page/token",
        "workflows/wallet_enrollment/00000000-0000-4000-8000-000000000001",
        "reliability",
    ] {
        assert!(path(&format!("{base}/{route}")));
    }
    assert!(!path(&format!("{base}/workflows/enable")));
    assert!(!path("/v1/organizations/invalid/services"));
    let c = Cursor {
        organization_id: org,
        environment: "staging".into(),
        through_us: 10,
        before_us: 9,
        before_kind: "wallet_enrollment".into(),
        before_id: Uuid::new_v4(),
    };
    let encoded = c.encode().unwrap_or_else(|_| panic!("cursor"));
    assert!(Cursor::decode(&encoded, org, "staging", 10).is_ok());
    assert!(Cursor::decode(&encoded, Uuid::new_v4(), "staging", 10).is_err());
    assert!(Cursor::decode(&encoded, org, "production", 10).is_err());
    assert!(Cursor::decode(&encoded, org, "staging", 9).is_err());
    assert!(Cursor::decode(&(encoded + "="), org, "staging", 10).is_err());
}

pub(crate) async fn assert_storage_boundaries(stage: &IdentityState) {
    #[track_caller]
    fn need<T, E: std::fmt::Debug>(value: std::result::Result<T, E>) -> T {
        value.unwrap_or_else(|e| panic!("isolated workflow read boundary: {e:?}"))
    }
    let pool = &stage.pool;
    let user = Uuid::new_v4();
    let other = Uuid::new_v4();
    let org = Uuid::new_v4();
    let foreign = Uuid::new_v4();
    for (id, email) in [
        (user, "workflow-owner@example.test"),
        (other, "workflow-other@example.test"),
    ] {
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'Workflow QA','unusable-test-hash',true,$3)").bind(id).bind(email).bind(vec![1u8]).execute(pool).await);
    }
    for id in [org, foreign] {
        need(
            db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated workflow QA')")
                .bind(id)
                .execute(pool)
                .await,
        );
    }
    for id in [user, other] {
        need(
            db::query("INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,$3)")
                .bind(org)
                .bind(id)
                .bind(if id == user { "owner" } else { "admin" })
                .execute(pool)
                .await,
        );
    }
    let token = crypto::random_token();
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(user)
        .bind(crypto::hash(&token))
        .execute(pool)
        .await,
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        "cookie",
        need(format!("__Host-azums_staging_session={token}").parse()),
    );
    let base = format!("/v1/organizations/{org}");
    let now = now();
    let stamp = format!("{}", now.saturating_sub(2));
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,created_at) SELECT gen_random_uuid(),$1,$2,'staging','workflow_'||n,md5(n::text)||md5(n::text),md5(n::text)||md5(n::text),'isolated-public-challenge','https://staging.getazums.com','awaiting_credential',to_timestamp($3::bigint) FROM generate_series(1,100)n").bind(org).bind(user).bind(stamp.parse::<i64>().unwrap_or(0)).execute(pool).await);
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state) VALUES($1,$2,$3,'staging','other_owner',$4,$4,'isolated','https://staging.getazums.com','awaiting_credential')").bind(Uuid::new_v4()).bind(org).bind(other).bind(crypto::hash("other-owner")).execute(pool).await);
    let catalog = need(route(stage, &Method::GET, &format!("{base}/services"), &headers).await);
    assert_eq!(catalog["services"].as_array().map(Vec::len), Some(12));
    assert_eq!(catalog["availability_grants_execution_authority"], false);
    let mut page = need(route(stage, &Method::GET, &format!("{base}/workflows"), &headers).await);
    let mut ids = std::collections::BTreeSet::new();
    let mut pages = 0;
    loop {
        pages += 1;
        for row in need(page["operations"].as_array().ok_or(())) {
            assert_eq!(row["kind"], "wallet_enrollment");
            assert!(ids.insert(row["id"].as_str().unwrap_or("invalid").to_owned()));
            assert!(row.get("credential_id").is_none() && row.get("challenge").is_none());
        }
        let Some(next) = page["next_cursor"].as_str() else {
            break;
        };
        page = need(
            route(
                stage,
                &Method::GET,
                &format!("{base}/workflows/page/{next}"),
                &headers,
            )
            .await,
        );
        assert!(pages < 5);
    }
    assert_eq!(ids.len(), 100);
    assert_eq!(pages, 2);
    let id = need(ids.iter().next().ok_or(()));
    let detail = need(
        route(
            stage,
            &Method::GET,
            &format!("{base}/workflows/wallet_enrollment/{id}"),
            &headers,
        )
        .await,
    );
    assert_eq!(detail["id"], id.as_str());
    assert!(
        route(
            stage,
            &Method::GET,
            &format!("/v1/organizations/{foreign}/workflows"),
            &headers
        )
        .await
        .is_err()
    );
    assert!(
        route(stage, &Method::POST, &format!("{base}/workflows"), &headers)
            .await
            .is_err()
    );
    let reliability = need(
        route(
            stage,
            &Method::GET,
            &format!("{base}/reliability"),
            &headers,
        )
        .await,
    );
    assert_eq!(reliability["counts"]["visible_operations"], 100);
    assert!(
        need(reliability["metrics"].as_array().ok_or(()))
            .iter()
            .all(|m| m["value"].is_null())
    );
    let key = crypto::random_token();
    let raw = format!("azums_staging_{key}");
    need(db::query("INSERT INTO iam_api_keys(id,organization_id,name,token_hash,prefix,scopes,environment,created_by,expires_at) VALUES($1,$2,'Workflow scope QA',$3,$4,$5,'staging',$6,now()+interval '1 hour')").bind(Uuid::new_v4()).bind(org).bind(crypto::hash(&raw)).bind("azums_staging_qa").bind(vec!["organization:read","wallets:read"]).bind(user).execute(pool).await);
    let mut api = headers.clone();
    api.insert("authorization", need(format!("Bearer {raw}").parse()));
    let scoped = need(route(stage, &Method::GET, &format!("{base}/workflows"), &api).await);
    assert_eq!(
        scoped["operations"].as_array().map(Vec::len),
        Some(0),
        "API key cannot borrow the human cookie to enumerate enrollments"
    );
    let cat = need(route(stage, &Method::GET, &format!("{base}/services"), &api).await);
    let bill = need(cat["services"].as_array().ok_or(()))
        .iter()
        .find(|s| s["id"] == "billing");
    assert_eq!(need(bill.ok_or(()))["read_access"], false);
    // A genuine accounting schema record, not a legacy financial fixture. The
    // original production record must remain invisible in this staging realm.
    let payment = Uuid::new_v4();
    need(db::query("INSERT INTO commercial_checkouts(id,organization_id,buyer_id,environment,catalog_version,plan_id,plan_document,plan_sha256,amount_minor,currency,buyer_email,provider_reference,idempotency_hash,request_sha256,state) SELECT $1,$2,$3,'staging',catalog_version,plan_id,plan_document,plan_sha256,amount_minor,currency,'workflow-owner@example.test',$4,$5,$5,'initialization_unknown' FROM commercial_checkouts WHERE environment='production' LIMIT 1").bind(payment).bind(org).bind(user).bind(format!("azums-staging-{payment}")).bind(crypto::hash(&payment.to_string())).execute(pool).await);
    let read = need(
        route(
            stage,
            &Method::GET,
            &format!("{base}/workflows/subscription_payment/{payment}"),
            &headers,
        )
        .await,
    );
    assert_eq!(read["amount"]["raw"], "9007199254740993");
    assert_eq!(read["phase"], "needs_review");
    assert_eq!(read["receipt_id"], Value::Null);
    assert_eq!(read["stablecoin_settlement_asserted"], false);
    let counts = need(
        route(
            stage,
            &Method::GET,
            &format!("{base}/reliability"),
            &headers,
        )
        .await,
    );
    assert_eq!(counts["counts"]["visible_operations"], 101);
    assert_eq!(counts["counts"]["unresolved_operations"], 1);
    assert_eq!(counts["counts"]["verified_subscription_payments"], 0);
    let hidden = need(route(stage, &Method::GET, &format!("{base}/workflows"), &api).await);
    assert_eq!(hidden["operations"], json!([]));
    let billing_key = format!("azums_staging_{}", crypto::random_token());
    need(db::query("INSERT INTO iam_api_keys(id,organization_id,name,token_hash,prefix,scopes,environment,created_by,expires_at) VALUES($1,$2,'Workflow billing QA',$3,'azums_staging_bill_qa',$4,'staging',$5,now()+interval '1 hour')").bind(Uuid::new_v4()).bind(org).bind(crypto::hash(&billing_key)).bind(vec!["organization:read","billing:read"]).bind(user).execute(pool).await);
    let mut billing_headers = headers.clone();
    billing_headers.insert(
        "authorization",
        need(format!("Bearer {billing_key}").parse()),
    );
    let billed = need(
        route(
            stage,
            &Method::GET,
            &format!("{base}/workflows"),
            &billing_headers,
        )
        .await,
    );
    assert_eq!(billed["operations"].as_array().map(Vec::len), Some(1));
    assert_eq!(billed["operations"][0]["id"], json!(payment));
    assert_eq!(billed["operations"][0]["amount"]["raw"], "9007199254740993");
    assert!(
        route(
            stage,
            &Method::GET,
            &format!("{base}/workflows/subscription_payment/{payment}"),
            &api
        )
        .await
        .is_err()
    );
    need(
        db::query("UPDATE iam_sessions SET mfa_verified=false WHERE token_hash=$1")
            .bind(crypto::hash(&token))
            .execute(pool)
            .await,
    );
    assert!(
        route(stage, &Method::GET, &format!("{base}/workflows"), &headers)
            .await
            .is_err()
    );
}
