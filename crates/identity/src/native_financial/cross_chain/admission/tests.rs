//! Synthetic capacity projections in the disposable financial database only.
//! These tests do not construct a publicly accepted provider proof or use RPC.
use super::*;
use azums_providers::native::cctp::SolanaCctpBurn;

fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated CCTP admission: {e:?}"))
}
async fn close(state: &IdentityState, org: Uuid, user: Uuid, parent: Uuid, id: Uuid) {
    let result = need(super::super::actions::cancel(state, org, user, parent).await);
    assert_eq!(result["workflows"][0]["stage"], "closed_before_burn");
    assert_eq!(result["workflows"][0]["source_transfer_id"], id.to_string());
}
pub(in crate::native_financial) async fn assert_admission(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    old_parent: Uuid,
    old_id: Uuid,
    plan: &SolanaCctpBurn,
) {
    let (source_wallet_id, destination_wallet_id): (Uuid, Uuid) = need(
        db::query_as(
            "SELECT source_wallet_id,destination_wallet_id FROM native_cctp_workflows WHERE id=$1",
        )
        .bind(old_parent)
        .fetch_one(&state.pool)
        .await,
    );
    let input = Create {
        source_wallet_id,
        destination_wallet_id,
        merchant_reference: Uuid::new_v4().to_string(),
        source_token_account: plan.source_token_account.clone(),
        amount_raw: plan.amount_raw.clone(),
        max_protocol_fee_raw: plan.max_protocol_fee_raw.clone(),
        source_network_fee_budget_lamports: 1_000_000,
        source_event_rent_budget_lamports: 5_000_000,
        destination_fee_budget_wei: "1000000000000".into(),
        destination_fee_risk_acknowledged: true,
    };
    let mut archive: String = need(
        db::query_scalar(
            "SELECT archive_document FROM native_cctp_event_archives WHERE source_transfer_id=$1",
        )
        .bind(old_id)
        .fetch_one(&state.pool)
        .await,
    );
    let mut source = need(plan.document());
    source["observed_at_epoch"] = json!(now());
    source["source_snapshot"] =
        json!({"source_token_balance_raw":"2000000","payer_lamports_raw":"100000000"});
    source["source_costs"] =
        json!({"network_fee_lamports":"10000","event_account_rent_lamports":"3000000"});
    let prepared = Prepared {
        parent: Uuid::new_v4(),
        source_id: Uuid::new_v4(),
        source_wallet: json!({"network":"solana_devnet","address":plan.owner,"child":Uuid::new_v4(),"credential_id":"isolated-admission"}),
        destination_wallet: json!({"network":"base_sepolia","address":plan.base_mint_recipient}),
        plan: transfers::Plan::CctpSolanaBurn(plan.clone()),
        source,
        destination: json!({"network":"base_sepolia","owner":plan.base_mint_recipient,"amount_raw":plan.amount_raw,"native_budget_wei":input.destination_fee_budget_wei,"native_balance_wei":"1000000000000","observed_at_epoch":now(),"genuine_provider_acceptance":false}),
        event_archive: archive.clone(),
    };
    // Rebind this isolated event envelope to its new synthetic original context.
    // This uses only the disposable test database encryption key and fixture seed.
    let old_context = BurnEventContext {
        environment: "staging".into(),
        organization_id: org,
        workflow_id: old_parent,
        source_transfer_id: old_id,
        unsigned_sha256: azums_providers::digest(&need(plan.message())),
    };
    let new_context = BurnEventContext {
        workflow_id: prepared.parent,
        source_transfer_id: prepared.source_id,
        ..old_context.clone()
    };
    let stored: Value = need(serde_json::from_str(&archive));
    let encrypted = need(native::unhex(
        stored["encrypted_hex"].as_str().unwrap_or_default(),
    ));
    let cipher = ring::aead::LessSafeKey::new(need(
        ring::aead::UnboundKey::new(&ring::aead::AES_256_GCM, &state.config.identity_key)
            .map_err(|_| "test key"),
    ));
    let mut body = encrypted[12..].to_vec();
    let nonce: [u8; 12] = need(encrypted[..12].try_into().map_err(|_| "test nonce"));
    let aad = |c: &BurnEventContext| {
        [
            b"AZUMS-CCTP-SOLANA-BURN-EVENT-V1\n".to_vec(),
            need(serde_json::to_vec(c)),
        ]
        .concat()
    };
    let mut plain = need(
        cipher
            .open_in_place(
                ring::aead::Nonce::assume_unique_for_key(nonce),
                ring::aead::Aad::from(aad(&old_context)),
                &mut body,
            )
            .map_err(|_| "test open"),
    )
    .to_vec();
    let mut fresh = [0; 12];
    fresh.copy_from_slice(&Uuid::new_v4().as_bytes()[..12]);
    need(
        cipher
            .seal_in_place_append_tag(
                ring::aead::Nonce::assume_unique_for_key(fresh),
                ring::aead::Aad::from(aad(&new_context)),
                &mut plain,
            )
            .map_err(|_| "test seal"),
    );
    archive = json!({"version":1,"encrypted_hex":native::hex(&[fresh.to_vec(),plain].concat())})
        .to_string();
    let prepared = Prepared {
        event_archive: archive.clone(),
        ..prepared
    };
    // The first fixture's original is still holding source and destination funds.
    assert!(
        admit(state, org, user, "held", "held", &input, &prepared)
            .await
            .is_err()
    );
    close(state, org, user, old_parent, old_id).await;
    for path in [
        "/source_costs/network_fee_lamports",
        "/source_costs/event_account_rent_lamports",
        "/unsigned_sha256",
        "/observed_at_epoch",
    ] {
        let mut changed = prepared.clone();
        *changed
            .source
            .pointer_mut(path)
            .unwrap_or_else(|| panic!("test path")) = match path {
            "/observed_at_epoch" => json!(now() - 61),
            "/unsigned_sha256" => json!("00".repeat(32)),
            _ => json!("10000001"),
        };
        assert!(
            admit(state, org, user, "changed", "changed", &input, &changed)
                .await
                .is_err()
        );
    }
    let mut missing_consent = input.clone();
    missing_consent.destination_fee_risk_acknowledged = false;
    assert!(
        admit(
            state,
            org,
            user,
            "no-consent",
            "no-consent",
            &missing_consent,
            &prepared
        )
        .await
        .is_err()
    );
    let mut broke = prepared.clone();
    broke.destination["native_balance_wei"] = json!("999999999999");
    assert!(
        admit(
            state,
            org,
            user,
            "unfunded-destination",
            "unfunded-destination",
            &input,
            &broke
        )
        .await
        .is_err()
    );
    let sha = crypto::hash(&serde_json::to_string(&input).unwrap_or_default());
    let key = crypto::hash("concurrent-cctp-admission");
    let (one, two) = tokio::join!(
        admit(state, org, user, &key, &sha, &input, &prepared),
        admit(state, org, user, &key, &sha, &input, &prepared)
    );
    assert_eq!(need(one), prepared.parent);
    assert_eq!(need(two), prepared.parent);
    assert!(
        admit(
            state,
            org,
            user,
            &key,
            &crypto::hash("different-intent"),
            &input,
            &prepared
        )
        .await
        .is_err()
    );
    let count: i64 = need(
        db::query_scalar("SELECT count(*) FROM native_cctp_preparations WHERE workflow_id=$1")
            .bind(prepared.parent)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(count, 1);
    let held:(String,String,String)=need(db::query_as("SELECT principal_held::text,source_fee_held::text,destination_fee_held::text FROM native_cctp_reservations WHERE id=$1").bind(prepared.parent).fetch_one(&state.pool).await);
    assert_eq!(
        held,
        ("1000000".into(), "6000000".into(), "1000000000000".into())
    );
    let attempts: (i32, i32) = need(
        db::query_as("SELECT signing_attempts,dispatch_attempts FROM native_transfers WHERE id=$1")
            .bind(prepared.source_id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(attempts, (0, 0));
    for statement in [
        "DELETE FROM native_cctp_preparations WHERE workflow_id=$1",
        "UPDATE native_cctp_preparations SET destination_fee_risk_acknowledged=false WHERE workflow_id=$1",
    ] {
        assert!(
            db::query(statement)
                .bind(prepared.parent)
                .execute(&state.pool)
                .await
                .is_err()
        );
    }
    // Replay returns the same original even after capacity ages or policy changes.
    let mut expired = prepared.clone();
    expired.source["observed_at_epoch"] = json!(now() - 61);
    assert_eq!(
        need(admit(state, org, user, &key, &sha, &input, &expired).await),
        prepared.parent
    );
    close(state, org, user, prepared.parent, prepared.source_id).await;
    let held:(String,String,String)=need(db::query_as("SELECT principal_held::text,source_fee_held::text,destination_fee_held::text FROM native_cctp_reservations WHERE id=$1").bind(prepared.parent).fetch_one(&state.pool).await);
    assert_eq!(held, ("0".into(), "0".into(), "0".into()));
}
