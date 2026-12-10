//! Read-only reconciliation of an original customer signing activity.
use super::*;
fn activity(original: &Value, response: &Value) -> Result<Value> {
    let a = response.get("activity").ok_or_else(internal)?;
    let intent = a
        .pointer("/intent/signRawPayloadIntentV2")
        .ok_or_else(|| conflict("original activity intent missing"))?;
    if a["type"] != "ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2"
        || a["organizationId"] != original["organizationId"]
        || intent != &original["parameters"]
        || a["id"].as_str().is_none_or(|v| Uuid::parse_str(v).is_err())
    {
        return Err(conflict(
            "provider activity differs from the original signing intent",
        ));
    }
    if !matches!(
        a["status"].as_str(),
        Some(
            "ACTIVITY_STATUS_CREATED"
                | "ACTIVITY_STATUS_PENDING"
                | "ACTIVITY_STATUS_CONSENSUS_NEEDED"
                | "ACTIVITY_STATUS_COMPLETED"
                | "ACTIVITY_STATUS_FAILED"
                | "ACTIVITY_STATUS_REJECTED"
        )
    ) {
        return Err(conflict("unknown provider signing status"));
    }
    Ok(a.clone())
}
pub(super) async fn retain(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    response: Value,
) -> Result<Value> {
    let original:String=db::query_scalar("SELECT customer_request FROM native_transfers WHERE organization_id=$1 AND id=$2 AND signing_attempts=1").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let request = decode(&original)?;
    let a = activity(&request, &response)?;
    let activity = uid(a["id"].as_str().ok_or_else(internal)?)?;
    let child = uid(request["organizationId"].as_str().ok_or_else(internal)?)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    db::query("INSERT INTO native_signing_activities(organization_id,transfer_id,provider_organization,activity_id,original_request_sha256) VALUES($1,$2,$3,$4,$5) ON CONFLICT(organization_id,transfer_id) DO NOTHING").bind(org).bind(id).bind(child).bind(activity).bind(crypto::hash(&original)).execute(&mut *tx).await?;
    let stored:Uuid=db::query_scalar("SELECT activity_id FROM native_signing_activities WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    if stored != activity {
        return Err(conflict("original activity cannot be replaced"));
    }
    // Store only public intent/status/result. No stamp, credential secret or export.
    let evidence=json!({"id":activity,"organizationId":child,"type":a["type"],"intent":a["intent"],"status":a["status"],"result_sha256":crypto::hash(&a["result"].to_string())}).to_string();
    db::query("INSERT INTO native_signing_observations(id,organization_id,transfer_id,activity_id,provider_status,evidence_document,evidence_sha256) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(id).bind(activity).bind(a["status"].as_str().ok_or_else(internal)?).bind(&evidence).bind(crypto::hash(&evidence)).execute(&mut *tx).await?;
    event(
        &mut tx,
        org,
        "transfer",
        id,
        &format!(
            "signing.observed.{}",
            a["status"].as_str().ok_or_else(internal)?
        ),
        json!({"activity_id":activity,"status":a["status"],"financial_execution_repeated":false}),
    )
    .await?;
    tx.commit().await?;
    if a["status"] == "ACTIVITY_STATUS_COMPLETED" {
        let signature: transfers::Signature =
            serde_json::from_value(a["result"]["signRawPayloadResult"].clone())
                .map_err(|_| conflict("original signature is not available"))?;
        return transfers::accept_signature(state, org, id, signature).await;
    }
    transfers::result(state, org, id).await
}
pub(super) async fn reconcile(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    if cross_chain::has_customer(state, org, id).await? {
        let _held = cross_chain::complete_event(state, org, id).await;
        return transfers::result(state, org, id).await;
    }
    if sponsorship::has_customer(state, org, id).await? {
        let _held = sponsorship::complete(state, org, id).await;
        return transfers::result(state, org, id).await;
    }
    let (child,activity):(Uuid,Uuid)=db::query_as("SELECT provider_organization,activity_id FROM native_signing_activities WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let response = native_wallets::provider(&state.config)?
        .read_customer_activity(child, activity)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "original signing activity cannot be read",
            )
        })?;
    retain(state, org, id, response).await
}
pub(crate) async fn tick(state: &IdentityState) -> Result<usize> {
    let row:Option<(Uuid,Uuid)>=db::query_as("WITH due AS(SELECT t.id FROM native_transfers t WHERE (EXISTS(SELECT 1 FROM native_signing_activities a WHERE a.organization_id=t.organization_id AND a.transfer_id=t.id) OR EXISTS(SELECT 1 FROM native_company_fee_customer_proofs c WHERE c.organization_id=t.organization_id AND c.transfer_id=t.id) OR EXISTS(SELECT 1 FROM native_cctp_customer_proofs c WHERE c.organization_id=t.organization_id AND c.transfer_id=t.id)) AND t.state='signing_unknown' AND t.updated_at<clock_timestamp()-interval '1 minute' ORDER BY t.updated_at,t.id FOR UPDATE OF t SKIP LOCKED LIMIT 1) UPDATE native_transfers t SET updated_at=clock_timestamp() FROM due WHERE t.id=due.id RETURNING t.organization_id,t.id").fetch_optional(&state.pool).await?;
    let Some((org, id)) = row else { return Ok(0) };
    match tokio::time::timeout(
        std::time::Duration::from_secs(10),
        reconcile(state, org, id),
    )
    .await
    {
        Ok(Ok(_)) => Ok(1),
        _ => Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "original signing observation deferred",
        )),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_bound_to_the_exact_customer_request() {
        let original = json!({"organizationId":Uuid::new_v4(),"parameters":{"signWith":"public-address","payload":"frozen"}});
        let response = json!({"activity":{"id":Uuid::new_v4(),"organizationId":original["organizationId"],"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","intent":{"signRawPayloadIntentV2":original["parameters"]},"status":"ACTIVITY_STATUS_REJECTED"}});
        assert!(activity(&original, &response).is_ok());
        for field in ["organizationId", "type", "status"] {
            let mut bad = response.clone();
            bad["activity"][field] = json!("other");
            assert!(activity(&original, &bad).is_err());
        }
        let mut bad = response.clone();
        bad["activity"]["intent"]["signRawPayloadIntentV2"]["payload"] = json!("replacement");
        assert!(activity(&original, &bad).is_err());
    }
}
