//! Calls the same native handlers and authorization checks used by Azums.
use super::*;
use azums_providers::{
    Network,
    native::{self, solana_asset::SolanaAsset},
};
use ring::signature::{Ed25519KeyPair, KeyPair};

pub(super) fn headers(cookie: &str, label: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert("cookie", need(cookie.parse()));
    h.insert(
        "idempotency-key",
        need(format!("local_lab_{label}").parse()),
    );
    h
}
pub(super) async fn api(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    method: Method,
    path: &str,
    body: Value,
) -> Value {
    let start = std::time::Instant::now();
    let ingress = need(azums_platform::runtime::admit_request());
    let result = native_financial::route(
        state,
        &method,
        &format!("/v1/organizations/{org}/native/{path}"),
        h,
        body,
        Uuid::new_v4(),
    )
    .await;
    drop(ingress);
    super::measure(
        "financial",
        path,
        &method,
        start.elapsed(),
        result.as_ref().map_or_else(|e| e.0.as_u16(), |_| 200),
    );
    need(result)
}
pub(super) fn uuid(value: &Value) -> Uuid {
    need(Uuid::parse_str(
        value
            .as_str()
            .unwrap_or_else(|| panic!("expected UUID: {value}")),
    ))
}
pub(super) async fn wallet(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    method: Method,
    path: &[&str],
    body: Value,
) -> Value {
    let start = std::time::Instant::now();
    let ingress = need(azums_platform::runtime::admit_request());
    let result = native_wallets::route(state, &method, org, path, h, body, Uuid::new_v4()).await;
    drop(ingress);
    super::measure(
        "wallet",
        &path.join("/"),
        &method,
        start.elapsed(),
        result.as_ref().map_or_else(|e| e.0.as_u16(), |_| 200),
    );
    need(result)
}
async fn execute(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    id: Uuid,
    key: &test_passkeys::Passkey,
    counter: u32,
) -> Value {
    let request = api(
        state,
        h,
        org,
        Method::GET,
        &format!("payouts/{id}/signing-request"),
        json!({}),
    )
    .await;
    let assertion = key.assertion(
        request["original_body"]
            .as_str()
            .unwrap_or_else(|| panic!("original signature request"))
            .as_bytes(),
        counter,
    );
    let signed = api(
        state,
        h,
        org,
        Method::POST,
        &format!("payouts/{id}/sign"),
        need(serde_json::to_value(assertion)),
    )
    .await;
    assert_eq!(signed["transfers"][0]["state"], "signed");
    api(
        state,
        h,
        org,
        Method::POST,
        &format!("payouts/{id}/dispatch"),
        json!({}),
    )
    .await
}
pub(super) async fn run(state: &IdentityState, server: &server::Server, folder: &std::path::Path) {
    let org = Uuid::new_v4();
    let user = Uuid::new_v4();
    need(
        db::query(
            "INSERT INTO organizations(id,name) VALUES($1,'ISOLATED LOCAL LAB - NO REAL FUNDS')",
        )
        .bind(org)
        .execute(&state.pool)
        .await,
    );
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'Local software QA owner','unusable-local-hash',true,$3)").bind(user).bind(format!("local-lab-{user}@example.test")).bind(vec![1u8]).execute(&state.pool).await);
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(org)
        .bind(user)
        .execute(&state.pool)
        .await,
    );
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
    let cookie = format!("__Host-azums_staging_session={token}");
    let h = headers(&cookie, "wallet");
    let began = wallet(
        state,
        &h,
        org,
        Method::POST,
        &["wallet-enrollments"],
        json!({"customer_reference":"isolated_local_customer"}),
    )
    .await;
    let enrollment = uuid(&began["id"]);
    let challenge = began["creation_options"]["challenge"]
        .as_str()
        .unwrap_or_else(|| panic!("passkey challenge"));
    let passkey = test_passkeys::Passkey::new(
        challenge,
        "https://staging.getazums.com",
        enrollment.as_bytes(),
    );
    let rsg = std::env::var("AZUMS_TEST_RSG01").as_deref() == Ok("true");
    let connected = if rsg {
        provider_faults::enrollment(
            state,
            server,
            folder,
            provider_faults::Enrollment {
                org,
                id: enrollment,
                headers: &h,
                body: need(serde_json::to_value(&passkey.attestation)),
            },
        )
        .await
    } else {
        wallet(
            state,
            &h,
            org,
            Method::POST,
            &["wallet-enrollments", &enrollment.to_string(), "credential"],
            need(serde_json::to_value(&passkey.attestation)),
        )
        .await
    };
    assert_eq!(
        connected["state"], "connected",
        "original wallet creation: {connected}"
    );
    let replay = wallet(
        state,
        &h,
        org,
        Method::POST,
        &["wallet-enrollments", &enrollment.to_string(), "credential"],
        need(serde_json::to_value(&passkey.attestation)),
    )
    .await;
    assert_eq!(replay["dispatch_attempts"], 1);
    let (wallet_id,address):(Uuid,String)=need(db::query_as("SELECT id,address FROM native_wallet_accounts WHERE organization_id=$1 AND enrollment_id=$2 AND network='solana_devnet'").bind(org).bind(enrollment).fetch_one(&state.pool).await);
    let ownership = wallet(
        state,
        &headers(&cookie, "ownership"),
        org,
        Method::POST,
        &["wallets", &wallet_id.to_string(), "ownership-request"],
        json!({}),
    )
    .await;
    let ownership_body = ownership["request"]["original_body"]
        .as_str()
        .unwrap_or_else(|| panic!("ownership challenge"));
    let proof=wallet(state,&h,org,Method::POST,&["wallets",&wallet_id.to_string(),"ownership"],json!({"request_id":ownership["request"]["id"],"assertion":passkey.assertion(ownership_body.as_bytes(),1)})).await;
    assert_eq!(proof["ownership_verified"], true);
    // One connection must suffice for checks inside a signing transaction.
    let single = need(
        db::postgres::PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(std::time::Duration::from_secs(2))
            .connect(&state.config.database_url)
            .await,
    );
    let mut single_state = state.clone();
    single_state.pool = single.clone();
    let mut ownership_tx = need(single.begin().await);
    assert!(need(
        wallet_ownership::verified_on(&mut ownership_tx, org, enrollment).await
    ));
    need(
        wallet_ownership::registration_on(&mut ownership_tx, &single_state, org, enrollment).await,
    );
    need(ownership_tx.commit().await);
    single.close().await;
    need(db::query("INSERT INTO native_local_test_asset_profiles(organization_id,environment,asset,network,mint,decimals,issuer,created_by,expires_at) VALUES($1,'staging','TEST_USDT','solana_devnet',$2,6,'isolated_local_test_system_not_tether',$3,clock_timestamp()+interval '2 hours')").bind(org).bind(SolanaAsset::LocalUsdt.mint()).bind(user).execute(&state.pool).await);
    // A second independently controlled QA root is required for a real treasury destination.
    // Both approvals and all keys belong only to this disposable test provider.
    let approval_path = folder.join("generated-local-approval.json");
    let mut approval: Value = need(serde_json::from_slice(&need(std::fs::read(&approval_path))));
    approval["id"] = json!(Uuid::new_v4());
    approval["policy_id"] = json!(server.replace_creation_policy());
    need(std::fs::write(
        &approval_path,
        need(serde_json::to_vec(&approval)),
    ));
    let h2 = headers(&cookie, "treasury_wallet");
    let second = wallet(
        state,
        &h2,
        org,
        Method::POST,
        &["wallet-enrollments"],
        json!({"customer_reference":"local_treasury_root"}),
    )
    .await;
    let second_id = uuid(&second["id"]);
    let second_key = test_passkeys::Passkey::new(
        second["creation_options"]["challenge"]
            .as_str()
            .unwrap_or_else(|| panic!("treasury registration")),
        "https://staging.getazums.com",
        second_id.as_bytes(),
    );
    let second = wallet(
        state,
        &h2,
        org,
        Method::POST,
        &["wallet-enrollments", &second_id.to_string(), "credential"],
        need(serde_json::to_value(&second_key.attestation)),
    )
    .await;
    assert_eq!(second["state"], "connected");
    let (treasury_wallet,treasury_address):(Uuid,String)=need(db::query_as("SELECT id,address FROM native_wallet_accounts WHERE organization_id=$1 AND enrollment_id=$2 AND network='solana_devnet'").bind(org).bind(second_id).fetch_one(&state.pool).await);
    let second_ownership = wallet(
        state,
        &h2,
        org,
        Method::POST,
        &["wallets", &treasury_wallet.to_string(), "ownership-request"],
        json!({}),
    )
    .await;
    let second_proof=wallet(state,&h2,org,Method::POST,&["wallets",&treasury_wallet.to_string(),"ownership"],json!({"request_id":second_ownership["request"]["id"],"assertion":second_key.assertion(second_ownership["request"]["original_body"].as_str().unwrap_or_else(||panic!("second ownership")).as_bytes(),1)})).await;
    assert_eq!(second_proof["ownership_verified"], true);
    let treasury_token = server.fund(&treasury_address, SolanaAsset::LocalUsdt, 0);
    let fee_seed = CONTEXT.with(|c| c.gas_seed);
    let company_key = need(Ed25519KeyPair::from_seed_unchecked(&[fee_seed; 32]));
    let company_address = native::base58(company_key.public_key().as_ref());
    server.fund(&company_address, SolanaAsset::Usdc, 0);
    let company = json!({"purpose":"AZUMS_SOLANA_DEVNET_COMPANY_FEES_V1","environment":"staging","network":"solana_devnet","seed_hex":native::hex(&[fee_seed;32]),"approval":{"approval_id":Uuid::new_v4(),"issued_at_epoch":now(),"expires_at_epoch":now()+600,"fee_payer":company_address,"global_daily_limit_lamports":CONTEXT.with(|c|c.gas_daily_limit.to_string()),"organizations":[{"organization_id":org,"daily_limit_lamports":"30000","per_transfer_limit_lamports":"10000"}]}});
    need(std::fs::write(
        folder.join("generated-local-company-fees.json"),
        need(serde_json::to_vec(&company)),
    ));
    let source = server.fund(&address, SolanaAsset::LocalUsdt, 50_000_000);
    let usdc_source = server.fund(&address, SolanaAsset::Usdc, 20_000_000);
    let payer = need(Ed25519KeyPair::from_seed_unchecked(&[0x41; 32]));
    let payer_address = native::base58(payer.public_key().as_ref());
    let recipient = native::base58(
        need(Ed25519KeyPair::from_seed_unchecked(&[0x42; 32]))
            .public_key()
            .as_ref(),
    );
    let payer_token = server.fund(&payer_address, SolanaAsset::LocalUsdt, 20_000_000);
    let destination = server.fund(&recipient, SolanaAsset::LocalUsdt, 0);
    let usdc_destination = server.fund(&recipient, SolanaAsset::Usdc, 0);
    let balance = wallet(
        state,
        &h,
        org,
        Method::POST,
        &["wallets", &wallet_id.to_string(), "reconcile"],
        json!({}),
    )
    .await;
    let collection = api(
        state,
        &headers(&cookie, "collection"),
        org,
        Method::POST,
        "collections",
        json!({"wallet_id":wallet_id,"asset":"TEST_USDT","token_account":source}),
    )
    .await;
    let collection_id = uuid(&collection["collections"][0]["id"]);
    let order=api(state,&headers(&cookie,"checkout"),org,Method::POST,"orders",json!({"collection_id":collection_id,"merchant_reference":"local_test_checkout","title":"LOCAL TEST TOKEN ONLY","amount_raw":"2000000","expires_in_seconds":600})).await;
    let order_id = uuid(&order["id"]);
    let late_account = usdc_source.clone();
    let late_payer_token = server.fund(&payer_address, SolanaAsset::Usdc, 10_000_000);
    let late_collection = api(
        state,
        &headers(&cookie, "late_collection"),
        org,
        Method::POST,
        "collections",
        json!({"wallet_id":wallet_id,"asset":"USDC","token_account":late_account}),
    )
    .await;
    let late_collection_id = uuid(&late_collection["collections"][0]["id"]);
    let late_order=api(state,&headers(&cookie,"late_order"),org,Method::POST,"orders",json!({"collection_id":late_collection_id,"merchant_reference":"local_late_payment","title":"LOCAL LATE TEST","amount_raw":"1000000","expires_in_seconds":60})).await;
    let late_order_id = uuid(&late_order["id"]);

    // Avoid same-second ambiguity: genuine receiving logic requires a strictly later block time.
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let client = alchemy().unwrap_or_else(|| panic!("explicit local transport"));
    let public_token = order["checkout_path"]
        .as_str()
        .unwrap_or_else(|| panic!("backend checkout path"))
        .strip_prefix("/pay/")
        .unwrap_or_else(|| panic!("backend checkout token"));
    let payer_offer = need(
        native_financial::route(
            state,
            &Method::POST,
            &format!("/v1/native-checkout/{public_token}/solana-pay"),
            &HeaderMap::new(),
            json!({"account":payer_address}),
            Uuid::new_v4(),
        )
        .await,
    );
    let expected_offer = need(
        client
            .prepare_solana_token(
                SolanaAsset::LocalUsdt,
                &payer_address,
                &address,
                &payer_token,
                &source,
                "2000000",
            )
            .await,
    );
    assert_eq!(
        payer_offer["transaction"],
        data_encoding::BASE64.encode(&need(expected_offer.unsigned_transaction()))
    );
    let mut deposits = Vec::new();
    for amount in [1_000_001u64, 1_499_999] {
        let plan = need(
            client
                .prepare_solana_token(
                    SolanaAsset::LocalUsdt,
                    &payer_address,
                    &address,
                    &payer_token,
                    &source,
                    &amount.to_string(),
                )
                .await,
        );
        let sig = payer.sign(&need(plan.message()));
        let signed = need(plan.verify_signature(sig.as_ref()));
        need(client.submit_verified(Network::SolanaDevnet, &signed).await);
        if amount == 1_000_001 {
            need(client.submit_verified(Network::SolanaDevnet, &signed).await);
        }

        let observed = api(
            state,
            &h,
            org,
            Method::POST,
            &format!("collections/{collection_id}/observe"),
            json!({"transaction_id":signed.id()}),
        )
        .await;
        deposits.push(observed);
        let read = api(
            state,
            &h,
            org,
            Method::GET,
            &format!("orders/{order_id}"),
            json!({}),
        )
        .await;
        if amount == 1_000_001 {
            assert_eq!(read["orders"][0]["state"], "partially_paid");
        }
    }
    let paid = api(
        state,
        &h,
        org,
        Method::GET,
        &format!("orders/{order_id}"),
        json!({}),
    )
    .await;
    assert_eq!(paid["orders"][0]["state"], "overpaid");
    assert_eq!(paid["orders"][0]["overpaid_raw"], "500000");
    api(state,&h,org,Method::POST,"policy",json!({"expected_revision":0,"enabled":true,"max_operation_raw":"10000000","max_daily_raw":"100000000","recipients":[recipient,treasury_address],"wallet_ids":[wallet_id,treasury_wallet],"testnet_unscreened_acknowledged":true,"valid_for_seconds":3600})).await;
    let mut transfers = Vec::new();
    let mut counter = 2;
    for (label, asset, from, to, lost, failed, finalized) in [
        (
            "normal",
            "TEST_USDT",
            &source,
            &destination,
            false,
            false,
            true,
        ),
        (
            "uncertain",
            "TEST_USDT",
            &source,
            &destination,
            true,
            false,
            true,
        ),
        (
            "failed",
            "TEST_USDT",
            &source,
            &destination,
            false,
            true,
            true,
        ),
        (
            "pending",
            "TEST_USDT",
            &source,
            &destination,
            false,
            false,
            false,
        ),
        (
            "usdc",
            "USDC",
            &usdc_source,
            &usdc_destination,
            false,
            false,
            true,
        ),
    ] {
        eprintln!("isolated workflow case: {label}");
        let hi = headers(&cookie, label);
        let body = json!({"wallet_id":wallet_id,"asset":asset,"merchant_reference":format!("local_{label}"),"recipient":recipient,"amount_raw":"1000001","max_fee_raw":"5000","source_token_account":from,"destination_token_account":to});
        let created = api(state, &hi, org, Method::POST, "payouts", body.clone()).await;
        let id = uuid(&created["transfers"][0]["id"]);
        assert_eq!(
            api(state, &hi, org, Method::POST, "payouts", body).await["transfers"][0]["id"],
            id.to_string()
        );
        server.fault(lost, failed, finalized);
        let dispatched = if rsg && label == "normal" {
            provider_faults::signing(
                state,
                server,
                folder,
                provider_faults::Signing {
                    org,
                    id,
                    headers: &hi,
                    key: &passkey,
                    counter,
                },
            )
            .await
        } else {
            execute(state, &hi, org, id, &passkey, counter).await
        };
        counter += 1;
        if lost {
            assert_eq!(dispatched["transfers"][0]["state"], "unknown_outcome");
        }
        let original = dispatched["transfers"][0]["transaction_id"]
            .as_str()
            .unwrap_or_else(|| panic!("retained original"));
        let result = if finalized {
            api(
                state,
                &hi,
                org,
                Method::POST,
                &format!("payouts/{id}/reconcile"),
                json!({}),
            )
            .await
        } else {
            let held = native_financial::route(
                state,
                &Method::POST,
                &format!("/v1/organizations/{org}/native/payouts/{id}/reconcile"),
                &hi,
                json!({}),
                Uuid::new_v4(),
            )
            .await;
            assert!(held.is_err(), "non-final transaction must remain held");
            let read = api(
                state,
                &hi,
                org,
                Method::GET,
                &format!("payouts/{id}"),
                json!({}),
            )
            .await;
            assert_ne!(read["transfers"][0]["state"], "finalized");
            server.finalize(original);
            api(
                state,
                &hi,
                org,
                Method::POST,
                &format!("payouts/{id}/reconcile"),
                json!({}),
            )
            .await
        };
        assert_eq!(
            result["transfers"][0]["state"],
            if failed {
                "finalized_failed"
            } else {
                "finalized"
            },
            "original result: {result}"
        );
        let repeated = api(
            state,
            &hi,
            org,
            Method::POST,
            &format!("payouts/{id}/reconcile"),
            json!({}),
        )
        .await;
        assert_eq!(result["transfers"], repeated["transfers"]);
        let cannot_sign = native_financial::route(
            state,
            &Method::POST,
            &format!("/v1/organizations/{org}/native/payouts/{id}/sign"),
            &hi,
            json!({}),
            Uuid::new_v4(),
        )
        .await;
        assert!(cannot_sign.is_err());
        transfers.push(result);
    }
    let batch_items = vec![
        json!({"wallet_id":wallet_id,"asset":"TEST_USDT","merchant_reference":"local_batch_test_usdt","recipient":recipient,"amount_raw":"1000001","max_fee_raw":"5000","source_token_account":source,"destination_token_account":destination}),
        json!({"wallet_id":wallet_id,"merchant_reference":"local_batch_usdc","recipient":recipient,"amount_raw":"1000001","max_fee_raw":"5000","source_token_account":usdc_source,"destination_token_account":usdc_destination}),
    ];
    let batch = api(
        state,
        &headers(&cookie, "batch"),
        org,
        Method::POST,
        "batches",
        json!({"items":batch_items}),
    )
    .await;
    let batch_id = uuid(&batch["batches"][0]["id"]);
    for index in 0..2 {
        let prepared = api(
            state,
            &h,
            org,
            Method::POST,
            &format!("batches/{batch_id}/items/{index}/prepare"),
            json!({}),
        )
        .await;
        let id = uuid(&prepared["batches"][0]["items"][index]["transfer_id"]);
        server.fault(false, false, true);
        execute(state, &h, org, id, &passkey, counter).await;
        counter += 1;
        let finalized = api(
            state,
            &h,
            org,
            Method::POST,
            &format!("payouts/{id}/reconcile"),
            json!({}),
        )
        .await;
        assert_eq!(finalized["transfers"][0]["state"], "finalized");
    }
    let treasury = api(
        state,
        &headers(&cookie, "treasury_destination"),
        org,
        Method::POST,
        "treasury",
        json!({"wallet_id":treasury_wallet,"label":"Local controlled treasury"}),
    )
    .await;
    let treasury_id = uuid(&treasury["destinations"][0]["id"]);
    let sweep=api(state,&headers(&cookie,"treasury_sweep"),org,Method::POST,&format!("treasury/{treasury_id}/sweep"),json!({"asset":"TEST_USDT","source_wallet_id":wallet_id,"merchant_reference":"local_controlled_sweep","amount_raw":"1000001","max_fee_raw":"5000","source_token_account":source,"destination_token_account":treasury_token})).await;
    let sweep_id = uuid(&sweep["transfers"][0]["id"]);
    execute(state, &h, org, sweep_id, &passkey, counter).await;
    counter += 1;
    let sweep = api(
        state,
        &h,
        org,
        Method::POST,
        &format!("payouts/{sweep_id}/reconcile"),
        json!({}),
    )
    .await;
    assert_eq!(sweep["transfers"][0]["state"], "finalized");
    api(state,&headers(&cookie,"gas_policy"),org,Method::POST,"gas/policy",json!({"expected_revision":0,"enabled":true,"daily_limit_lamports":"30000","per_transfer_limit_lamports":"10000","valid_for_seconds":300})).await;
    let sponsored=api(state,&headers(&cookie,"sponsored"),org,Method::POST,"payouts",json!({"wallet_id":wallet_id,"asset":"TEST_USDT","merchant_reference":"local_sponsored_test_usdt","recipient":recipient,"amount_raw":"1000001","max_fee_raw":"10000","source_token_account":source,"destination_token_account":destination,"fee_sponsorship_requested":true})).await;
    let sponsored_id = uuid(&sponsored["transfers"][0]["id"]);
    execute(state, &h, org, sponsored_id, &passkey, counter).await;
    let sponsored = api(
        state,
        &h,
        org,
        Method::POST,
        &format!("payouts/{sponsored_id}/reconcile"),
        json!({}),
    )
    .await;
    assert_eq!(sponsored["transfers"][0]["state"], "finalized");
    assert_eq!(sponsored["transfers"][0]["fee_sponsored"], true);
    let gas_barrier = CONTEXT.with(|c| c.gas_exhaustion.clone());
    let gas_budget_boundary = if let Some(barrier) = gas_barrier {
        need(tokio::time::timeout(std::time::Duration::from_secs(90), barrier.wait()).await);
        let spent:String=need(db::query_scalar("SELECT coalesce(sum(actual_lamports),0)::text FROM native_company_fee_reservations WHERE fee_payer=$1").bind(&company_address).fetch_one(&state.pool).await);
        assert_eq!(
            spent, "80000",
            "all eight planned sponsored transfers must have completed"
        );
        let before:(i64,i64)=need(db::query_as("SELECT (SELECT count(*) FROM native_transfers WHERE organization_id=$1),(SELECT count(*) FROM native_usage_events WHERE organization_id=$1)").bind(org).fetch_one(&state.pool).await);
        let snapshot = server.snapshot();
        let rejected=native_financial::route(state,&Method::POST,&format!("/v1/organizations/{org}/native/payouts"),
            &headers(&cookie,"exhausted_gas_probe"),json!({"wallet_id":wallet_id,"asset":"TEST_USDT","merchant_reference":"local_gas_budget_boundary","recipient":recipient,"amount_raw":"1","max_fee_raw":"10000","source_token_account":source,"destination_token_account":destination,"fee_sponsorship_requested":true}),Uuid::new_v4()).await;
        assert!(matches!(
            rejected,
            Err(Error(
                StatusCode::FORBIDDEN,
                "company balance or approved gas budget does not cover reservations"
            ))
        ));
        let after:(i64,i64)=need(db::query_as("SELECT (SELECT count(*) FROM native_transfers WHERE organization_id=$1),(SELECT count(*) FROM native_usage_events WHERE organization_id=$1)").bind(org).fetch_one(&state.pool).await);
        assert_eq!(before, after);
        let held:i64=need(db::query_scalar("SELECT count(*) FROM native_company_fee_reservations WHERE fee_payer=$1 AND state='reserved'").bind(&company_address).fetch_one(&state.pool).await);
        assert_eq!(held, 0);
        let current = server.snapshot();
        assert_eq!(snapshot["ledger_effects"], current["ledger_effects"]);
        assert_eq!(
            snapshot["customer_signatures"],
            current["customer_signatures"]
        );
        json!({"status":"PASS","spent_raw":spent,"approved_global_daily_raw":"80000","extra_sponsored_request_rejected":true,"no_extra_transfer_usage_signature_or_ledger_effect":true,"reserved_liabilities_after":held})
    } else {
        Value::Null
    };
    let outcome = api(
        state,
        &h,
        org,
        Method::GET,
        &format!("outcomes/transfer/{sponsored_id}"),
        json!({}),
    )
    .await;
    let receipt = api(
        state,
        &headers(&cookie, "receipt"),
        org,
        Method::POST,
        &format!("outcomes/transfer/{sponsored_id}/issue"),
        json!({"expected_source_sha256":outcome["source"]["source_sha256"]}),
    )
    .await;
    let billing = api(state, &h, org, Method::GET, "billing", json!({})).await;
    let quote = billing["quotes"]
        .as_array()
        .and_then(|a| a.iter().find(|q| q["plan_id"] == "launch"))
        .unwrap_or_else(|| panic!("Launch quote: {billing}"));
    let invoice_body = json!({"plan_id":"launch","period":billing["usage"]["period"],"expected_usage_sha256":billing["usage"]["usage_sha256"],"pricing_version":quote["pricing_version"]});
    let invoice = api(
        state,
        &headers(&cookie, "invoice"),
        org,
        Method::POST,
        "billing/invoices",
        invoice_body.clone(),
    )
    .await;
    let invoice_replay = api(
        state,
        &headers(&cookie, "invoice"),
        org,
        Method::POST,
        "billing/invoices",
        invoice_body,
    )
    .await;
    assert_eq!(invoice, invoice_replay);
    let mut screening_cases = Vec::new();
    for mode in [
        "review",
        "block",
        "expired",
        "unavailable",
        "foreign_tenant",
        "wrong_network",
    ] {
        server.screening_mode(mode);
        let input = json!({"wallet_id":wallet_id,"asset":"TEST_USDT","merchant_reference":format!("local_screen_{mode}"),"recipient":recipient,"amount_raw":"1000001","max_fee_raw":"5000","source_token_account":source,"destination_token_account":destination});
        let h = headers(&cookie, &format!("screen_{mode}"));
        let result = native_financial::route(
            state,
            &Method::POST,
            &format!("/v1/organizations/{org}/native/payouts"),
            &h,
            input,
            Uuid::new_v4(),
        )
        .await;
        assert!(result.is_err(), "{mode} screening must block admission");
        screening_cases.push(mode);
    }
    server.screening_mode("clear");
    let screen_rows:Vec<(String,i64)>=need(db::query_as("SELECT r.decision,count(*) FROM native_local_screen_results r JOIN native_local_screen_requests q ON q.id=r.request_id WHERE q.organization_id=$1 GROUP BY r.decision ORDER BY r.decision").bind(org).fetch_all(&state.pool).await);
    assert!(db::query("DELETE FROM native_local_screen_results WHERE request_id IN(SELECT id FROM native_local_screen_requests WHERE organization_id=$1)").bind(org).execute(&state.pool).await.is_err());

    let expiry = late_order["expires_at_epoch"]
        .as_u64()
        .unwrap_or_else(|| panic!("backend expiry"));
    if now() <= expiry {
        tokio::time::sleep(std::time::Duration::from_secs(expiry + 1 - now())).await;
    }
    let late_plan = need(
        client
            .prepare_solana_token(
                SolanaAsset::Usdc,
                &payer_address,
                &address,
                &late_payer_token,
                &late_account,
                "1000000",
            )
            .await,
    );
    let sig = payer.sign(&need(late_plan.message()));
    let late_signed = need(late_plan.verify_signature(sig.as_ref()));
    need(
        client
            .submit_verified(Network::SolanaDevnet, &late_signed)
            .await,
    );
    api(
        state,
        &h,
        org,
        Method::POST,
        &format!("collections/{late_collection_id}/observe"),
        json!({"transaction_id":late_signed.id()}),
    )
    .await;
    let late = api(
        state,
        &h,
        org,
        Method::GET,
        &format!("orders/{late_order_id}"),
        json!({}),
    )
    .await;
    assert_eq!(late["orders"][0]["state"], "late_payment");
    assert_eq!(late["orders"][0]["finalized_on_time_raw"], "0");
    let counts:(i64,i64)=need(db::query_as("SELECT count(*),count(*) FILTER(WHERE state='finalized_failed') FROM native_transfers WHERE organization_id=$1").bind(org).fetch_one(&state.pool).await);
    assert_eq!(counts, (9, 1));
    let snapshot = server.snapshot();
    assert_eq!(snapshot["customer_workspaces_created"], 2);
    assert!(snapshot["platform_signature_denials"].as_u64().unwrap_or(0) >= 2);
    assert_eq!(snapshot["ledger_effects"], 12);
    assert_eq!(
        snapshot["token_totals"][SolanaAsset::LocalUsdt.mint()],
        "70000000"
    );
    assert_eq!(
        snapshot["token_totals"][SolanaAsset::Usdc.mint()],
        "30000000"
    );
    let failed_usage:i64=need(db::query_scalar("SELECT count(*) FROM native_usage_events u JOIN native_transfers t ON t.id=u.source_id AND t.organization_id=u.organization_id WHERE t.organization_id=$1 AND t.state='finalized_failed'").bind(org).fetch_one(&state.pool).await);
    assert_eq!(failed_usage, 0);

    let report = json!({"scope":"ISOLATED_LOCAL_PROVIDER_SIMULATION","gas_budget_boundary":gas_budget_boundary,"test_asset":"TEST_USDT","official_tether_token":false,"genuine_provider_acceptance":false,"production_approved":false,"wallet":{"creation":connected,"ownership":proof,"balance":balance},"payer_offer":payer_offer,"checkout":paid,"late_checkout":late,"batch":api(state,&h,org,Method::GET,&format!("batches/{batch_id}"),json!({})).await,"treasury_sweep":sweep,"sponsored":sponsored,"receipt":receipt,"billing":billing,"invoice":invoice,"deposits":deposits,"transfers":transfers,"provider":snapshot,"screening_rejections":screening_cases,"screening_results":screen_rows,"checks":["real ES256 QA passkey registration and customer ownership proof","platform raw signing denied on both networks","single-attempt creation and replay","six-decimal TEST_USDT deposits, partial and overpayment","customer-authorized exact Ed25519 payout wire execution","lost send acknowledgement reconciles original effect","finalized failure retains fee without successful operation","pending finality remains unsettled until original confirmation","duplicate reconciliation does not duplicate transfer effects","USDC and TEST_USDT principal reservations remain separate"]});
    need(std::fs::write(
        folder.join("local-funded-workflows.json"),
        need(serde_json::to_vec_pretty(&report)),
    ));
    if std::env::var("AZUMS_TEST_RSG_STREAMS").as_deref() == Ok("true") {
        Box::pin(super::worker_pressure::run(
            state,
            server,
            folder,
            org,
            wallet_id,
            collection_id,
            &cookie,
        ))
        .await;
    }
    if std::env::var("AZUMS_TEST_RSG_PROCESS").as_deref() == Ok("true")
        || CONTEXT.with(|c| c.concurrent_crashes)
    {
        Box::pin(super::process::run(
            state,
            server,
            folder,
            super::reliability::Fixture {
                org,
                user,
                wallet: wallet_id,
                collection: collection_id,
                headers: h.clone(),
                cookie: &cookie,
                key: &passkey,
                recipient: &recipient,
                source: &source,
                destination: &destination,
            },
        ))
        .await;
    }
    if std::env::var("AZUMS_TEST_RSG01").as_deref() == Ok("true") {
        Box::pin(super::reliability::run(
            state,
            server,
            folder,
            super::reliability::Fixture {
                org,
                user,
                wallet: wallet_id,
                collection: collection_id,

                headers: h.clone(),
                cookie: &cookie,
                key: &passkey,
                recipient: &recipient,
                source: &source,
                destination: &destination,
            },
        ))
        .await;
    }
}
