use super::*;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated native usage: {e:?}"))
}
#[test]
fn proposed_usage_arithmetic_is_exact_and_never_adds_subscription_or_pass_through_fees() {
    let value = need(quotes(
        &json!({"completed_operations":501,"active_wallets":1001}),
    ));
    let launch = need(
        value
            .as_array()
            .and_then(|v| v.iter().find(|v| v["plan_id"] == "launch"))
            .ok_or("launch"),
    );
    assert_eq!(launch["total_minor"], "12");
    assert_eq!(launch["additional_operations"], 1);
    assert_eq!(launch["additional_wallets"], 1);
    assert_eq!(launch["currency"], "USD");
    assert!(quotes(&json!({"completed_operations":u64::MAX,"active_wallets":u64::MAX})).is_err());
}
#[test]
fn one_completed_cross_chain_parent_has_one_operation_and_its_explicit_surcharge() {
    let quoted = need(quotes(
        &json!({"completed_operations":501,"cross_chain_workflows":1,"active_wallets":1001}),
    ));
    let launch = &quoted[0];
    assert_eq!(launch["plan_id"], "launch");
    assert_eq!(launch["cctp_workflows"], 1);
    assert_eq!(launch["cctp_surcharge_minor"], "35");
    assert_eq!(launch["cctp_total_minor"], "35");
    assert_eq!(launch["total_minor"], "47");
    assert!(
        quotes(&json!({"completed_operations":1,"cross_chain_workflows":2,"active_wallets":1}))
            .is_err()
    );
    assert!(
        quotes(&json!({"completed_operations":1,"cross_chain_workflows":"1","active_wallets":1}))
            .is_err()
    );
}
pub(crate) async fn assert_storage(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    limited: &HeaderMap,
) -> Value {
    let before = need(read(state, org).await);
    let enrollment = Uuid::new_v4();
    let wallet = Uuid::new_v4();
    let receiving = Uuid::new_v4();
    let key = crypto::hash(&enrollment.to_string());
    let address = format!("0x{}", "77".repeat(20));
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging',$4,$4,$4,'isolated-protocol','https://staging.getazums.com','connected',$5,$6,$7)").bind(enrollment).bind(org).bind(user).bind(&key).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(&state.pool).await);
    need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(&address).execute(&state.pool).await);
    let proof = ReceivingAccount {
        network: Network::BaseSepolia,
        owner: address.clone(),
        address: address.clone(),
        token_identifier: azums_providers::balances::BASE_USDC.into(),
        decimals: 6,
        position: 9,
    };
    let doc = need(serde_json::to_string(&proof));
    need(db::query("INSERT INTO native_receiving_accounts(id,organization_id,wallet_id,environment,network,asset,token_identifier,decimals,address,owner_address,activation_position,proof_document,proof_sha256,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,'staging','base_sepolia','USDC',$4,6,$5,$5,9,$6,$7,$8,$7,$7)").bind(receiving).bind(org).bind(wallet).bind(&proof.token_identifier).bind(&address).bind(&doc).bind(crypto::hash(&doc)).bind(user).execute(&state.pool).await);
    need(
        db::query("INSERT INTO native_receiving_polling(receiving_id,last_position) VALUES($1,9)")
            .bind(receiving)
            .execute(&state.pool)
            .await,
    );
    let deposit = Deposit {
        network: Network::BaseSepolia,
        transaction_id: format!("0x{}", "ab".repeat(32)),
        event_index: "0".into(),
        sender: format!("0x{}", "66".repeat(20)),
        recipient: address,
        token_identifier: proof.token_identifier,
        amount_raw: "1000001".into(),
        decimals: 6,
        position: 10,
        block_hash: Some(format!("0x{}", "cd".repeat(32))),
        block_time: now(),
        evidence_sha256: "e".repeat(64),
    };
    need(receiving::retain(state, org, receiving, vec![deposit.clone()]).await);
    need(receiving::retain(state, org, receiving, vec![deposit.clone()]).await);
    let measured = need(read(state, org).await);
    assert_eq!(
        measured["usage"]["completed_operations"].as_u64(),
        before["usage"]["completed_operations"]
            .as_u64()
            .map(|n| n + 1)
    );
    assert_eq!(
        measured["usage"]["active_wallets"].as_u64(),
        before["usage"]["active_wallets"].as_u64().map(|n| n + 1)
    );
    let input = json!({"plan_id":"launch","period":measured["usage"]["period"],"expected_usage_sha256":measured["usage"]["usage_sha256"],"pricing_version":measured["quotes"][0]["pricing_version"]});
    let mut headers = h.clone();
    headers.insert("idempotency-key", need("original_usage_invoice".parse()));
    let (a, b) = tokio::join!(
        create(state, org, user, &headers, input.clone(), Uuid::new_v4()),
        create(state, org, user, &headers, input.clone(), Uuid::new_v4())
    );
    let a = need(a);
    let b = need(b);
    assert_eq!(a["original_invoice_id"], b["original_invoice_id"]);
    assert_eq!(a["invoices"].as_array().map(Vec::len), Some(1));
    assert_eq!(a["invoices"][0]["document"]["state"], "proposed");
    assert_eq!(a["variable_collection_authorized"], false);
    let invoice_id = need(uid(need(
        a["original_invoice_id"].as_str().ok_or("invoice"),
    )));
    let full = need(invoice(state, org, invoice_id).await);
    assert_eq!(a["invoices"][0]["document_complete"], false);
    assert!(
        a["invoices"][0]["document"]["usage"]
            .get("sources")
            .is_none()
    );
    assert_eq!(full["invoice"]["document_complete"], true);
    assert_eq!(
        full["invoice"]["document_sha256"],
        crypto::hash(&full["invoice"]["document"].to_string())
    );
    assert!(invoice(state, Uuid::new_v4(), invoice_id).await.is_err());
    assert_eq!(
        full["invoice"]["document"]["usage"]["sources"]
            .as_array()
            .map(Vec::len),
        a["usage"]["completed_operations"]
            .as_u64()
            .map(|n| n as usize)
    );
    let mut changed = input.clone();
    changed["plan_id"] = json!("scale");
    assert!(
        create(state, org, user, &headers, changed, Uuid::new_v4())
            .await
            .is_err()
    );
    let mut another = headers.clone();
    another.insert("idempotency-key", need("different_usage_invoice".parse()));
    assert!(
        create(state, org, user, &another, input.clone(), Uuid::new_v4())
            .await
            .is_err()
    );
    let mut later = deposit;
    later.transaction_id = format!("0x{}", "ac".repeat(32));
    later.position = 11;
    need(receiving::retain(state, org, receiving, vec![later]).await);
    assert_ne!(
        need(read(state, org).await)["usage"]["usage_sha256"],
        a["usage"]["usage_sha256"]
    );
    assert_eq!(
        need(create(state, org, user, &headers, input.clone(), Uuid::new_v4()).await),
        a
    );
    assert_eq!(a["reconciliation_as_of"], "saved_invoice");
    let mut stale = input.clone();
    stale["expected_usage_sha256"] = json!("0".repeat(64));
    assert!(
        create(state, org, user, &another, stale, Uuid::new_v4())
            .await
            .is_err()
    );
    for sql in [
        "DELETE FROM commercial_native_usage_invoices WHERE organization_id=$1",
        "UPDATE commercial_native_usage_invoices SET document='{}' WHERE organization_id=$1",
        "UPDATE commercial_native_usage_invoices SET state='paid' WHERE organization_id=$1",
    ] {
        assert!(db::query(sql).bind(org).execute(&state.pool).await.is_err());
    }
    assert!(
        route(
            state,
            &Method::GET,
            &format!("/v1/organizations/{org}/native/billing"),
            limited,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    assert!(
        route(
            state,
            &Method::GET,
            &format!("/v1/organizations/{}/native/billing", Uuid::new_v4()),
            h,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    // Simulate an acknowledgment lost after each successful canonical replay.
    // Concurrent callers must all recover the same original saved statement.
    let before: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM commercial_native_usage_invoices WHERE organization_id=$1",
        )
        .bind(org)
        .fetch_one(&state.pool)
        .await,
    );
    let started = std::time::Instant::now();
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..25 {
        let state = state.clone();
        let headers = headers.clone();
        let input = input.clone();
        let original = a.clone();
        tasks.spawn(async move {
            let start = std::time::Instant::now();
            let lost =
                need(create(&state, org, user, &headers, input.clone(), Uuid::new_v4()).await);
            assert_eq!(lost, original);
            let recovered = need(create(&state, org, user, &headers, input, Uuid::new_v4()).await);
            assert_eq!(recovered, original);
            start.elapsed().as_micros() as u64
        });
    }
    let mut latencies = Vec::new();
    while let Some(result) = tasks.join_next().await {
        latencies.push(need(result));
    }
    latencies.sort_unstable();
    assert_eq!(latencies.len(), 25);
    let after: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM commercial_native_usage_invoices WHERE organization_id=$1",
        )
        .bind(org)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(before, after);
    if let Ok(path) = std::env::var("AZUMS_TEST_NATIVE_RELIABILITY_EVIDENCE") {
        need(std::fs::write(
            path,
            need(serde_json::to_vec(
                &json!({"status":"PASS","scope":"isolated_local_saved_invoice_replay_after_lost_acknowledgment","concurrent_callers":25,"canonical_replays":50,"duplicate_invoices":after-before,"elapsed_ms":started.elapsed().as_millis() as u64,"caller_pair_p50_us":latencies[12],"caller_pair_p95_us":latencies[23],"provider_requests":0,"production_slo_established":false,"full_platform_accepted":false}),
            )),
        ));
    }
    a
}
