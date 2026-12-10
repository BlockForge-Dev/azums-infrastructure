//! Synthetic original Base signatures and DTOs in the disposable local journal.
//! No Circle/provider proof is fabricated at a public API boundary.
use super::*;
use azums_providers::native::cctp::BaseCctpFees;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated destination admission: {e:?}"))
}
fn signature(plan: &transfers::Plan, key: &secp256k1::SecretKey) -> transfers::Signature {
    let digest = native::keccak(&need(plan.unsigned()));
    let signed = secp256k1::Secp256k1::signing_only()
        .sign_ecdsa_recoverable(secp256k1::Message::from_digest(digest), key);
    let (recovery, bytes) = signed.serialize_compact();
    transfers::Signature {
        r: native::hex(&bytes[..32]),
        s: native::hex(&bytes[32..]),
        v: format!("{:02x}", i32::from(recovery)),
        fee_payer_signature: None,
        event_account_signature: None,
    }
}
pub(in crate::native_financial) async fn assert_mint_admission(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    id: Uuid,
    key: &secp256k1::SecretKey,
) {
    let row = need(parent(state, org, id).await);
    let owner: String = need(row.try_get("destination_address"));
    let message: String = need(row.try_get("message_hex"));
    let attestation:String=need(db::query_scalar("SELECT attestation_hex FROM native_cctp_attestations WHERE organization_id=$1 AND workflow_id=$2 ORDER BY recorded_at DESC,id DESC LIMIT 1").bind(org).bind(id).fetch_one(&state.pool).await);
    let plan = transfers::Plan::CctpBaseCall(RetainedBaseCall::Mint {
        sender: owner.clone(),
        fees: BaseCctpFees {
            nonce: 0,
            gas_price_wei: "1".into(),
            gas_limit: 500000,
        },
        message_hex: message,
        attestation_hex: attestation,
    });
    let unsigned = need(plan.unsigned());
    let mut document = need(plan.description());
    document["fee_quote"] = json!({"unsigned_sha256":azums_providers::digest(&unsigned),"block_number":100,"block_hash":format!("0x{}","22".repeat(32)),"quoted_at_epoch":now(),"execution_raw":"500000","l1_estimate_raw":"100","operator_estimate_raw":"20","total_estimate_raw":"500120","oracle_code_sha256":"33".repeat(32),"estimate_only":true,"onchain_total_cap_enforced":false});
    document["observed_at_epoch"] = json!(now());
    document["genuine_provider_acceptance"] = json!(false);
    let prepared = Prepared {
        id: Uuid::new_v4(),
        plan,
        wallet: json!({"network":"base_sepolia","address":owner,"child":Uuid::new_v4(),"credential_id":"isolated-destination-customer"}),
        document,
        balances: json!({"assets":[{"symbol":"USDC","decimals":6,"raw":"0"},{"symbol":"ETH","decimals":18,"raw":"1000000000000"}]}),
    };
    let token = crypto::hash("original-mint-request");
    let sha = crypto::hash(&id.to_string());
    let mut stale = prepared.clone();
    stale.document["observed_at_epoch"] = json!(now() - 61);
    assert!(
        admit(state, org, user, id, &token, &sha, &stale)
            .await
            .is_err()
    );
    let mut broke = prepared.clone();
    broke.balances["assets"][1]["raw"] = json!("999999999999");
    assert!(
        admit(state, org, user, id, &token, &sha, &broke)
            .await
            .is_err()
    );
    let mut expensive = prepared.clone();
    expensive.document["fee_quote"]["l1_estimate_raw"] = json!("1000000000000");
    expensive.document["fee_quote"]["total_estimate_raw"] = json!("1000000500020");
    assert!(
        admit(state, org, user, id, &token, &sha, &expensive)
            .await
            .is_err()
    );
    // Incoming mint succeeds with zero pre-existing USDC; only ETH is spent.
    let (one, two) = tokio::join!(
        admit(state, org, user, id, &token, &sha, &prepared),
        admit(state, org, user, id, &token, &sha, &prepared)
    );
    need(one);
    need(two);
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_cctp_mint_preparations WHERE organization_id=$1 AND workflow_id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    let before = need(list(state, org, Some(id)).await);
    assert_eq!(
        before["workflows"][0]["stage"],
        "awaiting_destination_signature"
    );
    assert_eq!(before["workflows"][0]["attested_net_amount_raw"], "999990");
    assert_eq!(before["workflows"][0]["net_amount_raw"], Value::Null);
    let request = need(transfers::signing_request(state, org, prepared.id).await);
    assert_eq!(request["intent"]["amount_raw"], "999990");
    assert_eq!(request["intent"]["gross_amount_raw"], "1000000");
    assert_eq!(request["intent"]["native_value_raw"], "0");
    let original_body = need(request["original_body"].as_str().ok_or("frozen body"));
    let original_request: Value = need(serde_json::from_str(original_body));
    assert_eq!(
        original_request["parameters"]["payload"],
        native::hex(&unsigned)
    );
    let public_signature = signature(&prepared.plan, key);
    let accepted =
        need(transfers::accept_signature(state, org, prepared.id, public_signature.clone()).await);
    assert_eq!(accepted["workflows"][0]["stage"], "destination_signed");
    let cipher: Vec<u8> = need(
        db::query_scalar("SELECT signature_cipher FROM native_transfers WHERE id=$1")
            .bind(prepared.id)
            .fetch_one(&state.pool)
            .await,
    );
    let (a, b) = tokio::join!(
        transfers::accept_signature(state, org, prepared.id, public_signature.clone()),
        transfers::accept_signature(state, org, prepared.id, public_signature)
    );
    need(a);
    need(b);
    let retained: Vec<u8> = need(
        db::query_scalar("SELECT signature_cipher FROM native_transfers WHERE id=$1")
            .bind(prepared.id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(cipher, retained);
    let (_, signed, _) = need(transfers::signed_plan(state, org, prepared.id).await);
    assert!(signed.id().starts_with("0x"));
    let mut tx = need(state.pool.begin().await);
    need(request_admission(&mut tx, state, org, prepared.id).await);
    need(tx.rollback().await);
    assert!(
        transfers::cancel_unsigned(state, org, prepared.id)
            .await
            .is_err()
    );
    let daily:String=need(db::query_scalar("SELECT sum(amount_raw)::text FROM native_daily_principal_admissions WHERE organization_id=$1").bind(org).fetch_one(&state.pool).await);
    assert_eq!(daily, "1000000");
    let attempts: (i32, i32) = need(
        db::query_as("SELECT signing_attempts,dispatch_attempts FROM native_transfers WHERE id=$1")
            .bind(prepared.id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(attempts, (0, 0)); // external customer signature, no provider signing request
    assert!(
        admit(
            state,
            org,
            user,
            id,
            &token,
            &crypto::hash("changed"),
            &prepared
        )
        .await
        .is_err()
    );
    // Original replay does not renew quote, signature or request after its age changes.
    need(admit(state, org, user, id, &token, &sha, &stale).await);
    for statement in [
        "DELETE FROM native_cctp_mint_preparations WHERE transfer_id=$1",
        "UPDATE native_cctp_mint_preparations SET complete_fee_estimate_raw=complete_fee_estimate_raw+1 WHERE transfer_id=$1",
    ] {
        assert!(
            db::query(statement)
                .bind(prepared.id)
                .execute(&state.pool)
                .await
                .is_err()
        );
    }
    if let Ok(path) = std::env::var("AZUMS_TEST_NATIVE_CCTP_MINT_EVIDENCE") {
        need(std::fs::write(
            path,
            need(serde_json::to_vec_pretty(
                &json!({"parent":before,"request":request,"signed":accepted,"genuine_provider_acceptance":false,"provider_requests":0}),
            )),
        ));
    }
    super::dispatch::tests::assert_destination_dispatch(state, org, id, &prepared).await;
    super::super::observations::tests::assert_mint_atomicity(state, org, prepared.id).await;
}
