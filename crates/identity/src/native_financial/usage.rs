//! Genuine source reconciliation and proposed variable invoices. Never collects money.
use super::*;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::assert_storage;

async fn measure(conn: &mut PgConnection, org: Uuid) -> Result<Value> {
    let period: String =
        db::query_scalar("SELECT to_char(clock_timestamp() AT TIME ZONE 'UTC','YYYY-MM')")
            .fetch_one(&mut *conn)
            .await?;
    let rows:Vec<String>=db::query_scalar("WITH period AS(SELECT to_date($2||'-01','YYYY-MM-DD')::timestamp AT TIME ZONE 'UTC' AS start) SELECT json_build_object('kind',kind,'source_id',source_id,'wallet_id',wallet_id,'network',network)::text FROM native_completed_operations,period WHERE organization_id=$1 AND completed_at>=period.start AND completed_at<period.start+interval '1 month' ORDER BY kind,source_id LIMIT 100001").bind(org).bind(&period).fetch_all(&mut *conn).await?;
    if rows.len() > 100000 {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "usage requires a complete reconciliation export",
        ));
    }
    let sources = rows.iter().map(|s| decode(s)).collect::<Result<Vec<_>>>()?;
    let active:i64=db::query_scalar("WITH period AS(SELECT to_date($2||'-01','YYYY-MM-DD')::timestamp AT TIME ZONE 'UTC' AS start),active AS(SELECT r.wallet_id FROM native_deposits d JOIN native_receiving_accounts r ON r.id=d.receiving_id AND r.organization_id=d.organization_id,period WHERE d.organization_id=$1 AND d.observed_at>=period.start AND d.observed_at<period.start+interval '1 month' UNION SELECT t.wallet_id FROM native_transfers t JOIN native_usage_events u ON u.organization_id=t.organization_id AND u.source_id=t.id AND u.source_kind='transfer',period WHERE t.organization_id=$1 AND t.cctp_workflow_id IS NULL AND t.state='finalized' AND u.recorded_at>=period.start AND u.recorded_at<period.start+interval '1 month' UNION SELECT a.id FROM native_transfers t JOIN native_usage_events u ON u.organization_id=t.organization_id AND u.source_id=t.id AND u.source_kind='transfer' JOIN native_wallet_accounts a ON a.organization_id=t.organization_id AND a.network=t.network AND CASE WHEN a.network='base_sepolia' THEN lower(a.address)=lower(t.recipient) ELSE a.address=t.recipient END,period WHERE t.organization_id=$1 AND t.cctp_workflow_id IS NULL AND t.state='finalized' AND u.recorded_at>=period.start AND u.recorded_at<period.start+interval '1 month' UNION SELECT w.source_wallet_id FROM native_cctp_completions c JOIN native_cctp_workflows w ON w.organization_id=c.organization_id AND w.id=c.workflow_id,period WHERE c.organization_id=$1 AND c.completed_at>=period.start AND c.completed_at<period.start+interval '1 month' UNION SELECT w.destination_wallet_id FROM native_cctp_completions c JOIN native_cctp_workflows w ON w.organization_id=c.organization_id AND w.id=c.workflow_id,period WHERE c.organization_id=$1 AND c.completed_at>=period.start AND c.completed_at<period.start+interval '1 month') SELECT count(DISTINCT a.enrollment_id) FROM active x JOIN native_wallet_accounts a ON a.organization_id=$1 AND a.id=x.wallet_id").bind(org).bind(&period).fetch_one(&mut *conn).await?;
    let seats: i64 = db::query_scalar(
        "SELECT count(*) FROM iam_memberships WHERE organization_id=$1 AND active",
    )
    .bind(org)
    .fetch_one(&mut *conn)
    .await?;
    let canonical = json!({"organization_id":org,"period":period,"basis":"native_completed_operations_v2","sources":sources,"active_wallets":active,"team_seats":seats});
    let cross_chain = sources
        .iter()
        .filter(|v| v["kind"] == "cross_chain")
        .count();
    let digest = crypto::hash(&canonical.to_string());
    Ok(
        json!({"period":period,"completed_operations":sources.len(),"cross_chain_workflows":cross_chain,"active_wallets":active,"team_seats":seats,"usage_sha256":digest,"sources":sources}),
    )
}
fn quotes(measured: &Value) -> Result<Value> {
    let catalog = super::super::pricing::catalog().map_err(|_| internal())?;
    let ops = measured["completed_operations"]
        .as_u64()
        .ok_or_else(internal)?;
    let wallets = measured["active_wallets"].as_u64().ok_or_else(internal)?;
    let cross_chain = measured
        .get("cross_chain_workflows")
        .map(|v| v.as_u64().ok_or_else(internal))
        .transpose()?
        .unwrap_or(0);
    if cross_chain > ops {
        return Err(bad(
            "cross-chain usage cannot exceed completed parent operations",
        ));
    }
    let mut values = Vec::new();
    for p in catalog
        .plans
        .iter()
        .filter(|p| matches!(p.id.as_str(), "launch" | "growth" | "scale"))
    {
        let amount =
            super::super::pricing::estimated_additional_minor(p, ops, wallets, cross_chain)
                .map_err(bad)?;
        let cctp_minor = p.cctp_surcharge_minor.as_deref().ok_or_else(internal)?;
        let cctp_total = cctp_minor
            .parse::<u64>()
            .map_err(|_| internal())?
            .checked_mul(cross_chain)
            .ok_or_else(|| bad("cross-chain usage charge overflow"))?;
        values.push(json!({"plan_id":p.id,"name":p.name,"included_operations":p.monthly_completed_operations,"included_wallets":p.monthly_active_wallets,"operation_overage_minor":p.operation_overage_minor,"wallet_overage_minor":p.active_wallet_overage_minor,"additional_operations":ops.saturating_sub(p.monthly_completed_operations.ok_or_else(internal)?),"additional_wallets":wallets.saturating_sub(p.monthly_active_wallets.ok_or_else(internal)?),"cctp_workflows":cross_chain,"cctp_surcharge_minor":cctp_minor,"cctp_total_minor":cctp_total.to_string(),"total_minor":amount.to_string(),"currency":"USD","decimals":2,"pricing_version":catalog.version}));
    }
    Ok(json!(values))
}
pub(super) async fn read(state: &IdentityState, org: Uuid) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let measured = measure(&mut tx, org).await?;
    let estimates = quotes(&measured)?;
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'period',period,'plan_id',plan_id,'usage_sha256',usage_sha256,'document_sha256',document_sha256,'document',document::jsonb #- '{usage,sources}','document_complete',false,'created_at',created_at)::text FROM commercial_native_usage_invoices WHERE organization_id=$1 ORDER BY created_at DESC,id DESC LIMIT 100").bind(org).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    response(
        org,
        measured,
        estimates,
        rows.iter().map(|v| decode(v)).collect::<Result<Vec<_>>>()?,
        None,
    )
}
fn response(
    org: Uuid,
    mut measured: Value,
    estimates: Value,
    invoices: Vec<Value>,
    original: Option<Uuid>,
) -> Result<Value> {
    measured
        .as_object_mut()
        .ok_or_else(internal)?
        .remove("sources");
    let current_basis = measured.get("cross_chain_workflows").is_some();
    Ok(
        json!({"organization_id":org,"environment":"staging","original_invoice_id":original,"reconciliation_as_of":if original.is_some(){"saved_invoice"}else{"current"},"usage":measured,"quotes":estimates,"invoices":invoices,"basis":if current_basis{"native_completed_operations_v2"}else{"native_completed_operations_v1"},"active_wallet_definition":"logical_wallet_with_finalized_native_activity_in_utc_month","period_basis":"completion_recorded_in_utc_month","covered_services":if current_basis{json!(["collections","checkout","payouts","batches","treasury","cross_chain"])}else{json!(["collections","checkout","payouts","batches","treasury"])},"prices_proposed":true,"variable_collection_authorized":false,"pass_through_fees_included":false,"real_money_enabled":false}),
    )
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Invoice {
    plan_id: String,
    period: String,
    expected_usage_sha256: String,
    pricing_version: String,
}
pub(super) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Invoice = parse(body)?;
    let k = key(h)?;
    let sha = crypto::hash(
        &json!({"plan_id":input.plan_id,"period":input.period,"usage":input.expected_usage_sha256,"pricing_version":input.pricing_version})
            .to_string(),
    );
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM commercial_native_usage_invoices WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await?{
        if original!=sha{return Err(conflict("original invoice reconciliation differs"));}
        tx.commit().await?;return original_response(state,org,id).await;
    }
    let measured = measure(&mut tx, org).await?;
    if measured["period"] != input.period || measured["usage_sha256"] != input.expected_usage_sha256
    {
        return Err(conflict("usage changed; review the current reconciliation"));
    }
    let estimates = quotes(&measured)?;
    let quote = estimates
        .as_array()
        .and_then(|v| v.iter().find(|p| p["plan_id"] == input.plan_id))
        .ok_or_else(|| bad("choose a proposed paid plan"))?;
    if quote["pricing_version"] != input.pricing_version {
        return Err(conflict("pricing changed; review the current proposal"));
    }
    let id = Uuid::new_v4();
    let existing:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM commercial_native_usage_invoices WHERE organization_id=$1 AND period=$2 AND plan_id=$3 AND pricing_version=$4 AND usage_sha256=$5)").bind(org).bind(&input.period).bind(&input.plan_id).bind(quote["pricing_version"].as_str().ok_or_else(internal)?).bind(&input.expected_usage_sha256).fetch_one(&mut *tx).await?;
    if existing {
        return Err(conflict(
            "this reconciliation already exists; retain its original request",
        ));
    }
    let doc = json!({"state":"proposed","quote":quote,"usage":measured,"fixed_subscription_fee_included":false,"pass_through_fees_included":false,"variable_collection_authorized":false,"tariff_approved":false,"testnet":true});
    let raw = doc.to_string();
    db::query("INSERT INTO commercial_native_usage_invoices(id,organization_id,environment,created_by,idempotency_hash,request_sha256,period,plan_id,pricing_version,usage_sha256,document,document_sha256) VALUES($1,$2,'staging',$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(id).bind(org).bind(user).bind(k).bind(sha).bind(input.period).bind(input.plan_id).bind(quote["pricing_version"].as_str().ok_or_else(internal)?).bind(input.expected_usage_sha256).bind(&raw).bind(crypto::hash(&raw)).execute(&mut *tx).await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "billing.native_usage_reconciled",
        id,
        request,
        json!({"variable_collection_authorized":false,"state":"proposed"}),
    )
    .await?;
    tx.commit().await?;
    original_response(state, org, id).await
}
async fn original_response(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let mut original = invoice(state, org, id).await?["invoice"].clone();
    let measured = original["document"]["usage"].clone();
    let quote = original["document"]["quote"].clone();
    original["document_complete"] = json!(false);
    original["document"]["usage"]
        .as_object_mut()
        .ok_or_else(internal)?
        .remove("sources");
    response(org, measured, json!([quote]), vec![original], Some(id))
}
pub(super) async fn invoice(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let raw:String=db::query_scalar("SELECT json_build_object('id',id,'period',period,'plan_id',plan_id,'usage_sha256',usage_sha256,'document_sha256',document_sha256,'document',document::json,'document_complete',true,'created_at',created_at)::text FROM commercial_native_usage_invoices WHERE organization_id=$1 AND id=$2 AND environment=$3").bind(org).bind(id).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    Ok(json!({"organization_id":org,"invoice":decode(&raw)?,"real_money_enabled":false}))
}
