use super::*;
mod cctp_signing;
mod cross_chain;
mod finality;
#[test]
fn native_intents_are_exact_bounded_and_cannot_inject_execution_fields() {
    for raw in ["0", "-1", "1e6", "01", "100000001", "18446744073709551616"] {
        assert!(canonical_amount(raw).is_err());
    }
    assert!(canonical_amount("1000001").is_ok());
    let invalid = json!({"collection_id":Uuid::new_v4(),"merchant_reference":"QA","title":"QA","amount_raw":"1","expires_in_seconds":60,"paid":true});
    assert!(parse::<orders::Create>(invalid).is_err());
}
pub(crate) async fn assert_storage_boundaries(stage: &IdentityState) {
    cctp_signing::assert_storage(stage).await;
    base_accounts::tests::assert_storage(stage).await;
    base_sponsorship::assert_storage(stage).await;
    fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
        v.unwrap_or_else(|e| panic!("isolated native financial QA: {e:?}"))
    }
    let pool = &stage.pool;
    let (org, user, enrollment, wallet, collection) = (
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated native financial QA')")
            .bind(org)
            .execute(pool)
            .await,
    );
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,'native-financial@example.test','QA','unusable-test-hash',true,$2)").bind(user).bind(vec![1u8]).execute(pool).await);
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(org)
        .bind(user)
        .execute(pool)
        .await,
    );
    let session_token = crypto::random_token();
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(user)
        .bind(crypto::hash(&session_token))
        .execute(pool)
        .await,
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        "cookie",
        need(format!("__Host-azums_staging_session={session_token}").parse()),
    );
    headers.insert(
        "idempotency-key",
        need("native_financial_qa_original".parse()),
    );
    // Protocol/storage-only records in a disposable database. They cannot be
    // produced through a hosted API and are never provider acceptance evidence.
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging','isolated_native_qa',$4,$4,'isolated','https://staging.getazums.com','connected',$5,$6,$7)").bind(enrollment).bind(org).bind(user).bind(crypto::hash("native_financial_qa")).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(pool).await);
    let signing_key = need(secp256k1::SecretKey::from_byte_array([17; 32]));
    let address = azums_providers::native::ethereum_public_address(
        &secp256k1::PublicKey::from_secret_key(&secp256k1::Secp256k1::signing_only(), &signing_key),
    );
    let token = azums_providers::balances::BASE_USDC;
    need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(&address).execute(pool).await);
    let proof = ReceivingAccount {
        network: Network::BaseSepolia,
        owner: address.clone(),
        address: address.clone(),
        token_identifier: token.into(),
        decimals: 6,
        position: 9,
    };
    let doc = need(serde_json::to_string(&proof));
    need(db::query("INSERT INTO native_receiving_accounts(id,organization_id,wallet_id,environment,network,asset,token_identifier,decimals,address,owner_address,activation_position,proof_document,proof_sha256,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,'staging','base_sepolia','USDC',$4,6,$5,$5,9,$6,$7,$8,$7,$7)").bind(collection).bind(org).bind(wallet).bind(token).bind(&address).bind(&doc).bind(crypto::hash(&doc)).bind(user).execute(pool).await);
    need(
        db::query("INSERT INTO native_receiving_polling(receiving_id,last_position) VALUES($1,9)")
            .bind(collection)
            .execute(pool)
            .await,
    );
    let body = json!({"collection_id":collection,"merchant_reference":"native_original","title":"Native QA","amount_raw":"2000000","expires_in_seconds":600});
    let (a, b) = tokio::join!(
        orders::create(stage, org, &headers, body.clone(), Uuid::new_v4()),
        orders::create(stage, org, &headers, body.clone(), Uuid::new_v4())
    );
    let a = need(a);
    let b = need(b);
    assert_eq!(a["id"], b["id"]);
    assert_eq!(a["state"], "awaiting_payment");
    let mut changed = body.clone();
    changed["amount_raw"] = json!("2000001");
    assert!(
        orders::create(stage, org, &headers, changed, Uuid::new_v4())
            .await
            .is_err()
    );
    let id = need(a["id"].as_str().ok_or("id"));
    let id = need(uid(id));
    let original_order_id = id;
    let public_token =
        need(a["checkout_path"].as_str().ok_or("checkout path")).trim_start_matches("/pay/");
    let payer = need(orders::public(stage, public_token).await);
    assert!(
        payer.get("collection_id").is_none()
            && payer.get("merchant_reference").is_none()
            && payer.get("organization_id").is_none()
    );
    assert_eq!(payer["qr_payload"], address);
    let block_time = now() + 1;
    let deposit = |n: u8| Deposit {
        network: Network::BaseSepolia,
        transaction_id: format!("0x{}", format!("{n:02x}").repeat(32)),
        event_index: "0".into(),
        sender: format!("0x{}", "11".repeat(20)),
        recipient: address.clone(),
        token_identifier: token.into(),
        amount_raw: "1000000".into(),
        decimals: 6,
        position: 10 + u64::from(n),
        block_hash: Some(format!("0x{}", "bb".repeat(32))),
        block_time,
        evidence_sha256: "a".repeat(64),
    };
    assert_eq!(
        need(receiving::retain(stage, org, collection, vec![deposit(1)]).await),
        1
    );
    let partial = need(orders::public(stage, public_token).await);
    assert_eq!(partial["state"], "partially_paid");
    assert_eq!(partial["remaining_raw"], "1000000");
    let (a, b) = tokio::join!(
        receiving::retain(stage, org, collection, vec![deposit(2)]),
        receiving::retain(stage, org, collection, vec![deposit(2)])
    );
    assert_eq!(need(a) + need(b), 1);
    let paid = need(orders::public(stage, public_token).await);
    assert_eq!(paid["state"], "paid");
    assert_eq!(paid["finalized_on_time_raw"], "2000000");
    assert_eq!(paid["ledger_credit_created"], false);
    assert_eq!(paid["business_fulfillment_asserted"], false);
    let metered: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND source_id=$2",
        )
        .bind(org)
        .bind(id)
        .fetch_one(pool)
        .await,
    );
    assert_eq!(metered, 1);
    assert_eq!(
        need(usage::read(stage, org).await)["usage"]["completed_operations"],
        1
    );
    outcomes::assert_storage(
        stage,
        org,
        user,
        &headers,
        "checkout",
        id,
        azums_providers::native_receipts::Status::ObservedComplete,
    )
    .await;
    assert_eq!(
        need(receiving::retain(stage, org, collection, vec![deposit(2)]).await),
        0
    );
    let mut conflicting = deposit(2);
    conflicting.amount_raw = "1000001".into();
    assert!(
        receiving::retain(stage, org, collection, vec![conflicting])
            .await
            .is_err()
    );
    assert_eq!(
        need(orders::public(stage, public_token).await)["state"],
        "review"
    );
    assert!(orders::list(stage, Uuid::new_v4(), Some(id)).await.is_err());
    assert!(
        receiving::list(stage, Uuid::new_v4(), Some(collection))
            .await
            .is_err()
    );
    for table in [
        "native_receiving_accounts",
        "native_payment_orders",
        "native_deposits",
        "native_financial_events",
        "native_usage_events",
    ] {
        assert!(
            db::query(&format!("DELETE FROM {table} WHERE organization_id=$1"))
                .bind(org)
                .execute(pool)
                .await
                .is_err()
        );
    }
    let mut new_headers = headers.clone();
    new_headers.insert("idempotency-key", need("native_new_checkout_qa".parse()));
    assert!(
        orders::create(stage, org, &new_headers, body, Uuid::new_v4())
            .await
            .is_err(),
        "an expired or paid destination cannot be reassigned to a new order"
    );
    // Admission uses the same PostgreSQL tenant lock for quotas, reservations,
    // exact intent identity and nonce ownership. These are protocol-only keys.
    let recipient = format!("0x{}", "33".repeat(20));
    let change = json!({"expected_revision":0,"enabled":true,"max_operation_raw":"1000000","max_daily_raw":"1500000","recipients":[recipient],"wallet_ids":[wallet],"testnet_unscreened_acknowledged":true,"valid_for_seconds":600});
    need(policy::change(stage, org, user, change.clone(), Uuid::new_v4()).await);
    assert!(
        policy::change(stage, org, user, change, Uuid::new_v4())
            .await
            .is_err(),
        "policy revision is an optimistic fence"
    );
    let control = json!({"network":"base_sepolia","address":address,"child":Uuid::new_v4(),"credential_id":"protocol_only_public_id"});
    let balance = json!({"assets":[{"symbol":"USDC","raw":"100000000"},{"symbol":"ETH","raw":"1000000000000000000"}]});
    let input = |reference: &str| transfers::Create {
        asset: None,
        fee_sponsorship_requested: false,
        wallet_id: wallet,
        merchant_reference: reference.into(),
        recipient: recipient.clone(),
        amount_raw: "1000000".into(),
        max_fee_raw: "1000000000000".into(),
        source_token_account: None,
        destination_token_account: None,
    };
    let plan = quoted_plan(azums_providers::native::usdc::BaseUsdcTransfer {
        sender: address.clone(),
        recipient: recipient.clone(),
        amount_raw: "1000000".into(),
        nonce: 0,
        gas_price_wei: "1000000".into(),
        gas_limit: 100000,
        fee_quote: None,
    });
    let one = input("original_native_1");
    let two = input("original_native_2");
    let k1 = crypto::hash("original_native_1");
    let k2 = crypto::hash("original_native_2");
    // Old policy bodies stay valid but never imply approval of new fee terms.
    assert_eq!(
        need(policy::read(stage, org).await)["policy"]["base_fee_estimates_acknowledged"],
        false
    );
    assert!(
        transfers::admit(
            stage,
            org,
            user,
            transfers::Admission {
                company_quote: None,
                k: &k1,
                request_sha: &k1,
                input: &one,
                kind: "payout",
                plan: &plan,
                wallet: &control,
                balance: &balance
            }
        )
        .await
        .is_err()
    );
    need(policy::change(stage,org,user,json!({"expected_revision":1,"enabled":true,"max_operation_raw":"1000000","max_daily_raw":"1500000","recipients":[recipient],"wallet_ids":[wallet],"testnet_unscreened_acknowledged":true,"base_fee_estimates_acknowledged":true,"valid_for_seconds":600}),Uuid::new_v4()).await);
    let mut insufficient = one.clone();
    insufficient.max_fee_raw = "100000000000".into(); // Execution alone, excluding L1/operator.
    assert!(
        transfers::admit(
            stage,
            org,
            user,
            transfers::Admission {
                company_quote: None,
                k: &k1,
                request_sha: &k1,
                input: &insufficient,
                kind: "payout",
                plan: &plan,
                wallet: &control,
                balance: &balance
            }
        )
        .await
        .is_err()
    );
    let mut missing_quote = plan.clone();
    if let transfers::Plan::BaseSepolia(p) = &mut missing_quote {
        p.fee_quote = None;
    }
    assert!(
        transfers::admit(
            stage,
            org,
            user,
            transfers::Admission {
                company_quote: None,
                k: &k1,
                request_sha: &k1,
                input: &one,
                kind: "payout",
                plan: &missing_quote,
                wallet: &control,
                balance: &balance
            }
        )
        .await
        .is_err()
    );
    let (a, b) = tokio::join!(
        transfers::admit(
            stage,
            org,
            user,
            transfers::Admission {
                company_quote: None,
                k: &k1,
                request_sha: &k1,
                input: &one,
                kind: "payout",
                plan: &plan,
                wallet: &control,
                balance: &balance
            }
        ),
        transfers::admit(
            stage,
            org,
            user,
            transfers::Admission {
                company_quote: None,
                k: &k2,
                request_sha: &k2,
                input: &two,
                kind: "payout",
                plan: &plan,
                wallet: &control,
                balance: &balance
            }
        )
    );
    assert_ne!(
        a.is_ok(),
        b.is_ok(),
        "concurrent day reservations cannot exceed the limit: {a:?}; {b:?}"
    );
    let (id, k, original) = if let Ok(id) = a {
        (id, k1, one)
    } else {
        (need(b), k2, two)
    };
    assert_eq!(
        need(
            transfers::admit(
                stage,
                org,
                user,
                transfers::Admission {
                    company_quote: None,
                    k: &k,
                    request_sha: &k,
                    input: &original,
                    kind: "payout",
                    plan: &plan,
                    wallet: &control,
                    balance: &balance
                }
            )
            .await
        ),
        id
    );
    assert!(
        transfers::admit(
            stage,
            org,
            user,
            transfers::Admission {
                company_quote: None,
                k: &k,
                request_sha: &"b".repeat(64),
                input: &original,
                kind: "payout",
                plan: &plan,
                wallet: &control,
                balance: &balance
            }
        )
        .await
        .is_err()
    );
    let req = need(transfers::signing_request(stage, org, id).await);
    assert_eq!(req["platform_can_sign"], false);
    assert!(
        req["original_body"]
            .as_str()
            .is_some_and(|s| s.contains("ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2"))
    );
    let unsigned = match &plan {
        transfers::Plan::BaseSepolia(v) => need(v.unsigned()),
        _ => unreachable!(),
    };
    let sign = |key: &secp256k1::SecretKey| {
        let sig = secp256k1::Secp256k1::signing_only().sign_ecdsa_recoverable(
            secp256k1::Message::from_digest(azums_providers::native::keccak(&unsigned)),
            key,
        );
        let (v, rs) = sig.serialize_compact();
        transfers::Signature {
            fee_payer_signature: None,
            event_account_signature: None,
            r: azums_providers::native::hex(&rs[..32]),
            s: azums_providers::native::hex(&rs[32..]),
            v: i32::from(v).to_string(),
        }
    };
    let other_key = need(secp256k1::SecretKey::from_byte_array([19; 32]));
    assert!(
        transfers::accept_signature(stage, org, id, sign(&other_key))
            .await
            .is_err(),
        "another signer cannot authorize the original"
    );
    let signed = need(transfers::accept_signature(stage, org, id, sign(&signing_key)).await);
    assert_eq!(signed["transfers"][0]["state"], "signed");
    assert_eq!(
        need(transfers::accept_signature(stage, org, id, sign(&signing_key)).await)["transfers"][0]
            ["transaction_id"],
        signed["transfers"][0]["transaction_id"]
    );
    assert!(
        transfers::cancel_unsigned(stage, org, id).await.is_err(),
        "a public signature cannot release reservations"
    );
    assert!(
        transfers::list(stage, Uuid::new_v4(), Some(id))
            .await
            .is_err()
    );
    for statement in [
        "UPDATE native_transfers SET recipient='replacement' WHERE id=$1",
        "UPDATE native_transfers SET transaction_id='replacement' WHERE id=$1",
        "UPDATE native_transfers SET state='cancelled_unsigned' WHERE id=$1",
        "DELETE FROM native_transfers WHERE id=$1",
    ] {
        assert!(db::query(statement).bind(id).execute(pool).await.is_err());
    }
    assert!(
        !transfers::dispatch_enabled(),
        "isolated protocol suite cannot enable execution"
    );
    assert!(
        transfers::dispatch(stage, org, id).await.is_err(),
        "closed execution gate must reject before any RPC"
    );
    // A timeout preserves the original public signature and the one-use fence.
    need(
        db::query(
            "UPDATE native_transfers SET state='dispatching',dispatch_attempts=1 WHERE id=$1",
        )
        .bind(id)
        .execute(pool)
        .await,
    );
    need(
        db::query("UPDATE native_transfers SET state='unknown_outcome' WHERE id=$1")
            .bind(id)
            .execute(pool)
            .await,
    );
    assert!(transfers::cancel_unsigned(stage, org, id).await.is_err());
    assert!(
        db::query("UPDATE native_transfers SET dispatch_attempts=0 WHERE id=$1")
            .bind(id)
            .execute(pool)
            .await
            .is_err()
    );
    let original_signature =
        need(transfers::accept_signature(stage, org, id, sign(&signing_key)).await);
    assert_eq!(
        original_signature["transfers"][0]["state"],
        "unknown_outcome"
    );
    assert!(!original_signature.to_string().contains("signature_cipher"));
    assert!(
        !original_signature
            .to_string()
            .contains(&sign(&signing_key).r)
    );
    let evidence = need(records::list(stage, org).await);
    assert_eq!(evidence["counts"]["unresolved_transfers"], 1);
    assert_eq!(evidence["recovery"][0]["replacement_authorized"], false);
    assert_eq!(evidence["signed_receipts_available"], true);
    let foreign = need(records::list(stage, Uuid::new_v4()).await);
    assert_eq!(foreign["events"], json!([]));
    assert_eq!(foreign["recovery"], json!([]));
    let item1 = input("native_batch_first");
    let item2 = input("native_batch_second");
    let batch_body = json!({"items":[item1,item2]});
    let mut batch_headers = headers.clone();
    batch_headers.insert("idempotency-key", need("native_batch_original".parse()));
    let (a, b) = tokio::join!(
        batches::create(stage, org, user, &batch_headers, batch_body.clone()),
        batches::create(stage, org, user, &batch_headers, batch_body.clone())
    );
    let a = need(a);
    assert_eq!(a, need(b));
    let batch_id = need(uid(need(a["batches"][0]["id"].as_str().ok_or("batch id"))));
    let mut changed = batch_body.clone();
    changed["items"][0]["amount_raw"] = json!("1");
    assert!(
        batches::create(stage, org, user, &batch_headers, changed)
            .await
            .is_err()
    );
    assert_eq!(a["batches"][0]["items"][0]["state"], "not_prepared");
    need(policy::change(stage,org,user,json!({"expected_revision":2,"enabled":true,"max_operation_raw":"1000000","max_daily_raw":"5000000","recipients":[recipient],"wallet_ids":[wallet],"testnet_unscreened_acknowledged":true,"base_fee_estimates_acknowledged":true,"valid_for_seconds":600}),Uuid::new_v4()).await);
    let child_key = crypto::hash(&crypto::hash(&format!("native-batch:{batch_id}:0")));
    let child_sha = crypto::hash(&json!({"kind":"batch_item","intent":item1}).to_string());
    let mut child_plan = plan.clone();
    if let transfers::Plan::BaseSepolia(p) = &mut child_plan {
        p.nonce = 1;
    }
    // A quote for the old nonce must fail rather than blessing a replacement.
    if let transfers::Plan::BaseSepolia(p) = &child_plan {
        assert!(
            need(p.fee_quote.as_ref().ok_or("quote"))
                .validate(p, now())
                .is_err()
        );
        child_plan = quoted_plan(p.clone());
    }
    let child = need(
        transfers::admit(
            stage,
            org,
            user,
            transfers::Admission {
                company_quote: None,
                k: &child_key,
                request_sha: &child_sha,
                input: &item1,
                kind: "batch_item",
                plan: &child_plan,
                wallet: &control,
                balance: &balance,
            },
        )
        .await,
    );
    let updated = need(batches::list(stage, org, Some(batch_id)).await);
    assert_eq!(
        updated["batches"][0]["items"][0]["transfer_id"],
        child.to_string()
    );
    assert_eq!(updated["batches"][0]["items"][1]["state"], "not_prepared");
    assert!(
        batches::list(stage, Uuid::new_v4(), Some(batch_id))
            .await
            .is_err()
    );
    let treasury_id = Uuid::new_v4();
    need(db::query("INSERT INTO native_treasury_destinations(id,organization_id,wallet_id,label,created_by) VALUES($1,$2,$3,'Protocol-only destination',$4)").bind(treasury_id).bind(org).bind(wallet).bind(user).execute(pool).await);
    assert_eq!(
        need(treasury::list(stage, org).await)["destinations"][0]["wallet_id"],
        wallet.to_string()
    );
    assert!(treasury::sweep(stage,org,user,treasury_id,&headers,json!({"source_wallet_id":wallet,"merchant_reference":"forbidden-self-sweep","amount_raw":"1","max_fee_raw":"1"})).await.is_err(),"self sweep fails before any provider call");
    for table in [
        "native_transfer_batches",
        "native_batch_items",
        "native_treasury_destinations",
        "native_transfer_policies",
    ] {
        assert!(
            db::query(&format!("DELETE FROM {table} WHERE organization_id=$1"))
                .bind(org)
                .execute(pool)
                .await
                .is_err()
        );
    }
    let native_base = format!("/v1/organizations/{org}/native");
    let authorized = need(
        route(
            stage,
            &Method::GET,
            &format!("{native_base}/records"),
            &headers,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(authorized["organization_id"], org.to_string());
    assert!(
        route(
            stage,
            &Method::GET,
            &format!("/v1/organizations/{}/native/records", Uuid::new_v4()),
            &headers,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    let api_key = format!("azums_staging_{}", crypto::random_token());
    need(db::query("INSERT INTO iam_api_keys(id,organization_id,name,token_hash,prefix,scopes,environment,created_by,expires_at) VALUES($1,$2,'Native scope QA',$3,'azums_staging_qa',$4,'staging',$5,now()+interval '1 hour')").bind(Uuid::new_v4()).bind(org).bind(crypto::hash(&api_key)).bind(vec!["organization:read","outcomes:read"]).bind(user).execute(pool).await);
    let mut api = headers.clone();
    api.insert("authorization", need(format!("Bearer {api_key}").parse()));
    need(
        route(
            stage,
            &Method::GET,
            &format!("{native_base}/records"),
            &api,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    assert!(
        route(
            stage,
            &Method::GET,
            &format!("{native_base}/payouts"),
            &api,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err(),
        "scoped key cannot borrow an owner cookie"
    );
    assert!(
        route(
            stage,
            &Method::POST,
            &format!("{native_base}/payouts/{id}/signature"),
            &api,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    let mut conn = need(pool.acquire().await);
    for section in ["payments", "outcomes", "infrastructure"] {
        need(super::super::staff_sections::read(&mut conn, &stage.config, section).await);
    }
    need(
        db::query("UPDATE organizations SET status='suspended' WHERE id=$1")
            .bind(org)
            .execute(pool)
            .await,
    );
    let mut new_headers = headers.clone();
    new_headers.insert("idempotency-key", need("native_suspended_new".parse()));
    let denied_new=orders::create(stage,org,&new_headers,json!({"collection_id":collection,"merchant_reference":"suspended_new","title":"Not admitted","amount_raw":"1","expires_in_seconds":60}),Uuid::new_v4()).await;
    assert!(
        matches!(denied_new, Err(Error(StatusCode::FORBIDDEN, _))),
        "suspended workspaces cannot admit new chargeable work"
    );
    need(orders::list(stage, org, None).await);
    need(orders::public(stage, public_token).await);
    need(
        db::query("UPDATE native_transfers SET state='signing',signing_attempts=1 WHERE id=$1")
            .bind(child)
            .execute(pool)
            .await,
    );
    let original = need(
        db::query_scalar::<_, String>("SELECT customer_request FROM native_transfers WHERE id=$1")
            .bind(child)
            .fetch_one(pool)
            .await,
    );
    let original = need(decode(&original));
    let activity = Uuid::new_v4();
    let response = json!({"activity":{"id":activity,"organizationId":original["organizationId"],"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","intent":{"signRawPayloadIntentV2":original["parameters"]},"status":"ACTIVITY_STATUS_REJECTED"}});
    need(signing::retain(stage, org, child, response.clone()).await);
    need(signing::retain(stage, org, child, response.clone()).await);
    assert_eq!(
        need(
            db::query_scalar::<_, i64>(
                "SELECT count(*) FROM native_signing_observations WHERE transfer_id=$1"
            )
            .bind(child)
            .fetch_one(pool)
            .await
        ),
        1
    );
    let mut changed = response.clone();
    changed["activity"]["id"] = json!(Uuid::new_v4());
    assert!(signing::retain(stage, org, child, changed).await.is_err());
    let mut changed = response;
    changed["activity"]["intent"]["signRawPayloadIntentV2"]["payload"] = json!("replacement");
    assert!(signing::retain(stage, org, child, changed).await.is_err());
    assert!(
        db::query("DELETE FROM native_signing_activities WHERE transfer_id=$1")
            .bind(child)
            .execute(pool)
            .await
            .is_err()
    );
    need(
        db::query("UPDATE organizations SET status='active' WHERE id=$1")
            .bind(org)
            .execute(pool)
            .await,
    );
    super::super::wallet_ownership::assert_storage(stage, org, user, &headers).await;
    webhooks::assert_storage(stage, org, user, &headers).await;
    finality::assert_failed_original(stage, org, id).await;
    let native_receipt = outcomes::assert_storage(
        stage,
        org,
        user,
        &headers,
        "transfer",
        id,
        azums_providers::native_receipts::Status::FailedFinalized,
    )
    .await;
    need(
        route(
            stage,
            &Method::GET,
            &format!("/v1/organizations/{org}/native/outcomes"),
            &api,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    assert!(route(stage,&Method::POST,&format!("/v1/organizations/{org}/native/outcomes/transfer/{id}/issue"),&api,json!({"expected_source_sha256":native_receipt["receipt"]["document"]["source_sha256"]}),Uuid::new_v4()).await.is_err(),"a read-only key cannot borrow the owner's cookie to issue receipts");
    let activity = need(
        super::super::workflows::route(
            stage,
            &Method::GET,
            &format!("/v1/organizations/{org}/workflows/native_transfer/{id}"),
            &headers,
        )
        .await,
    );
    assert_eq!(activity["phase"], "failed");
    assert_eq!(activity["service"], "payouts");
    assert_eq!(activity["amount"]["raw"], "1000000");
    assert_eq!(activity["amount"]["decimals"], 6);
    let checkout_activity = need(
        super::super::workflows::route(
            stage,
            &Method::GET,
            &format!(
                "/v1/organizations/{org}/workflows/native_checkout/{}",
                need(orders::list(stage, org, None).await)["orders"][0]["id"]
                    .as_str()
                    .unwrap_or("invalid")
            ),
            &headers,
        )
        .await,
    );
    assert_eq!(checkout_activity["phase"], "recorded");
    assert_eq!(checkout_activity["stablecoin_settlement_asserted"], false);
    let limited = need(
        super::super::workflows::route(
            stage,
            &Method::GET,
            &format!("/v1/organizations/{org}/workflows"),
            &api,
        )
        .await,
    );
    assert_eq!(
        limited["operations"],
        json!([]),
        "a scoped key cannot borrow an owner cookie for activity reads"
    );
    assert!(
        super::super::workflows::route(
            stage,
            &Method::GET,
            &format!("/v1/organizations/{org}/workflows/native_transfer/{id}"),
            &api
        )
        .await
        .is_err()
    );
    if let Ok(path) = std::env::var("AZUMS_TEST_WORKFLOW_NATIVE_EVIDENCE") {
        need(std::fs::write(
            path,
            need(serde_json::to_vec(&json!([activity, checkout_activity]))),
        ));
    }
    let evidence = need(std::env::var("AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE"));
    let invoice_response = usage::assert_storage(stage, org, user, &headers, &api).await;
    fees::assert_storage(stage, org, id).await;
    let compliance = compliance::assert_storage(stage, org, user, wallet, id, &headers, &api).await;
    let automated = automated_sweeps::assert_storage(stage, org, user, wallet).await;
    let solana_metadata = solana_pay::assert_storage(stage, org, user, &headers, wallet).await;
    for section in ["billing", "outcomes", "compliance"] {
        let mut conn = need(stage.pool.acquire().await);
        let view =
            need(super::super::staff_sections::read(&mut conn, &stage.config, section).await);
        assert!(
            view["total_count"].as_u64().is_some_and(|n| n > 0),
            "canonical admin projection {section}"
        );
        assert_eq!(view["administrative_writes_enabled"], false);
        assert_eq!(view["financial_execution_enabled"], false);
        for forbidden in ["signature_cipher", "mfa_cipher", "seed_hex", "secret_key"] {
            assert!(!view.to_string().contains(forbidden));
        }
    }
    let gas = sponsorship::tests::assert_storage(stage).await;
    cross_chain::assert_storage(stage).await;
    let responses = json!({
        "get_v1_organizations_org_native_gas":gas,
        "get_v1_organizations_org_native_compliance":compliance,
        "get_v1_organizations_org_native_collections":need(receiving::list(stage,org,None).await),
        "get_v1_organizations_org_native_orders":need(orders::list(stage,org,None).await),
        "post_v1_organizations_org_native_orders":need(orders::list(stage,org,Some(original_order_id)).await)["orders"][0],
        "get_v1_native_checkout_token":need(orders::public(stage,public_token).await),
        "get_v1_organizations_org_native_payouts":need(transfers::list(stage,org,None).await),
        "get_v1_organizations_org_native_policy":need(policy::read(stage,org).await),
        "get_v1_organizations_org_native_batches":need(batches::list(stage,org,None).await),
        "get_v1_organizations_org_native_treasury":need(treasury::list(stage,org).await),
        "get_v1_organizations_org_native_records":need(records::list(stage,org).await),
        "get_v1_organizations_org_native_webhooks":need(webhooks::list(stage,org).await),
        "get_v1_organizations_org_native_billing":need(usage::read(stage,org).await),
        "get_v1_organizations_org_native_billing_invoices_id":need(usage::invoice(stage,org,need(uid(need(invoice_response["original_invoice_id"].as_str().ok_or("invoice"))))).await),
        "post_v1_organizations_org_native_billing_invoices":invoice_response,
        "get_v1_organizations_org_native_outcomes":need(outcomes::list(stage,org).await),
        "get_v1_organizations_org_native_outcomes_kind_id":need(outcomes::preview(stage,org,"transfer",id).await),
        "get_v1_organizations_org_native_outcomes_receipts_id":native_receipt,
        "get_v1_organizations_org_native_treasury_policies":automated,
        "get_v1_native_checkout_token_solana_pay":solana_metadata
    });
    need(std::fs::write(
        evidence,
        need(serde_json::to_vec(&responses)),
    ));
}

// Isolated read-evidence fixture only; production preparation obtains this
// snapshot through Alchemy's network-verified fixed oracle adapter.
pub(super) fn quoted_plan(
    mut p: azums_providers::native::usdc::BaseUsdcTransfer,
) -> transfers::Plan {
    fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
        r.unwrap_or_else(|e| panic!("isolated fee snapshot: {e:?}"))
    }

    let execution = (need(p.gas_price_wei.parse::<u128>()) * u128::from(p.gas_limit)).to_string();
    let total = need(azums_providers::balances::add_raw(&execution, "130"));
    p.fee_quote = Some(need(serde_json::from_value(json!({
    "unsigned_sha256":azums_providers::digest(&need(p.unsigned())),
    "block_number":100,"block_hash":format!("0x{}","12".repeat(32)),"quoted_at_epoch":now(),
    "execution_raw":execution,"l1_estimate_raw":"123","operator_estimate_raw":"7","total_estimate_raw":total,
    "oracle_code_sha256":"a".repeat(64),"estimate_only":true,"onchain_total_cap_enforced":false
    }))));
    transfers::Plan::BaseSepolia(p)
}
