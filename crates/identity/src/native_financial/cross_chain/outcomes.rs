//! A cross-chain payment is one parent with a minimum net destination amount.
//! A successful burn or mint leg alone never becomes a completed payment.
use super::*;
use azums_providers::native_receipts::{Facts, Status};

pub(in crate::native_financial) async fn snapshot(
    state: &IdentityState,
    conn: &mut PgConnection,
    org: Uuid,
    id: Uuid,
) -> Result<(Value, Facts)> {
    let row=db::query("SELECT w.id,w.source_network,s.id AS original_source_id,s.transaction_id AS original_transaction_id,a.archive_document,a.source_document,a.source_document_sha256,s.state AS source_state,d.state AS destination_state,w.source_burned,w.source_failed,w.closed_before_burn,w.completed,c.document AS completion_document,json_build_object('id',w.id,'source_network',w.source_network,'destination_network',w.destination_network,'source_wallet_id',w.source_wallet_id,'destination_wallet_id',w.destination_wallet_id,'amount_raw',w.amount_raw::text,'minimum_net_raw',(w.amount_raw-w.max_protocol_fee_raw)::text,'max_protocol_fee_raw',w.max_protocol_fee_raw::text,'net_amount_raw',c.net_amount_raw::text,'protocol_fee_raw',c.protocol_fee_raw::text,'fee_review',w.fee_budget_exceeded,'source_transaction_id',s.transaction_id,'destination_transaction_id',d.transaction_id,'source_observation',s.finalized_evidence::jsonb->'cctp_observation','destination_observation',d.finalized_evidence::jsonb->'cctp_observation','completion',c.document::jsonb,'created_at',w.created_at,'completed_at',c.completed_at)::text AS public_document FROM native_cctp_reservations w LEFT JOIN native_cctp_completions c ON c.organization_id=w.organization_id AND c.workflow_id=w.id LEFT JOIN native_cctp_source_archives a ON a.organization_id=w.organization_id AND a.workflow_id=w.id LEFT JOIN LATERAL(SELECT t.id,t.transaction_id,t.state,t.finalized_evidence FROM native_transfers t WHERE t.organization_id=w.organization_id AND t.cctp_workflow_id=w.id AND t.kind='cctp_burn' ORDER BY t.created_at DESC,t.id DESC LIMIT 1)s ON true LEFT JOIN LATERAL(SELECT t.transaction_id,t.state,t.finalized_evidence FROM native_transfers t WHERE t.organization_id=w.organization_id AND t.cctp_workflow_id=w.id AND t.kind='cctp_mint' ORDER BY t.created_at DESC,t.id DESC LIMIT 1)d ON true WHERE w.organization_id=$1 AND w.id=$2").bind(org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
    let mut record = decode(&row.try_get::<String, _>("public_document")?)?;
    let completed: bool = row.try_get("completed")?;
    let burned: bool = row.try_get("source_burned")?;
    let source_failed: bool = row.try_get("source_failed")?;
    let closed: bool = row.try_get("closed_before_burn")?;
    let source_state: Option<String> = row.try_get("source_state")?;
    let destination_state: Option<String> = row.try_get("destination_state")?;
    let has_archive = row
        .try_get::<Option<String>, _>("archive_document")?
        .is_some();
    let archive_status = if !has_archive {
        "not_recorded"
    } else if recovered(state, org, &row).is_ok() {
        "ready"
    } else {
        "review"
    };
    let uncertain = |v: &Option<String>| {
        v.as_deref().is_some_and(|v| {
            matches!(
                v,
                "signing" | "signing_unknown" | "dispatching" | "unknown_outcome"
            )
        })
    };
    let status =
        if (burned && archive_status != "ready") || (completed && record["completion"].is_null()) {
            Status::Review
        } else if completed {
            Status::ObservedComplete
        } else if uncertain(&source_state) || uncertain(&destination_state) {
            Status::Uncertain
        } else if source_failed {
            Status::FailedFinalized
        } else if closed {
            Status::Expired
        } else {
            Status::Pending
        };
    let network = record["destination_network"]
        .as_str()
        .ok_or_else(internal)?
        .to_owned();
    let mut digests = Vec::new();
    for name in ["source_observation", "destination_observation"] {
        if !record[name].is_null() {
            digests.push(crypto::hash(&record[name].to_string()));
        }
    }
    let observed = if status == Status::ObservedComplete {
        Some(
            record["net_amount_raw"]
                .as_str()
                .ok_or_else(internal)?
                .to_owned(),
        )
    } else if status == Status::FailedFinalized {
        Some("0".into())
    } else {
        None
    };
    record["state"] = json!(if completed {
        "completed"
    } else if source_failed {
        "source_failed"
    } else if closed {
        "closed_before_burn"
    } else if burned {
        "awaiting_destination"
    } else {
        "awaiting_source"
    });
    record["source_state"] = json!(source_state);
    record["destination_state"] = json!(destination_state);
    record["source_recovery_status"] = json!(archive_status);
    let facts = Facts {
        network: network.clone(),
        asset: "USDC".into(),
        token_identifier: match network.as_str() {
            "base_sepolia" => azums_providers::balances::BASE_USDC,
            "solana_devnet" => azums_providers::balances::SOL_USDC,
            _ => return Err(internal()),
        }
        .into(),
        decimals: 6,
        status,
        expected_raw: Some(
            record["minimum_net_raw"]
                .as_str()
                .ok_or_else(internal)?
                .into(),
        ),
        observed_raw: observed,
        provider_evidence_sha256: digests,
    };
    Ok((record, facts))
}
