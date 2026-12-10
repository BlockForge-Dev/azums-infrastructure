//! Read the canonical economic journal. No simulated cross-chain operations.
use super::*;
use azums_providers::native::cctp::{SourceArchive, SourceArchiveContext};
mod actions;
mod admission;
mod attestation;
mod dispatch;
mod mint;
#[cfg(test)]
pub(super) use dispatch::tests::assert_source_dispatch;
mod observations;
mod outcomes;
mod signing;
pub(super) use actions::{cancel, destination_id, source_id};
pub(super) use admission::create;
#[cfg(test)]
pub(super) use admission::tests::assert_admission;
#[cfg(test)]
pub(super) use attestation::tests::assert_attestations;
pub(super) use attestation::{
    poll as poll_attestation, retry as retry_attestation, tick as attestation_tick,
};
pub(super) use dispatch::{
    check_source as check_source_dispatch, enabled as execution_enabled,
    prepare_source as prepare_source_dispatch,
};
#[cfg(test)]
pub(super) use mint::tests::assert_mint_admission;

pub(super) use mint::{
    check_destination as check_mint_dispatch, create as create_mint,
    prepare_destination as prepare_mint_dispatch, request_admission,
};
pub(super) use observations::reconcile_original;
#[cfg(test)]
pub(super) use observations::tests::assert_source_atomicity;
pub(super) use outcomes::snapshot as outcome_snapshot;
pub(super) use signing::{complete_event, has_customer, retain_customer};

fn recovered(state: &IdentityState, org: Uuid, row: &db::postgres::PgRow) -> Result<()> {
    recovered_source(state, org, row).map(|_| ())
}
fn recovered_source(
    state: &IdentityState,
    org: Uuid,
    row: &db::postgres::PgRow,
) -> Result<azums_providers::native::cctp::RecoveredSource> {
    let context = SourceArchiveContext {
        environment: state.config.environment.clone(),
        organization_id: org,
        workflow_id: row.try_get("id")?,
        source_transfer_id: row.try_get("original_source_id")?,
        source_network: serde_json::from_value(json!(row.try_get::<String, _>("source_network")?))
            .map_err(|_| internal())?,
        source_transaction_id: row.try_get("original_transaction_id")?,
    };
    let archive: SourceArchive =
        serde_json::from_str(&row.try_get::<String, _>("archive_document")?)
            .map_err(|_| internal())?;
    let proof = archive
        .open(&state.config.identity_key, &context)
        .map_err(|_| conflict("source recovery evidence requires review"))?;
    let original: String = row.try_get("source_document")?;
    if proof.original().document() != decode(&original)?
        || proof.metadata()["source_document_sha256"]
            != row.try_get::<String, _>("source_document_sha256")?
    {
        return Err(conflict(
            "source recovery evidence differs from its original",
        ));
    }
    Ok(proof)
}

pub(super) async fn list(state: &IdentityState, org: Uuid, id: Option<Uuid>) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    // Both the aggregate and bounded rows use the same authoritative snapshot.
    db::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let rows=db::query("SELECT w.id,w.source_network,s.id AS original_source_id,s.transaction_id AS original_transaction_id,a.archive_document,a.source_document,a.source_document_sha256,json_build_object('id',w.id,'merchant_reference',w.merchant_reference,'source_wallet_id',w.source_wallet_id,'destination_wallet_id',w.destination_wallet_id,'source_network',w.source_network,'destination_network',w.destination_network,'asset','USDC','decimals',6,'amount_raw',w.amount_raw::text,'net_amount_raw',c.net_amount_raw::text,'protocol_fee_raw',c.protocol_fee_raw::text,'max_protocol_fee_raw',w.max_protocol_fee_raw::text,'source_fee_held_raw',w.source_fee_held::text,'destination_fee_held_raw',w.destination_fee_held::text,'fee_review',w.fee_budget_exceeded,'source_transfer_id',s.id,'destination_transfer_id',d.id,'source_transaction_id',s.transaction_id,'destination_transaction_id',d.transaction_id,'stage',CASE WHEN w.completed THEN 'completed' WHEN w.closed_before_burn THEN 'closed_before_burn' WHEN w.source_failed THEN 'source_failed' WHEN d.state='finalized_failed' THEN 'destination_failed' WHEN d.state='signing_unknown' THEN 'destination_signing_unknown' WHEN d.state IN ('dispatching','unknown_outcome') THEN 'destination_unknown' WHEN d.state='signed' THEN 'destination_signed' WHEN d.state IN ('awaiting_signature','signing') THEN 'awaiting_destination_signature' WHEN w.source_burned AND am.workflow_id IS NOT NULL THEN 'awaiting_destination' WHEN w.source_burned AND ap.state='review' THEN 'attestation_review' WHEN w.source_burned THEN 'awaiting_attestation' WHEN s.state='signing_unknown' THEN 'source_signing_unknown' WHEN s.state IN ('dispatching','unknown_outcome') THEN 'source_unknown' WHEN s.state='signed' THEN 'source_signed' WHEN s.state IN ('awaiting_signature','signing') THEN 'awaiting_source_signature' ELSE 'awaiting_source' END,'attestation_status',CASE WHEN am.workflow_id IS NOT NULL THEN 'verified' WHEN ap.state='review' THEN 'review' WHEN w.source_burned AND NOT w.completed THEN 'pending' ELSE 'not_recorded' END,'attestation_attempts',COALESCE(ap.attempts,0),'attested_net_amount_raw',am.net_amount_raw::text,'attested_protocol_fee_raw',am.protocol_fee_raw::text,'created_at',w.created_at,'completed_at',c.completed_at)::text AS public_document FROM native_cctp_reservations w LEFT JOIN native_cctp_completions c ON c.organization_id=w.organization_id AND c.workflow_id=w.id LEFT JOIN native_cctp_attestation_messages am ON am.organization_id=w.organization_id AND am.workflow_id=w.id LEFT JOIN native_cctp_attestation_polling ap ON ap.organization_id=w.organization_id AND ap.workflow_id=w.id LEFT JOIN native_cctp_source_archives a ON a.organization_id=w.organization_id AND a.workflow_id=w.id LEFT JOIN LATERAL(SELECT t.id,t.transaction_id,t.state FROM native_transfers t WHERE t.organization_id=w.organization_id AND t.cctp_workflow_id=w.id AND t.kind='cctp_burn' ORDER BY t.created_at DESC,t.id DESC LIMIT 1)s ON true LEFT JOIN LATERAL(SELECT t.id,t.transaction_id,t.state FROM native_transfers t WHERE t.organization_id=w.organization_id AND t.cctp_workflow_id=w.id AND t.kind='cctp_mint' ORDER BY t.created_at DESC,t.id DESC LIMIT 1)d ON true WHERE w.organization_id=$1 AND ($2::uuid IS NULL OR w.id=$2) ORDER BY w.created_at DESC,w.id DESC LIMIT 100").bind(org).bind(id).fetch_all(&mut *tx).await?;
    if id.is_some() && rows.is_empty() {
        return Err(missing());
    }
    let mut workflows = Vec::new();
    for row in rows {
        let mut document = decode(&row.try_get::<String, _>("public_document")?)?;
        let status = if row
            .try_get::<Option<String>, _>("archive_document")?
            .is_none()
        {
            "not_recorded"
        } else if recovered(state, org, &row).is_ok() {
            "ready"
        } else {
            "review"
        };
        document["source_recovery_status"] = json!(status);
        workflows.push(document);
    }
    let summary:String=db::query_scalar("SELECT json_build_object('completed_net_raw',COALESCE((SELECT sum(net_amount_raw) FROM native_cctp_completions WHERE organization_id=$1),0)::text,'in_transit',count(*) FILTER(WHERE source_burned AND NOT completed),'needs_review',count(*) FILTER(WHERE fee_budget_exceeded OR EXISTS(SELECT 1 FROM native_transfers t WHERE t.organization_id=w.organization_id AND t.cctp_workflow_id=w.id AND t.state IN ('signing_unknown','unknown_outcome')) OR EXISTS(SELECT 1 FROM native_cctp_attestation_polling ap WHERE ap.organization_id=w.organization_id AND ap.workflow_id=w.id AND ap.state='review')),'total_count',count(*))::text FROM native_cctp_reservations w WHERE organization_id=$1").bind(org).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"workflows":workflows,"summary":decode(&summary)?,"limit":100,"creation_available":true,"execution_available":execution_enabled(),"real_money_enabled":false}),
    )
}
