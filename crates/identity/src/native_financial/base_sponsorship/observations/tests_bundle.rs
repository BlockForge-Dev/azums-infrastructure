//! Isolated storage projections: one bundle contains this payout and a distinct
//! neighboring transfer. No genuine deposit or provider settlement is asserted.
use super::*;
pub(super) async fn assert_distinct_bundle_usage(state: &IdentityState, org: Uuid, id: Uuid) {
    let (op, _, _) = need(signing::signed(state, org, id).await);
    let user: Uuid = need(
        db::query_scalar(
            "SELECT created_by FROM native_transfers WHERE organization_id=$1 AND id=$2",
        )
        .bind(org)
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    let enrollment = Uuid::new_v4();
    let wallet = Uuid::new_v4();
    let receiving = Uuid::new_v4();
    let mut tx = need(state.pool.begin().await);
    let identity = crypto::hash(&receiving.to_string());
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging',$4,$4,$4,'isolated','https://staging.getazums.com','connected',$5,$6,$7)").bind(enrollment).bind(org).bind(user).bind(&identity).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(&mut *tx).await);
    need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(&op.recipient).execute(&mut *tx).await);
    let proof=json!({"network":"base_sepolia","owner":op.recipient,"address":op.recipient,"token_identifier":azums_providers::balances::BASE_USDC,"decimals":6,"position":100,"genuine_provider_acceptance":false}).to_string();
    need(db::query("INSERT INTO native_receiving_accounts(id,organization_id,wallet_id,environment,network,asset,token_identifier,decimals,address,owner_address,activation_position,proof_document,proof_sha256,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,'staging','base_sepolia','USDC',$4,6,$5,$5,100,$6,$7,$8,$9,$9)").bind(receiving).bind(org).bind(wallet).bind(azums_providers::balances::BASE_USDC).bind(&op.recipient).bind(&proof).bind(crypto::hash(&proof)).bind(user).bind(&identity).execute(&mut *tx).await);
    need(
        db::query("INSERT INTO native_receiving_polling(receiving_id) VALUES($1)")
            .bind(receiving)
            .execute(&mut *tx)
            .await,
    );
    let bundle = format!("0x{}", crypto::hash(&format!("isolated-bundle:{id}")));
    for index in ["1", "3"] {
        need(db::query("INSERT INTO native_deposits(id,organization_id,receiving_id,network,transaction_id,event_index,sender,recipient,token_identifier,amount_raw,decimals,position,block_time,evidence_sha256,evidence_document) VALUES($1,$2,$3,'base_sepolia',$4,$5,$6,$7,$8,$9::numeric,6,101,1,$10,$11)").bind(Uuid::new_v4()).bind(org).bind(receiving).bind(&bundle).bind(index).bind(&op.account).bind(&op.recipient).bind(azums_providers::balances::BASE_USDC).bind(&op.amount_raw).bind(crypto::hash(&proof)).bind(&proof).execute(&mut *tx).await);
    }
    let usage:(i64,i64)=need(db::query_as("SELECT count(*) FILTER(WHERE kind='payout'),count(*) FILTER(WHERE kind='collection') FROM native_completed_operations WHERE organization_id=$1").bind(org).fetch_one(&mut *tx).await);
    assert_eq!(
        usage,
        (1, 1),
        "one original payout and its separate bundle neighbor; no duplicate original collection"
    );
    need(tx.rollback().await);
}
