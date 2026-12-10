use super::*;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated automatic sweep: {e:?}"))
}
fn policy(source: Uuid, destination: Uuid) -> Input {
    Input {
        fee_sponsorship_requested: false,
        source_wallet_id: source,
        destination_id: destination,
        expected_revision: 0,
        enabled: true,
        threshold_raw: "2000000".into(),
        retain_raw: "1000000".into(),
        max_amount_raw: "5000000".into(),
        max_fee_raw: "1000000000000".into(),
        interval_seconds: 300,
        valid_for_seconds: 600,
        source_token_account: None,
        destination_token_account: None,
    }
}
#[test]
fn sweep_threshold_retention_and_cap_never_round_or_overflow() {
    let p = policy(Uuid::new_v4(), Uuid::new_v4());
    need(validate(&p));
    assert_eq!(need(amount(&p, "1999999")), None);
    assert_eq!(need(amount(&p, "2000000")), Some("1000000".into()));
    assert_eq!(need(amount(&p, "2000001")), Some("1000001".into()));
    assert_eq!(
        need(amount(&p, "9007199254740993000000")),
        Some("5000000".into())
    );
    for raw in ["01", "-1", "1e6", "1.01"] {
        assert!(amount(&p, raw).is_err());
    }
}
pub(crate) async fn assert_storage(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    source: Uuid,
) -> Value {
    // Separate protocol-only enrollment. No provider identity is created.
    let enrollment = Uuid::new_v4();
    let identity = crypto::hash(&enrollment.to_string());
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging',$4,$4,$4,'isolated-protocol','https://staging.getazums.com','connected',$5,$6,$7)").bind(enrollment).bind(org).bind(user).bind(identity).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(&state.pool).await);
    let wallet = Uuid::new_v4();
    let destination = Uuid::new_v4();
    let recipient = format!("0x{}", "55".repeat(20));
    need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(&recipient).execute(&state.pool).await);
    need(db::query("INSERT INTO native_treasury_destinations(id,organization_id,wallet_id,label,created_by) VALUES($1,$2,$3,'Isolated destination',$4)").bind(destination).bind(org).bind(wallet).bind(user).execute(&state.pool).await);
    let input = policy(source, destination);
    let raw = need(serde_json::to_string(&input));
    let hash = crypto::hash(&raw);
    let k = crypto::hash("automatic_sweep_original");
    let (a, b) = tokio::join!(
        persist(
            state,
            org,
            user,
            policy(source, destination),
            &k,
            &hash,
            Uuid::new_v4()
        ),
        persist(
            state,
            org,
            user,
            policy(source, destination),
            &k,
            &hash,
            Uuid::new_v4()
        )
    );
    let id = need(a);
    assert_eq!(id, need(b));
    let source_address: String = need(
        db::query_scalar(
            "SELECT address FROM native_wallet_accounts WHERE organization_id=$1 AND id=$2",
        )
        .bind(org)
        .bind(source)
        .fetch_one(&state.pool)
        .await,
    );
    let observation = json!({"provider":"alchemy","network":"base_sepolia","address":source_address,"testnet":true,"finality":"single_provider_reported_finalized","assets":[{"symbol":"USDC","raw":"3000001","decimals":6,"token_identifier":azums_providers::balances::BASE_USDC}]});
    let raw = observation.to_string();
    need(db::query("INSERT INTO native_wallet_observations(id,organization_id,wallet_id,document,document_sha256) VALUES($1,$2,$3,$4,$5)").bind(Uuid::new_v4()).bind(org).bind(source).bind(&raw).bind(crypto::hash(&raw)).execute(&state.pool).await);
    // Existing originals intentionally prevent new proposals. They must not be cancelled.
    assert_eq!(need(propose(state, org, id).await), 0);
    assert!(
        persist(
            state,
            org,
            user,
            policy(source, destination),
            &crypto::hash("competing_policy"),
            &hash,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    // Exercise isolated scheduling using a fresh source wallet with no native intent.
    let second = policy(wallet, destination);
    let mut self_sweep = state
        .pool
        .acquire()
        .await
        .unwrap_or_else(|_| panic!("local db"));
    assert!(parties(&mut self_sweep, org, &second).await.is_err());
    drop(self_sweep);
    let reverse: Uuid = need(
        db::query_scalar(
            "SELECT id FROM native_treasury_destinations WHERE organization_id=$1 AND wallet_id=$2",
        )
        .bind(org)
        .bind(source)
        .fetch_one(&state.pool)
        .await,
    );
    let p = policy(wallet, reverse);
    let raw = need(serde_json::to_string(&p));
    let hash = crypto::hash(&raw);
    let active = need(
        persist(
            state,
            org,
            user,
            p,
            &crypto::hash("fresh_source_policy"),
            &hash,
            Uuid::new_v4(),
        )
        .await,
    );
    let mut observed = observation;
    observed["address"] = json!(recipient);
    let raw = observed.to_string();
    need(db::query("INSERT INTO native_wallet_observations(id,organization_id,wallet_id,document,document_sha256) VALUES($1,$2,$3,$4,$5)").bind(Uuid::new_v4()).bind(org).bind(wallet).bind(&raw).bind(crypto::hash(&raw)).execute(&state.pool).await);
    let (a, b) = tokio::join!(propose(state, org, active), propose(state, org, active));
    assert_eq!(need(a) + need(b), 1);
    let value = need(list(state, org).await);
    let proposal = need(
        value["proposals"]
            .as_array()
            .and_then(|rows| {
                rows.iter()
                    .find(|p| p["source_wallet_id"] == wallet.to_string())
            })
            .ok_or("proposal"),
    );
    assert_eq!(proposal["amount_raw"], "2000001");
    assert_eq!(proposal["state"], "pending");
    assert_eq!(value["automatic_signing_enabled"], false);
    let proposal_id = need(uid(need(proposal["id"].as_str().ok_or("id"))));
    let body: String = need(
        db::query_scalar(
            "SELECT input_document FROM native_sweep_proposals WHERE organization_id=$1 AND id=$2",
        )
        .bind(org)
        .bind(proposal_id)
        .fetch_one(&state.pool)
        .await,
    );
    let intent: transfers::Create = need(serde_json::from_str(&body));
    let current: i64 = need(
        db::query_scalar(
            "SELECT max(revision) FROM native_transfer_policies WHERE organization_id=$1",
        )
        .bind(org)
        .fetch_one(&state.pool)
        .await,
    );
    need(super::super::policy::change(state,org,user,json!({"expected_revision":current,"enabled":true,"max_operation_raw":"5000000","max_daily_raw":"1000000000","recipients":[source_address],"wallet_ids":[wallet],"testnet_unscreened_acknowledged":true,"base_fee_estimates_acknowledged":true,"valid_for_seconds":600}),Uuid::new_v4()).await);
    let plan = super::super::tests::quoted_plan(azums_providers::native::usdc::BaseUsdcTransfer {
        sender: recipient.clone(),
        recipient: source_address,
        amount_raw: intent.amount_raw.clone(),
        nonce: 0,
        gas_price_wei: "1000000".into(),
        gas_limit: 100000,
        fee_quote: None,
    });
    let control = json!({"network":"base_sepolia","address":recipient,"child":Uuid::new_v4(),"credential_id":"isolated-only"});
    let balances = json!({"assets":[{"symbol":"USDC","raw":"3000001"},{"symbol":"ETH","raw":"1000000000000000000"}]});
    let k = original_key(proposal_id);
    let sha = crypto::hash(&json!({"kind":"treasury","intent":intent}).to_string());
    let admission = || transfers::Admission {
        company_quote: None,
        k: &k,
        request_sha: &sha,
        input: &intent,
        kind: "treasury",
        plan: &plan,
        wallet: &control,
        balance: &balances,
    };
    let (a, b) = tokio::join!(
        transfers::admit_proposal(state, org, user, admission(), proposal_id),
        transfers::admit_proposal(state, org, user, admission(), proposal_id)
    );
    let transfer = need(a);
    assert_eq!(transfer, need(b));
    let record = need(transfers::list(state, org, Some(transfer)).await);
    assert_eq!(record["transfers"][0]["state"], "awaiting_signature");
    assert_eq!(record["transfers"][0]["signing_attempts"], 0);
    assert_eq!(record["transfers"][0]["dispatch_attempts"], 0);
    let value = need(list(state, org).await);
    let prepared = need(
        value["proposals"]
            .as_array()
            .and_then(|rows| rows.iter().find(|p| p["id"] == proposal_id.to_string()))
            .ok_or("prepared"),
    );
    assert_eq!(prepared["state"], "prepared");
    assert_eq!(prepared["transfer_id"], transfer.to_string());
    assert!(
        prepare(
            state,
            Uuid::new_v4(),
            user,
            proposal_id,
            json!({"expected_review_sha256":proposal["review_sha256"]})
        )
        .await
        .is_err()
    );
    for sql in [
        "UPDATE native_sweep_proposals SET state='pending',transfer_id=NULL WHERE organization_id=$1",
        "UPDATE native_sweep_proposals SET input_document='{}' WHERE organization_id=$1",
        "DELETE FROM native_sweep_proposals WHERE organization_id=$1",
    ] {
        assert!(db::query(sql).bind(org).execute(&state.pool).await.is_err());
    }
    for sql in [
        "UPDATE native_sweep_policies SET enabled=false WHERE organization_id=$1",
        "DELETE FROM native_sweep_policies WHERE organization_id=$1",
    ] {
        assert!(db::query(sql).bind(org).execute(&state.pool).await.is_err());
    }
    need(list(state, org).await)
}
