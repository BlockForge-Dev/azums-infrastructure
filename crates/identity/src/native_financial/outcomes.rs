//! Immutable company-signed as-of evidence, never customer signing authority.
use super::*;
use azums_providers::native_receipts::{
    BusinessAssertion, Document, Facts, Issuer, Signed, Status,
};
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::assert_storage;

pub(super) fn issuer(state: &IdentityState) -> Result<Issuer> {
    let path = native_wallets::private_setting("AZUMS_NATIVE_RECEIPT_ISSUER_FILE").ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "receipt signing is not configured",
    ))?;
    Issuer::load(&state.config.environment, std::path::Path::new(&path)).map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "receipt signing is unavailable",
        )
    })
}
fn token(network: &str, asset: &str) -> Result<String> {
    let selected: assets::SolanaAsset =
        serde_json::from_value(json!(asset)).map_err(|_| bad("unsupported receipt asset"))?;
    assets::token(network, selected)
}
async fn lock(conn: &mut PgConnection, org: Uuid) -> Result<()> {
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_optional(conn)
        .await?
        .ok_or_else(missing)?;
    Ok(())
}
async fn snapshot(
    state: &IdentityState,
    conn: &mut PgConnection,
    org: Uuid,
    kind: &str,
    id: Uuid,
) -> Result<Value> {
    let (record, facts) = match kind {
        "cross_chain" => cross_chain::outcome_snapshot(state, conn, org, id).await?,
        "transfer" => {
            let raw:String=db::query_scalar("SELECT json_build_object('id',id,'kind',kind,'network',network,'asset',asset,'amount_raw',amount_raw::text,'recipient',recipient,'state',state,'transaction_id',native_public_transaction_id(native_transfers),'expires_at',expires_at,'provider_observation',finalized_evidence::json,'network_fee',native_network_fee(organization_id,id))::text FROM native_transfers WHERE organization_id=$1 AND id=$2 AND cctp_workflow_id IS NULL").bind(org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
            let record = decode(&raw)?;
            let network = record["network"].as_str().ok_or_else(internal)?;
            let status = match record["state"].as_str() {
                Some("finalized") => Status::ObservedComplete,
                Some("finalized_failed") => Status::FailedFinalized,
                Some("signing" | "signing_unknown" | "dispatching" | "unknown_outcome") => {
                    Status::Uncertain
                }
                Some("cancelled_unsigned" | "expired_unsigned") => Status::Expired,
                _ => Status::Pending,
            };
            let observed = match status {
                Status::ObservedComplete => Some(
                    record["amount_raw"]
                        .as_str()
                        .ok_or_else(internal)?
                        .to_owned(),
                ),
                Status::FailedFinalized => Some("0".into()),
                _ => None,
            };
            let evidence = record["provider_observation"]["evidence_sha256"]
                .as_str()
                .map(|s| vec![s.to_owned()])
                .unwrap_or_default();
            let facts = Facts {
                network: network.into(),
                asset: record["asset"].as_str().ok_or_else(internal)?.into(),
                token_identifier: token(network, record["asset"].as_str().ok_or_else(internal)?)?,
                decimals: 6,
                status,
                expected_raw: Some(record["amount_raw"].as_str().ok_or_else(internal)?.into()),
                observed_raw: observed,
                provider_evidence_sha256: evidence,
            };
            (record, facts)
        }
        "deposit" => {
            let raw:String=db::query_scalar("SELECT json_build_object('id',d.id,'network',d.network,'asset',r.asset,'amount_raw',d.amount_raw::text,'transaction_id',d.transaction_id,'provider_observation',d.evidence_document::json,'monitoring_status',p.last_result,'wallet_control_state',e.state)::text FROM native_deposits d JOIN native_receiving_polling p ON p.receiving_id=d.receiving_id JOIN native_receiving_accounts r ON r.organization_id=d.organization_id AND r.id=d.receiving_id JOIN native_wallet_accounts a ON a.organization_id=r.organization_id AND a.id=r.wallet_id JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE d.organization_id=$1 AND d.id=$2").bind(org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
            let record = decode(&raw)?;
            let network = record["network"].as_str().ok_or_else(internal)?;
            let held = record["monitoring_status"] == "evidence_conflict"
                || record["wallet_control_state"] != "connected";
            let facts = Facts {
                network: network.into(),
                asset: record["asset"].as_str().ok_or_else(internal)?.into(),
                token_identifier: token(network, record["asset"].as_str().ok_or_else(internal)?)?,
                decimals: 6,
                status: if held {
                    Status::Review
                } else {
                    Status::ObservedDeposit
                },
                expected_raw: None,
                observed_raw: if held {
                    None
                } else {
                    Some(record["amount_raw"].as_str().ok_or_else(internal)?.into())
                },
                provider_evidence_sha256: vec![
                    record["provider_observation"]["evidence_sha256"]
                        .as_str()
                        .ok_or_else(internal)?
                        .into(),
                ],
            };
            (record, facts)
        }
        "checkout" => {
            // No public bearer token, sealed customer request or credentials leave SQL.
            let raw:String=db::query_scalar("SELECT json_build_object('id',o.id,'network',r.network,'asset',r.asset,'amount_raw',o.amount_raw::text,'receiving_address',r.address,'created_epoch',floor(extract(epoch FROM o.created_at))::bigint,'expires_epoch',floor(extract(epoch FROM o.expires_at))::bigint,'monitoring_status',p.last_result,'wallet_control_state',e.state)::text FROM native_payment_orders o JOIN native_receiving_accounts r ON r.organization_id=o.organization_id AND r.id=o.receiving_id JOIN native_receiving_polling p ON p.receiving_id=r.id JOIN native_wallet_accounts a ON a.organization_id=r.organization_id AND a.id=r.wallet_id JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE o.organization_id=$1 AND o.id=$2").bind(org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
            let mut record = decode(&raw)?;
            let rows:Vec<String>=db::query_scalar("SELECT d.evidence_document FROM native_deposits d JOIN native_payment_orders o ON o.organization_id=d.organization_id AND o.receiving_id=d.receiving_id WHERE o.organization_id=$1 AND o.id=$2 ORDER BY d.observed_at,d.id LIMIT 1001").bind(org).bind(id).fetch_all(&mut *conn).await?;
            if rows.len() > 1000 {
                return Err(Error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "complete checkout evidence requires review",
                ));
            }
            let deposits = rows.iter().map(|v| decode(v)).collect::<Result<Vec<_>>>()?;
            let expected = record["amount_raw"]
                .as_str()
                .ok_or_else(internal)?
                .to_owned();
            let mut on = "0".to_owned();
            let mut late = "0".to_owned();
            let mut held = record["monitoring_status"] == "evidence_conflict"
                || record["wallet_control_state"] != "connected";
            let created = record["created_epoch"].as_u64().ok_or_else(internal)?;
            let expiry = record["expires_epoch"].as_u64().ok_or_else(internal)?;
            for d in &deposits {
                let at = d["block_time"].as_u64().ok_or_else(internal)?;
                let amount = d["amount_raw"].as_str().ok_or_else(internal)?;
                if at <= created {
                    held = true;
                } else if at <= expiry {
                    on = super::super::checkout_model::add(&on, amount).map_err(bad)?;
                } else {
                    late = super::super::checkout_model::add(&late, amount).map_err(bad)?;
                }
            }
            let summary =
                super::super::checkout_model::classify(super::super::checkout_model::Facts {
                    expected: &expected,
                    finalized: &on,
                    pending: "0",
                    late: &late,
                    wrong_asset: 0,
                    conflicts: 0,
                    source_holds: u64::from(held),
                    expired: now() > expiry,
                })
                .map_err(bad)?;
            let status = match summary.state {
                "paid_fixture" | "overpaid_fixture" => Status::ObservedComplete,
                "partially_paid_fixture" => Status::ObservedPartial,
                "late_payment_fixture" => Status::Late,
                "review_fixture" => Status::Review,
                "expired_fixture" => Status::Expired,
                _ => Status::Pending,
            };
            let network = record["network"].as_str().ok_or_else(internal)?;
            let facts = Facts {
                network: network.into(),
                asset: record["asset"].as_str().ok_or_else(internal)?.into(),
                token_identifier: token(network, record["asset"].as_str().ok_or_else(internal)?)?,
                decimals: 6,
                status,
                expected_raw: Some(expected),
                observed_raw: if held { None } else { Some(on) },
                provider_evidence_sha256: deposits
                    .iter()
                    .map(|d| {
                        d["evidence_sha256"]
                            .as_str()
                            .map(str::to_owned)
                            .ok_or_else(internal)
                    })
                    .collect::<Result<Vec<_>>>()?,
            };
            record["state"] = json!(summary.state.trim_end_matches("_fixture"));
            record["late_observed_raw"] = json!(late);
            record["deposits"] = json!(deposits);
            (record, facts)
        }
        _ => return Err(missing()),
    };
    let rows:Vec<String>=db::query_scalar("SELECT document FROM native_business_assertions WHERE organization_id=$1 AND source_kind=$2 AND source_id=$3 ORDER BY ordinal LIMIT 101").bind(org).bind(kind).bind(id).fetch_all(&mut *conn).await?;
    if rows.len() > 100 {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "complete assertion history requires review",
        ));
    }
    let assertions = rows.iter().map(|s| decode(s)).collect::<Result<Vec<_>>>()?;
    let hash = crypto::hash(&json!({"record":record,"assertions":assertions}).to_string());
    Ok(
        json!({"source_kind":kind,"source_id":id,"source_sha256":hash,"record":record,"facts":facts,"assertions":assertions}),
    )
}
pub(super) async fn preview(
    state: &IdentityState,
    org: Uuid,
    kind: &str,
    id: Uuid,
) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    lock(&mut tx, org).await?;
    let value = snapshot(state, &mut tx, org, kind, id).await?;
    tx.commit().await?;
    Ok(
        json!({"organization_id":org,"environment":"staging","source":value,"real_money_enabled":false}),
    )
}
pub(super) async fn list(state: &IdentityState, org: Uuid) -> Result<Value> {
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'source_kind',source_kind,'source_id',source_id,'source_sha256',source_sha256,'issuer_key_id',issuer_key_id,'document_sha256',document_sha256,'created_at',created_at)::text FROM native_outcome_receipts WHERE organization_id=$1 ORDER BY created_at DESC,id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    let issuer = issuer(state).ok();
    Ok(
        json!({"organization_id":org,"environment":"staging","receipts":rows.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"issuer_public_key":issuer.as_ref().map(Issuer::public_key),"signing_configured":issuer.is_some(),"limit":100,"independent_finality_certified":false,"business_assertions_independently_verified":false,"real_money_enabled":false}),
    )
}
pub(super) async fn receipt(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let raw:String=db::query_scalar("SELECT document FROM native_outcome_receipts WHERE organization_id=$1 AND id=$2 AND environment=$3").bind(org).bind(id).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    Ok(json!({"organization_id":org,"receipt":decode(&raw)?,"real_money_enabled":false}))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Issue {
    expected_source_sha256: String,
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn issue(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    kind: &str,
    id: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    // Replays read the persisted result even if the current issuer key is unavailable.
    issue_with(state, org, user, kind, id, h, body, request, None).await
}
#[allow(clippy::too_many_arguments)]
async fn issue_with(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    kind: &str,
    id: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
    test_issuer: Option<&Issuer>,
) -> Result<Value> {
    let input: Issue = parse(body)?;
    let key = key(h)?;
    let hash = crypto::hash(
        &json!({"kind":kind,"id":id,"expected_source_sha256":input.expected_source_sha256})
            .to_string(),
    );
    let mut tx = state.pool.begin().await?;
    lock(&mut tx, org).await?;
    if let Some((original,sha))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_outcome_receipts WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&key).fetch_optional(&mut *tx).await?{if sha!=hash{return Err(conflict("original receipt intent differs"));}tx.commit().await?;return receipt(state,org,original).await;}
    let snapshot = snapshot(state, &mut tx, org, kind, id).await?;
    if snapshot["source_sha256"] != input.expected_source_sha256 {
        return Err(conflict("evidence changed; review the current outcome"));
    }
    let configured;
    let signer = if let Some(v) = test_issuer {
        v
    } else {
        configured = issuer(state)?;
        &configured
    };
    let existing:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_outcome_receipts WHERE organization_id=$1 AND source_kind=$2 AND source_id=$3 AND source_sha256=$4 AND issuer_key_id=$5)").bind(org).bind(kind).bind(id).bind(&input.expected_source_sha256).bind(signer.key_id()).fetch_one(&mut *tx).await?;
    if existing {
        return Err(conflict(
            "this signed snapshot already exists; retain its original request",
        ));
    }
    let receipt_id = Uuid::new_v4();
    let document = Document {
        protocol: "azums.native-outcome.v1".into(),
        receipt_id,
        organization_id: org,
        environment: state.config.environment.clone(),
        source_kind: kind.into(),
        source_id: id,
        issued_at_epoch: now(),
        issuer_key_id: signer.key_id(),
        source_sha256: input.expected_source_sha256,
        source_record: snapshot["record"].clone(),
        facts: serde_json::from_value(snapshot["facts"].clone()).map_err(|_| internal())?,
        business_assertions: serde_json::from_value(snapshot["assertions"].clone())
            .map_err(|_| internal())?,
        as_of_snapshot: true,
        independent_finality_certified: false,
        customer_ledger_credit_verified: false,
        business_fulfillment_verified: false,
        financial_credit_created: false,
    };
    let signed: Signed = signer.issue(document).map_err(bad)?;
    let raw = serde_json::to_string(&signed).map_err(|_| internal())?;
    db::query("INSERT INTO native_outcome_receipts(id,organization_id,environment,source_kind,source_id,source_sha256,created_by,idempotency_hash,request_sha256,issuer_key_id,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)").bind(receipt_id).bind(org).bind(&state.config.environment).bind(kind).bind(id).bind(&signed.document.source_sha256).bind(user).bind(key).bind(hash).bind(signer.key_id()).bind(&raw).bind(crypto::hash(&raw)).execute(&mut *tx).await?;
    audit(&mut tx,Some(org),user,"outcomes.native_receipt_issued",receipt_id,request,json!({"source_kind":kind,"source_id":id,"source_sha256":signed.document.source_sha256,"independent_finality_certified":false})).await?;
    tx.commit().await?;
    receipt(state, org, receipt_id).await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assert {
    expected_source_sha256: String,
    kind: String,
    reference: String,
    statement: String,
    supersedes: Option<Uuid>,
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn assertion(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    kind: &str,
    id: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Assert = parse(body.clone())?;
    let key = key(h)?;
    let hash = crypto::hash(&json!({"source_kind":kind,"source_id":id,"body":body}).to_string());
    if !matches!(
        input.kind.as_str(),
        "customer_ledger_credit" | "business_fulfillment"
    ) {
        return Err(bad("choose an attributed business assertion"));
    }
    let reference = text(&input.reference, 160)?;
    let statement = text(&input.statement, 2000)?;
    if reference.len() > 160 || statement.len() > 2000 {
        return Err(bad("business assertion exceeds its UTF-8 size bound"));
    }
    let mut tx = state.pool.begin().await?;
    lock(&mut tx, org).await?;
    if let Some(sha)=db::query_scalar::<_,String>("SELECT request_sha256 FROM native_business_assertions WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&key).fetch_optional(&mut *tx).await?{if sha!=hash{return Err(conflict("original assertion intent differs"));}tx.commit().await?;return preview(state,org,kind,id).await;}
    let source = snapshot(state, &mut tx, org, kind, id).await?;
    if source["source_sha256"] != input.expected_source_sha256 {
        return Err(conflict("evidence changed; review the current outcome"));
    }
    if source["assertions"]
        .as_array()
        .is_none_or(|v| v.len() >= 100)
    {
        return Err(bad("assertion history requires review"));
    }
    if let Some(previous) = input.supersedes {
        let valid:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_business_assertions a WHERE a.organization_id=$1 AND a.id=$2 AND a.source_kind=$3 AND a.source_id=$4 AND a.kind=$5 AND NOT EXISTS(SELECT 1 FROM native_business_assertions b WHERE b.supersedes=a.id))").bind(org).bind(previous).bind(kind).bind(id).bind(&input.kind).fetch_one(&mut *tx).await?;
        if !valid {
            return Err(conflict(
                "correction must name the current assertion of this source",
            ));
        }
    }
    let assertion = BusinessAssertion {
        id: Uuid::new_v4(),
        actor_id: user,
        kind: input.kind.clone(),
        reference,
        statement,
        recorded_at_epoch: now(),
        supersedes: input.supersedes,
    };
    let raw = serde_json::to_string(&assertion).map_err(|_| internal())?;
    db::query("INSERT INTO native_business_assertions(id,organization_id,source_kind,source_id,created_by,idempotency_hash,request_sha256,kind,document,document_sha256,supersedes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(assertion.id).bind(org).bind(kind).bind(id).bind(user).bind(key).bind(hash).bind(input.kind).bind(&raw).bind(crypto::hash(&raw)).bind(input.supersedes).execute(&mut *tx).await?;
    audit(&mut tx,Some(org),user,"outcomes.business_assertion_recorded",assertion.id,request,json!({"source_kind":kind,"source_id":id,"independently_verified":false,"supersedes":input.supersedes})).await?;
    tx.commit().await?;
    preview(state, org, kind, id).await
}
