//! Isolated storage/protocol vectors. Never customer or provider acceptance.
use super::*;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated Base account storage: {e:?}"))
}
fn copy(r: &Registration) -> Registration {
    Registration {
        input: Create {
            wallet_id: r.input.wallet_id,
            address: r.input.address.clone(),
            salt: r.input.salt.clone(),
        },
        owner: r.owner.clone(),
        review: r.review.clone(),
        proof: r.proof.clone(),
    }
}
pub(crate) async fn assert_storage(state: &IdentityState) {
    let (org, user, enrollment, wallet) = (
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    let owner = format!("0x{}", &crypto::hash(&wallet.to_string())[..40]);
    let address = format!("0x{}", &crypto::hash(&org.to_string())[..40]);
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated smart account QA')")
            .bind(org)
            .execute(&state.pool)
            .await,
    );
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'QA','unusable-test-hash',true,$3)").bind(user).bind(format!("smart-{user}@example.test")).bind(vec![1u8]).execute(&state.pool).await);
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(org)
        .bind(user)
        .execute(&state.pool)
        .await,
    );
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging','isolated_smart_account',$4,$4,'isolated','https://staging.getazums.com','connected',$5,$6,$7)").bind(enrollment).bind(org).bind(user).bind(crypto::hash(&wallet.to_string())).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(&state.pool).await);
    need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(&owner).execute(&state.pool).await);
    let token = crypto::random_token();
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(user)
        .bind(crypto::hash(&token))
        .execute(&state.pool)
        .await,
    );
    let mut h = HeaderMap::new();
    h.insert(
        "cookie",
        need(format!("__Host-azums_staging_session={token}").parse()),
    );
    h.insert(
        "idempotency-key",
        need("isolated_smart_account_original".parse()),
    );
    let k = need(key(&h));
    let review_id = Uuid::new_v4();
    let epoch = now();
    let review=json!({"purpose":"azums_base_light_v2_code_review","environment":"staging","approval_id":review_id,"issued_at_epoch":epoch-1,"expires_at_epoch":epoch+3600,"light_account_release":azums_providers::native::paymaster::LIGHT_RELEASE,"factory_code_sha256":"11".repeat(32),"implementation_code_sha256":"22".repeat(32),"proxy_code_sha256":"33".repeat(32),"entry_point_code_sha256":"44".repeat(32)}).to_string();
    let proof = json!({"network":"base_sepolia","owner":owner,"account":address,"salt":"0","nonce":"18446744073709551615","asset":"USDC","decimals":6,"usdc_raw":"9007199254740993","native_wei_raw":"0","position":100,"block_hash":format!("0x{}","55".repeat(32)),"code_approval_id":review_id,"code_approval_sha256":crypto::hash(&review),"observed_at_epoch":epoch,"evidence_sha256":crypto::hash("isolated protocol/storage vector, no genuine provider acceptance"),"basis":"single_provider_finalized_account_code_and_owner","ownership_verified":true,"provider_sponsorship_verified":false,"financial_admission_authorized":false,"signing_authorization_granted":false,"independent_finality_certified":false});
    let r = Registration {
        input: Create {
            wallet_id: wallet,
            address: address.clone(),
            salt: "0".into(),
        },
        owner,
        review,
        proof,
    };
    let (a, b) = tokio::join!(
        retain(state, org, user, &h, &k, copy(&r), Uuid::new_v4()),
        retain(state, org, user, &h, &k, copy(&r), Uuid::new_v4())
    );
    let a = need(a);
    assert_eq!(a, need(b));
    assert_eq!(a["accounts"].as_array().map(Vec::len), Some(1));
    assert_eq!(a["accounts"][0]["usdc_raw"], "9007199254740993");
    assert_eq!(a["accounts"][0]["nonce"], "18446744073709551615");
    assert_eq!(a["execution_available"], false);
    assert_eq!(
        need(replay(state, org, &k, &intent(&r.input)).await),
        Some(a.clone())
    );
    assert!(
        replay(state, org, &k, &crypto::hash("changed intent"))
            .await
            .is_err()
    );
    let id = need(uid(need(a["accounts"][0]["id"].as_str().ok_or("id"))));
    let mut staff_conn = need(state.pool.acquire().await);
    let staff = need(crate::staff_sections::read(&mut staff_conn, &state.config, "wallets").await);
    assert!(
        need(staff["rows"].as_array().ok_or("staff rows"))
            .iter()
            .any(|r| r["id"] == id.to_string() && r["network"] == "Base Sepolia smart account")
    );
    drop(staff_conn);
    let count: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM native_base_account_observations WHERE smart_account_id=$1",
        )
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(count, 1);
    for q in [
        "DELETE FROM native_base_smart_accounts WHERE id=$1",
        "UPDATE native_base_smart_accounts SET salt='1' WHERE id=$1",
    ] {
        assert!(db::query(q).bind(id).execute(&state.pool).await.is_err());
    }
    assert!(
        db::query("DELETE FROM native_base_account_observations WHERE smart_account_id=$1")
            .bind(id)
            .execute(&state.pool)
            .await
            .is_err()
    );
    assert!(
        db::query("DELETE FROM native_base_code_reviews WHERE id=$1")
            .bind(review_id)
            .execute(&state.pool)
            .await
            .is_err()
    );
    let mut bad = copy(&r);
    bad.proof["owner"] = json!(address);
    assert!(
        retain(
            state,
            org,
            user,
            &h,
            &crypto::hash("wrong owner"),
            bad,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    let mut bad = copy(&r);
    bad.proof["financial_admission_authorized"] = json!(true);
    assert!(
        retain(
            state,
            org,
            user,
            &h,
            &crypto::hash("injected authority"),
            bad,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    let wire = need(
        route(
            state,
            &Method::GET,
            &format!("/v1/organizations/{org}/native/gas/base-accounts"),
            &h,
            Value::Null,
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(wire, a);
    let limited = format!("azums_staging_{}", crypto::random_token());
    need(db::query("INSERT INTO iam_api_keys(id,organization_id,name,token_hash,prefix,scopes,environment,created_by,expires_at) VALUES($1,$2,'Isolated smart account scope',$3,'azums_staging_qa',$4,'staging',$5,now()+interval '1 hour')").bind(Uuid::new_v4()).bind(org).bind(crypto::hash(&limited)).bind(vec!["organization:read","collections:read"]).bind(user).execute(&state.pool).await);
    let mut mixed = h.clone();
    mixed.insert("authorization", need(format!("Bearer {limited}").parse()));
    assert!(
        route(
            state,
            &Method::GET,
            &format!("/v1/organizations/{org}/native/gas/base-accounts"),
            &mixed,
            Value::Null,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    if let Ok(path) = std::env::var("AZUMS_TEST_NATIVE_BASE_ACCOUNTS") {
        let mut wire = wire;
        wire["request_id"] = json!(Uuid::new_v4());
        need(std::fs::write(path, need(serde_json::to_vec(&wire))));
    }
    need(
        db::query("UPDATE iam_sessions SET mfa_verified=false WHERE token_hash=$1")
            .bind(crypto::hash(&token))
            .execute(&state.pool)
            .await,
    );
    assert!(
        route(
            state,
            &Method::GET,
            &format!("/v1/organizations/{org}/native/gas/base-accounts"),
            &h,
            Value::Null,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    let effects:i64=need(db::query_scalar("SELECT (SELECT count(*) FROM native_transfers WHERE organization_id=$1)+(SELECT count(*) FROM native_usage_events WHERE organization_id=$1)").bind(org).fetch_one(&state.pool).await);
    assert_eq!(
        effects, 0,
        "registration cannot sign, dispatch or create successful usage"
    );
}
