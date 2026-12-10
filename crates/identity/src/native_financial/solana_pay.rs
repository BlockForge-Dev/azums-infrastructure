//! Public payer-owned Solana Pay transaction offers. Never signs or broadcasts.
use super::*;
use data_encoding::BASE64;
pub(crate) fn path(path: &str) -> bool {
    let p: Vec<_> = path.trim_matches('/').split('/').collect();
    matches!(p.as_slice(),["v1","native-checkout",token,"solana-pay"] if token.len()==64&&token.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)))
}
fn payable(order: &Value) -> Result<()> {
    let asset: assets::SolanaAsset = serde_json::from_value(order["asset"].clone())
        .map_err(|_| conflict("unsupported payment asset"))?;
    if asset.local_only() {
        #[cfg(test)]
        if !crate::local_financial_system::active() {
            return Err(conflict("isolated payer context required"));
        }
        #[cfg(not(test))]
        return Err(conflict("isolated payer context required"));
    }
    if order["network"] != "solana_devnet"
        || order["token_identifier"] != asset.mint()
        || order["decimals"] != 6
        || order["testnet"] != true
        || order["review_required"] != false
        || !matches!(
            order["state"].as_str(),
            Some("awaiting_payment" | "partially_paid")
        )
        || order["expires_at_epoch"]
            .as_u64()
            .is_none_or(|expiry| expiry <= now())
    {
        return Err(conflict("this payment request is not open"));
    }
    canonical_amount(order["remaining_raw"].as_str().ok_or_else(internal)?)?;
    Ok(())
}
pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    token: &str,
    body: Value,
) -> Result<Value> {
    let order = orders::public(state, token).await?;
    payable(&order)?;
    if method == Method::GET {
        return Ok(
            json!({"label":format!("{} · Solana Devnet",order["merchant_name"].as_str().ok_or_else(internal)?),"icon":"https://staging.getazums.com/azums-mark.svg"}),
        );
    }
    if method != Method::POST {
        return Err(missing());
    }
    // Solana Pay permits additional request fields. Only the public payer key is used.
    let account = body["account"]
        .as_str()
        .ok_or_else(|| bad("payer wallet account required"))?;
    azums_providers::native::solana_public(account).map_err(bad)?;
    let (merchant,receiving,activation):(String,String,i64)=db::query_as("SELECT r.owner_address,r.address,r.activation_position FROM native_payment_orders o JOIN native_receiving_accounts r ON r.organization_id=o.organization_id AND r.id=o.receiving_id WHERE o.public_token_hash=$1 AND o.environment='staging'").bind(crypto::hash(token)).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let plan = rpc
        .prepare_solana_checkout_token(
            serde_json::from_value(order["asset"].clone())
                .map_err(|_| bad("unsupported payer asset"))?,
            account,
            &merchant,
            &receiving,
            order["remaining_raw"].as_str().ok_or_else(internal)?,
        )
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "a payable wallet transaction could not be prepared",
            )
        })?;
    if plan.description().map_err(bad)?["destination_observation_slot"]
        .as_u64()
        .is_none_or(|slot| slot < activation as u64)
    {
        return Err(conflict("receiving account recheck predates activation"));
    }
    let latest = orders::public(state, token).await?;
    payable(&latest)?;
    if latest["remaining_raw"] != order["remaining_raw"]
        || latest["receiving_address"] != order["receiving_address"]
    {
        return Err(conflict("payment evidence changed; refresh the checkout"));
    }
    offer(&plan, &latest)
}
fn offer(plan: &azums_providers::native::usdc::SolanaUsdcTransfer, order: &Value) -> Result<Value> {
    payable(order)?;
    let described = plan.description().map_err(bad)?;
    if described["amount_raw"] != order["remaining_raw"]
        || described["destination_token_account"] != order["receiving_address"]
    {
        return Err(conflict(
            "payer transaction differs from the payment request",
        ));
    }
    Ok(
        json!({"transaction":BASE64.encode(&plan.unsigned_transaction().map_err(bad)?),"message":format!("{} {} on Solana Devnet only. {}",azums_providers::balances::decimal(order["remaining_raw"].as_str().ok_or_else(internal)?,6).map_err(bad)?,order["asset"].as_str().ok_or_else(internal)?,order["title"].as_str().ok_or_else(internal)?)}),
    )
}
#[cfg(test)]
pub(super) use tests::assert_storage;
#[cfg(test)]
mod tests {
    use super::*;
    fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
        r.unwrap_or_else(|e| panic!("isolated Solana Pay: {e:?}"))
    }
    #[test]
    fn payer_offer_rejects_closed_wrong_asset_and_ambiguous_obligations() {
        let base = json!({"network":"solana_devnet","asset":"USDC","token_identifier":azums_providers::balances::SOL_USDC,"decimals":6,"testnet":true,"review_required":false,"state":"partially_paid","expires_at_epoch":now()+300,"remaining_raw":"1"});
        assert!(payable(&base).is_ok());
        for (field, value) in [
            ("network", json!("base_sepolia")),
            ("asset", json!("USDT")),
            ("decimals", json!(2)),
            ("state", json!("paid")),
            ("state", json!("review")),
            ("state", json!("late_payment")),
            ("state", json!("expired")),
            ("review_required", json!(true)),
            ("remaining_raw", json!("0")),
            ("remaining_raw", json!("01")),
            ("expires_at_epoch", json!(now() - 1)),
        ] {
            let mut bad = base.clone();
            bad[field] = value;
            assert!(payable(&bad).is_err(), "{field}");
        }
        assert!(path(&format!(
            "/v1/native-checkout/{}/solana-pay",
            "a".repeat(64)
        )));
        assert!(!path("/v1/organizations/anything/native/payouts"));
    }
    #[test]
    fn public_offer_binds_the_remaining_obligation_and_exact_receiving_token_account() {
        let b58 = azums_providers::native::base58;
        let key = need(ring::signature::Ed25519KeyPair::from_seed_unchecked(
            &[7; 32],
        ));
        use ring::signature::KeyPair;
        let source = b58(&[10; 32]);
        let destination = b58(&[11; 32]);
        let payer = b58(key.public_key().as_ref());
        let plan: azums_providers::native::usdc::SolanaUsdcTransfer = need(serde_json::from_value(
            json!({"source":{"address":source,"owner":payer,"amount":5000000,"slot":100},"destination":{"address":destination,"owner":b58(&[8;32]),"amount":0,"slot":100},"amount_raw":"1000001","recent_blockhash":b58(&[9;32]),"last_valid_block_height":500}),
        ));
        let mut order = json!({"network":"solana_devnet","asset":"USDC","token_identifier":azums_providers::balances::SOL_USDC,"decimals":6,"testnet":true,"review_required":false,"state":"partially_paid","expires_at_epoch":now()+300,"remaining_raw":"1000001","receiving_address":destination,"title":"Isolated payer offer"});
        let offered = need(offer(&plan, &order));
        let bytes =
            need(BASE64.decode(need(offered["transaction"].as_str().ok_or("wire")).as_bytes()));
        assert_eq!(bytes[0], 1);
        assert!(bytes[1..65].iter().all(|b| *b == 0));
        assert!(plan.verify_signature(&bytes[1..65]).is_err());
        assert!(
            need(offered["message"].as_str().ok_or("message"))
                .contains("1.000001 USDC on Solana Devnet")
        );
        order["remaining_raw"] = json!("1000000");
        assert!(offer(&plan, &order).is_err());
        order["remaining_raw"] = json!("1000001");
        order["receiving_address"] = json!(b58(&[12; 32]));
        assert!(offer(&plan, &order).is_err());
    }
    pub(crate) async fn assert_storage(
        state: &IdentityState,
        org: Uuid,
        user: Uuid,
        h: &HeaderMap,
        original_wallet: Uuid,
    ) -> Value {
        let b58 = azums_providers::native::base58;
        let enrollment:Uuid=need(db::query_scalar("SELECT enrollment_id FROM native_wallet_accounts WHERE organization_id=$1 AND id=$2").bind(org).bind(original_wallet).fetch_one(&state.pool).await);
        let wallet = Uuid::new_v4();
        let receiving = Uuid::new_v4();
        let owner = b58(&[21; 32]);
        let destination = b58(&[22; 32]);
        need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','solana_devnet',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(&owner).execute(&state.pool).await);
        let proof = ReceivingAccount {
            network: Network::SolanaDevnet,
            owner: owner.clone(),
            address: destination.clone(),
            token_identifier: azums_providers::balances::SOL_USDC.into(),
            decimals: 6,
            position: 100,
        };
        let raw = need(serde_json::to_string(&proof));
        need(db::query("INSERT INTO native_receiving_accounts(id,organization_id,wallet_id,environment,network,asset,token_identifier,decimals,address,owner_address,activation_position,proof_document,proof_sha256,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,'staging','solana_devnet','USDC',$4,6,$5,$6,100,$7,$8,$9,$8,$8)").bind(receiving).bind(org).bind(wallet).bind(azums_providers::balances::SOL_USDC).bind(&destination).bind(&owner).bind(&raw).bind(crypto::hash(&raw)).bind(user).execute(&state.pool).await);
        need(
            db::query(
                "INSERT INTO native_receiving_polling(receiving_id,last_position) VALUES($1,100)",
            )
            .bind(receiving)
            .execute(&state.pool)
            .await,
        );
        let mut headers = h.clone();
        headers.insert(
            "idempotency-key",
            need("isolated_solana_pay_original".parse()),
        );
        let order=need(orders::create(state,org,&headers,json!({"collection_id":receiving,"merchant_reference":"SOLANA-PAY-QA","title":"Isolated Solana payer","amount_raw":"2000000","expires_in_seconds":600}),Uuid::new_v4()).await);
        let token = need(order["checkout_path"].as_str().ok_or("path")).trim_start_matches("/pay/");
        let callback = format!("/v1/native-checkout/{token}/solana-pay");
        assert_eq!(
            order["qr_payload"],
            format!("solana:https://staging.getazums.com{callback}")
        );
        let mut cfg = (*state.config).clone();
        cfg.browser_origin = "https://staging.getazums.com".into();
        cfg.browser_boundary = need(azums_platform::browser::BrowserBoundary::configure(
            "staging",
            &cfg.browser_origin,
            Some(&cfg.browser_origin),
            Some("172.29.45.10"),
        ));
        let http = IdentityState {
            pool: state.pool.clone(),
            config: Arc::new(cfg),
        };
        async fn request(
            state: &IdentityState,
            method: Method,
            path: &str,
            body: Value,
            bearer: bool,
        ) -> Response {
            let mut request = need(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header("x-azums-client-ip", "192.0.2.123")
                    .header("origin", "https://payer.example.test")
                    .header("content-type", "application/json")
                    .body(axum::body::Body::from(body.to_string())),
            );
            request
                .extensions_mut()
                .insert(ConnectInfo(SocketAddr::from(([172, 29, 45, 10], 40000))));
            if bearer {
                request.headers_mut().insert(
                    "authorization",
                    HeaderValue::from_static("Bearer must-not-be-used"),
                );
            }
            crate::handle(
                State(state.clone()),
                Extension(RequestId(Uuid::new_v4())),
                request,
            )
            .await
        }
        let metadata = request(&http, Method::GET, &callback, json!({}), false).await;
        assert_eq!(metadata.status(), StatusCode::OK);
        assert_eq!(metadata.headers()["access-control-allow-origin"], "*");
        assert!(
            !metadata
                .headers()
                .contains_key("access-control-allow-credentials")
        );
        let metadata: Value = need(serde_json::from_slice(&need(
            to_bytes(metadata.into_body(), 8192).await,
        )));
        assert_eq!(
            request(
                &http,
                Method::POST,
                &callback,
                json!({"account":"invalid"}),
                false
            )
            .await
            .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            request(&http, Method::POST, &callback, json!({}), true)
                .await
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            request(
                &http,
                Method::POST,
                &format!("/v1/organizations/{org}/native/payouts"),
                json!({}),
                false
            )
            .await
            .status(),
            StatusCode::FORBIDDEN,
            "public CORS must not change financial CSRF checks"
        );
        let preflight = crate::solana_pay_options(
            State(http.clone()),
            need(
                Request::builder()
                    .uri(&callback)
                    .body(axum::body::Body::empty()),
            ),
        )
        .await;
        assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
        assert_eq!(
            preflight.headers()["access-control-allow-methods"],
            "GET, POST, OPTIONS"
        );
        let id = need(uid(need(order["id"].as_str().ok_or("order id"))));
        let created:i64=need(db::query_scalar("SELECT floor(extract(epoch FROM created_at))::bigint FROM native_payment_orders WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
        let deposit = Deposit {
            network: Network::SolanaDevnet,
            transaction_id: b58(&[23; 64]),
            event_index: "0".into(),
            sender: b58(&[24; 32]),
            recipient: destination,
            token_identifier: azums_providers::balances::SOL_USDC.into(),
            amount_raw: "1000000".into(),
            decimals: 6,
            position: 101,
            block_hash: None,
            block_time: created as u64 + 1,
            evidence_sha256: "a".repeat(64),
        };
        need(receiving::retain(state, org, receiving, vec![deposit]).await);
        let partial = need(orders::public(state, token).await);
        assert_eq!(partial["state"], "partially_paid");
        assert_eq!(partial["remaining_raw"], "1000000");
        metadata
    }
}
