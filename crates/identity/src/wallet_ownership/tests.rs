use super::*;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated ownership storage: {e:?}"))
}
pub(crate) async fn assert_storage(state: &IdentityState, org: Uuid, user: Uuid, h: &HeaderMap) {
    let pool = &state.pool;
    let enrollment = Uuid::new_v4();
    let wallet = Uuid::new_v4();
    let token = crypto::random_token();
    let challenge = data_encoding::BASE64URL_NOPAD.encode(&[8u8; 32]);
    let origin = "https://staging.getazums.com";
    let passkey =
        super::super::test_passkeys::Passkey::new(&challenge, origin, Uuid::new_v4().as_bytes());
    let encoded = need(passkey.attestation.registration_json());
    let sha = crypto::hash(&encoded);
    let cipher = need(crypto::seal(
        &state.config.identity_key,
        &format!("wallet-attestation:{org}:{enrollment}"),
        encoded.as_bytes(),
    ));
    let child = Uuid::new_v4();
    let provider_wallet = Uuid::new_v4();
    let root = Uuid::new_v4();
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,credential_id,attestation_sha256,attestation_cipher,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging',$4,$5,$5,$6,$7,'connected',$8,$9,$10,$11,$12,$13)").bind(enrollment).bind(org).bind(user).bind(format!("isolated_ownership_{enrollment}")).bind(crypto::hash(&token)).bind(&challenge).bind(origin).bind(&passkey.attestation.credential_id).bind(&sha).bind(cipher).bind(child).bind(provider_wallet).bind(root).execute(pool).await);
    need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(format!("isolated-public-protocol-{wallet}")).execute(pool).await);
    assert!(!need(verified(state, org, enrollment).await));
    let empty = need(read(state, h, org, wallet).await);
    assert_eq!(empty["ownership_verified"], false);
    assert!(empty["request"].is_null());
    assert!(read(state, h, Uuid::new_v4(), wallet).await.is_err());
    let api_key = format!("azums_staging_{}", crypto::random_token());
    need(db::query("INSERT INTO iam_api_keys(id,organization_id,name,token_hash,prefix,scopes,environment,created_by,expires_at) VALUES($1,$2,'Isolated ownership scope',$3,'azums_staging_qa',$4,'staging',$5,now()+interval '1 hour')").bind(Uuid::new_v4()).bind(org).bind(crypto::hash(&api_key)).bind(vec!["organization:read","wallets:write"]).bind(user).execute(pool).await);
    let mut mixed = h.clone();
    mixed.insert("authorization", need(format!("Bearer {api_key}").parse()));
    assert!(
        read(state, &mixed, org, wallet).await.is_err(),
        "an authorized key cannot borrow its owner's human cookie to prove custody"
    );
    let mut headers = h.clone();
    headers.insert("idempotency-key", need("ownership_first_request".parse()));
    let (a, b) = tokio::join!(
        begin(state, &headers, org, wallet, json!({})),
        begin(state, &headers, org, wallet, json!({}))
    );
    let a = need(a);
    let mut replay = need(b);
    assert!(replay["server_now_epoch"].as_u64().is_some());
    // Response-time metadata changes at a second boundary; the entire original
    // request, expiry, wallet and credential must still match exactly.
    replay["server_now_epoch"] = a["server_now_epoch"].clone();
    assert_eq!(a, replay);
    let request = need(uid(need(a["request"]["id"].as_str().ok_or("id"))));
    assert_eq!(
        need(begin(state, &headers, org, wallet, json!({})).await)["request"]["id"],
        a["request"]["id"]
    );
    let mut different = headers.clone();
    different.insert("idempotency-key", need("ownership_other_request".parse()));
    assert!(
        begin(state, &different, org, wallet, json!({}))
            .await
            .is_err()
    );
    let original = need(a["request"]["original_body"].as_str().ok_or("body"));
    let prepared = a.clone();
    let assertion = passkey.assertion(original.as_bytes(), 1);
    let body = json!({"request_id":request,"assertion":assertion});
    let mut invalid = body.clone();
    invalid["assertion"]["signature"] = json!(data_encoding::BASE64URL_NOPAD.encode(&[3u8; 72]));
    assert!(
        finish(state, h, org, wallet, invalid, Uuid::new_v4())
            .await
            .is_err()
    );
    assert!(!need(verified(state, org, enrollment).await));
    let (a, b) = tokio::join!(
        finish(state, h, org, wallet, body.clone(), Uuid::new_v4()),
        finish(state, h, org, wallet, body.clone(), Uuid::new_v4())
    );
    let accepted = need(a);
    assert_eq!(accepted["ownership_verified"], true);
    assert_eq!(need(b)["ownership_verified"], true);
    assert_eq!(
        need(
            db::query_scalar::<_, i64>(
                "SELECT count(*) FROM native_wallet_ownership_proofs WHERE enrollment_id=$1"
            )
            .bind(enrollment)
            .fetch_one(pool)
            .await
        ),
        1
    );
    if let Ok(path) = std::env::var("AZUMS_TEST_WALLET_OWNERSHIP_EVIDENCE") {
        need(std::fs::write(
            path,
            need(serde_json::to_vec(&json!([empty, prepared, accepted]))),
        ));
    }
    let mut changed = body;
    changed["assertion"] = json!(passkey.assertion(original.as_bytes(), 2));
    assert!(
        finish(state, h, org, wallet, changed, Uuid::new_v4())
            .await
            .is_err()
    );
    let fresh = need(begin(state, &different, org, wallet, json!({})).await);
    assert_ne!(fresh["request"]["id"], accepted["request"]["id"]);
    let replay = need(begin(state, &headers, org, wallet, json!({})).await);
    assert_eq!(replay["request"]["id"], request.to_string());
    assert_eq!(replay["request"]["original_body"], original);
    let target = need(uid(need(fresh["request"]["id"].as_str().ok_or("fresh"))));
    let expired = Uuid::new_v4();
    need(db::query("INSERT INTO native_wallet_ownership_requests(id,organization_id,enrollment_id,wallet_id,created_by,idempotency_hash,original_body,body_sha256,registration_sha256,public_key_sha256,created_at,expires_at) SELECT $2,organization_id,enrollment_id,wallet_id,created_by,$3,original_body,body_sha256,registration_sha256,public_key_sha256,statement_timestamp()-interval '6 minutes',statement_timestamp()-interval '1 minute' FROM native_wallet_ownership_requests WHERE id=$1").bind(target).bind(expired).bind(crypto::hash(&expired.to_string())).execute(pool).await);
    let expired_body = need(fresh["request"]["original_body"].as_str().ok_or("body"));
    assert!(
        finish(
            state,
            h,
            org,
            wallet,
            json!({"request_id":expired,"assertion":passkey.assertion(expired_body.as_bytes(),2)}),
            Uuid::new_v4()
        )
        .await
        .is_err(),
        "an expired original cannot accept even a valid customer signature"
    );
    assert!(
        db::query("DELETE FROM native_wallet_ownership_requests WHERE id=$1")
            .bind(target)
            .execute(pool)
            .await
            .is_err()
    );
    assert!(db::query("UPDATE native_wallet_ownership_requests SET expires_at=expires_at+interval '1 minute' WHERE id=$1").bind(target).execute(pool).await.is_err());
    assert!(
        db::query("DELETE FROM native_wallet_ownership_proofs WHERE request_id=$1")
            .bind(request)
            .execute(pool)
            .await
            .is_err()
    );
    need(
        db::query("UPDATE native_wallet_enrollments SET state='quarantined' WHERE id=$1")
            .bind(enrollment)
            .execute(pool)
            .await,
    );
    assert!(read(state, h, org, wallet).await.is_err());
    assert!(
        finish(
            state,
            h,
            org,
            wallet,
            json!({"request_id":target,"assertion":assertion}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
}
