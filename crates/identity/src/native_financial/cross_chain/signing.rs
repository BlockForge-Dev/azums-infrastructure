//! Persist a verified customer result before opening the original event key.
use super::*;
use azums_providers::native::{
    self,
    cctp::{BurnEventArchive, BurnEventContext, SolanaCctpBurn},
};

fn signature_bytes(signature: &transfers::Signature) -> Result<Vec<u8>> {
    if signature.fee_payer_signature.is_some() || signature.event_account_signature.is_some() {
        return Err(bad("only the original customer signature may be supplied"));
    }
    let mut raw = native::unhex(&signature.r).map_err(bad)?;
    raw.extend(native::unhex(&signature.s).map_err(bad)?);
    if raw.len() != 64 {
        return Err(bad("exact original customer burn signature required"));
    }
    Ok(raw)
}
pub(in crate::native_financial) async fn has_customer(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<bool> {
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_cctp_customer_proofs WHERE organization_id=$1 AND transfer_id=$2)").bind(org).bind(id).fetch_one(&state.pool).await?)
}
pub(in crate::native_financial) async fn retain_customer(
    tx: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    plan: &SolanaCctpBurn,
    signature: &transfers::Signature,
) -> Result<()> {
    let raw = signature_bytes(signature)?;
    plan.verify_customer_signature(&raw).map_err(bad)?;
    let row=db::query("SELECT t.state,t.plan_sha256,t.expires_at>clock_timestamp() AS valid,a.unsigned_sha256 FROM native_transfers t JOIN native_cctp_event_archives a ON a.organization_id=t.organization_id AND a.source_transfer_id=t.id WHERE t.organization_id=$1 AND t.id=$2 FOR UPDATE OF t").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if row.try_get::<String, _>("state")? == "awaiting_signature"
        && !row.try_get::<bool, _>("valid")?
    {
        return Err(conflict("unattempted source signing authorization expired"));
    }
    let message = plan.message().map_err(bad)?;
    if row.try_get::<String, _>("unsigned_sha256")? != azums_providers::digest(&message) {
        return Err(conflict("original customer burn message differs"));
    }
    let status: String = row.try_get("state")?;
    if !matches!(
        status.as_str(),
        "awaiting_signature"
            | "signing"
            | "signing_unknown"
            | "signed"
            | "dispatching"
            | "unknown_outcome"
            | "finalized"
            | "finalized_failed"
    ) {
        return Err(conflict("original customer burn is already closed"));
    }
    let canonical = transfers::Signature {
        r: native::hex(&raw[..32]),
        s: native::hex(&raw[32..]),
        v: "00".into(),
        fee_payer_signature: None,
        event_account_signature: None,
    };
    let body = serde_json::to_vec(&canonical).map_err(|_| internal())?;
    let digest = azums_providers::digest(&raw);
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("native-cctp-customer:{org}:{id}"),
        &body,
    )
    .map_err(|_| internal())?;
    db::query("INSERT INTO native_cctp_customer_proofs(organization_id,transfer_id,unsigned_sha256,customer_signature_sha256,signature_cipher) VALUES($1,$2,$3,$4,$5) ON CONFLICT(transfer_id) DO NOTHING").bind(org).bind(id).bind(azums_providers::digest(&message)).bind(&digest).bind(cipher).execute(&mut *tx).await?;
    let original:String=db::query_scalar("SELECT customer_signature_sha256 FROM native_cctp_customer_proofs WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    if original != digest {
        return Err(conflict(
            "original customer burn signature cannot be replaced",
        ));
    }
    if status == "awaiting_signature" {
        db::query("UPDATE native_transfers SET state='signing',signing_attempts=1,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='awaiting_signature' AND signing_attempts=0").bind(org).bind(id).execute(&mut *tx).await?;
    }
    db::query("UPDATE native_transfers SET state='signing_unknown',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='signing'").bind(org).bind(id).execute(tx).await?;
    Ok(())
}
pub(in crate::native_financial) async fn complete_event(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let row=db::query("SELECT t.state,t.cctp_workflow_id,t.plan_document,t.transaction_id,a.unsigned_sha256,a.archive_document,p.customer_signature_sha256,p.signature_cipher AS customer_cipher FROM native_transfers t JOIN native_cctp_event_archives a ON a.organization_id=t.organization_id AND a.source_transfer_id=t.id JOIN native_cctp_customer_proofs p ON p.organization_id=t.organization_id AND p.transfer_id=t.id WHERE t.organization_id=$1 AND t.id=$2 FOR UPDATE OF t").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let plan: transfers::Plan = serde_json::from_str(&row.try_get::<String, _>("plan_document")?)
        .map_err(|_| internal())?;
    let transfers::Plan::CctpSolanaBurn(original) = &plan else {
        return Err(conflict("exact retained source burn required"));
    };
    let raw = crypto::unseal(
        &state.config.identity_key,
        &format!("native-cctp-customer:{org}:{id}"),
        &row.try_get::<Vec<u8>, _>("customer_cipher")?,
    )
    .map_err(|_| conflict("retained customer proof requires review"))?;
    let mut signature: transfers::Signature =
        serde_json::from_slice(&raw).map_err(|_| internal())?;
    let customer = signature_bytes(&signature)?;
    if azums_providers::digest(&customer)
        != row.try_get::<String, _>("customer_signature_sha256")?
    {
        return Err(conflict("retained customer proof digest differs"));
    }
    original.verify_customer_signature(&customer).map_err(bad)?;
    let context = BurnEventContext {
        environment: state.config.environment.clone(),
        organization_id: org,
        workflow_id: row.try_get("cctp_workflow_id")?,
        source_transfer_id: id,
        unsigned_sha256: row.try_get("unsigned_sha256")?,
    };
    let archive: BurnEventArchive =
        serde_json::from_str(&row.try_get::<String, _>("archive_document")?)
            .map_err(|_| internal())?;
    let retained = archive
        .open(&state.config.identity_key, &context)
        .map_err(|_| conflict("original event key requires review; customer proof retained"))?;
    let signed = retained.cosign(&customer).map_err(bad)?;
    signature.event_account_signature = Some(native::hex(&signed.bytes()[65..129]));
    if plan.verified(&signature)?.bytes() != signed.bytes() {
        return Err(conflict("original event signature differs"));
    }
    if let Some(prior) = row.try_get::<Option<String>, _>("transaction_id")? {
        if prior != signed.id() {
            return Err(conflict("original burn transaction cannot be replaced"));
        }
        tx.commit().await?;
        return Ok(());
    }
    if !matches!(
        row.try_get::<String, _>("state")?.as_str(),
        "signing" | "signing_unknown"
    ) {
        return Err(conflict("original event completion is closed"));
    }
    let body = serde_json::to_vec(&signature).map_err(|_| internal())?;
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("native-signature:{org}:{id}"),
        &body,
    )
    .map_err(|_| internal())?;
    db::query("UPDATE native_transfers SET state='signed',signature_cipher=$3,transaction_id=$4,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(cipher).bind(signed.id()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}
