//! Preserve known customer proofs independently of current quote eligibility.
use super::*;
use azums_providers::native::paymaster::{
    OperationAdmissionArchive, OperationArchive, RetainedUserOperation, VerifiedUserOperation,
};

fn verify(op: &SponsoredUsdcOperation, s: &transfers::Signature) -> Result<VerifiedUserOperation> {
    if s.fee_payer_signature.is_some() || s.event_account_signature.is_some() {
        return Err(bad(
            "only the original customer operation signature is accepted",
        ));
    }
    let parity = match s.v.as_str() {
        "0" | "00" | "0x00" | "0x0" | "27" | "1b" => 0,
        "1" | "01" | "0x01" | "0x1" | "28" | "1c" => 1,
        _ => return Err(bad("invalid operation signature recovery parity")),
    };
    op.verify_signature(&s.r, &s.s, parity).map_err(bad)
}
fn operation(raw: &str) -> Result<SponsoredUsdcOperation> {
    match serde_json::from_str::<transfers::Plan>(raw).map_err(|_| internal())? {
        transfers::Plan::BaseSponsored(op) => Ok(op),
        _ => Err(conflict("original sponsored operation required")),
    }
}
pub(in crate::native_financial) async fn signed(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<(SponsoredUsdcOperation, VerifiedUserOperation, Value)> {
    let r=db::query("SELECT t.plan_document,t.signature_cipher,t.transaction_id,t.unsigned_hex,q.quote_document FROM native_transfers t JOIN native_base_paymaster_quotes q ON q.organization_id=t.organization_id AND q.transfer_id=t.id WHERE t.organization_id=$1 AND t.id=$2 AND t.base_smart_account_id IS NOT NULL AND t.signature_cipher IS NOT NULL").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let op = operation(&r.try_get::<String, _>("plan_document")?)?;
    if azums_providers::native::hex(&op.customer_signing_preimage().map_err(bad)?)
        != r.try_get::<String, _>("unsigned_hex")?
    {
        return Err(conflict("original operation bytes require review"));
    }
    let plaintext = crypto::unseal(
        &state.config.identity_key,
        &format!("native-signature:{org}:{id}"),
        &r.try_get::<Vec<u8>, _>("signature_cipher")?,
    )
    .map_err(|_| conflict("original customer signature requires recovery review"))?;
    let proof: transfers::Signature = serde_json::from_slice(&plaintext).map_err(|_| internal())?;
    let signed = verify(&op, &proof)?;
    if r.try_get::<String, _>("transaction_id")? != signed.hash() {
        return Err(conflict("original operation hash differs"));
    }
    Ok((
        op,
        signed,
        decode(&r.try_get::<String, _>("quote_document")?)?,
    ))
}
pub(in crate::native_financial) async fn original(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<RetainedUserOperation> {
    let (op, _, _) = signed(state, org, id).await?;
    let c = context(state, org, id, &op)?;
    let stored:Option<String>=db::query_scalar("SELECT document FROM native_base_paymaster_archives WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?;
    if let Some(document) = stored {
        let archive: OperationArchive = serde_json::from_str(&document).map_err(|_| internal())?;
        return archive
            .open(&state.config.identity_key, &c)
            .map_err(|_| conflict("original operation archive requires review"));
    }
    let r=db::query("SELECT t.signature_cipher,q.admission_archive FROM native_transfers t JOIN native_base_paymaster_quotes q ON q.organization_id=t.organization_id AND q.transfer_id=t.id WHERE t.organization_id=$1 AND t.id=$2").bind(org).bind(id).fetch_one(&state.pool).await?;
    let plaintext = crypto::unseal(
        &state.config.identity_key,
        &format!("native-signature:{org}:{id}"),
        &r.try_get::<Vec<u8>, _>("signature_cipher")?,
    )
    .map_err(|_| internal())?;
    let proof: transfers::Signature = serde_json::from_slice(&plaintext).map_err(|_| internal())?;
    let v = verify(&op, &proof)?;
    let bytes = v.rpc_document().map_err(bad)?["signature"]
        .as_str()
        .ok_or_else(internal)?
        .to_owned();
    let bytes = azums_providers::native::unhex(&bytes).map_err(bad)?;
    if bytes.len() != 66 {
        return Err(internal());
    }
    let prepared: OperationAdmissionArchive =
        serde_json::from_str(&r.try_get::<String, _>("admission_archive")?)
            .map_err(|_| internal())?;
    let parity = bytes[65]
        .checked_sub(27)
        .filter(|v| *v <= 1)
        .ok_or_else(internal)?;
    let original = prepared
        .accept_original_signature(
            &state.config.identity_key,
            &c,
            &azums_providers::native::hex(&bytes[1..33]),
            &azums_providers::native::hex(&bytes[33..65]),
            parity,
        )
        .map_err(|_| conflict("retained original admission requires recovery review"))?;
    let archive = original
        .archive(&state.config.identity_key, &c)
        .map_err(bad)?;
    let document = serde_json::to_string(&archive).map_err(|_| internal())?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    db::query("INSERT INTO native_base_paymaster_archives(organization_id,transfer_id,user_operation_hash,document,document_sha256) VALUES($1,$2,$3,$4,$5) ON CONFLICT(transfer_id) DO NOTHING").bind(org).bind(id).bind(&c.user_operation_hash).bind(&document).bind(crypto::hash(&document)).execute(&mut *tx).await?;
    let saved:String=db::query_scalar("SELECT document FROM native_base_paymaster_archives WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    let saved: OperationArchive = serde_json::from_str(&saved).map_err(|_| internal())?;
    let restored = saved
        .open(&state.config.identity_key, &c)
        .map_err(|_| internal())?;
    if restored.document().map_err(bad)? != original.document().map_err(bad)? {
        return Err(conflict(
            "original operation recovery evidence cannot change",
        ));
    }
    tx.commit().await?;
    Ok(restored)
}
pub(in crate::native_financial) async fn accept_signature(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    proof: transfers::Signature,
) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let r=db::query("SELECT state,plan_document,transaction_id FROM native_transfers WHERE organization_id=$1 AND id=$2 AND base_smart_account_id IS NOT NULL FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let op = operation(&r.try_get::<String, _>("plan_document")?)?;
    let signed = verify(&op, &proof)?;
    if let Some(hash) = r.try_get::<Option<String>, _>("transaction_id")? {
        if hash != signed.hash() {
            return Err(conflict("original operation signature cannot be replaced"));
        }
        tx.commit().await?;
        return transfers::result(state, org, id).await;
    }
    if !matches!(
        r.try_get::<String, _>("state")?.as_str(),
        "awaiting_signature" | "signing" | "signing_unknown"
    ) {
        return Err(conflict("original customer signing attempt is closed"));
    }
    let signature = serde_json::to_vec(&proof).map_err(|_| internal())?;
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("native-signature:{org}:{id}"),
        &signature,
    )
    .map_err(|_| internal())?;
    db::query("UPDATE native_transfers SET state='signed',signature_cipher=$3,transaction_id=$4,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(cipher).bind(signed.hash()).execute(&mut *tx).await?;
    event(&mut tx,org,"transfer",id,"transfer.customer_operation_signature_retained",json!({"id":id,"user_operation_hash":signed.hash(),"customer_proof_sha256":azums_providers::digest(&signature),"signing_repeated":false,"settlement_verified":false})).await?;
    tx.commit().await?;
    // Local archive repair can be retried; the known customer signature cannot.
    let _held = original(state, org, id).await;
    transfers::result(state, org, id).await
}
