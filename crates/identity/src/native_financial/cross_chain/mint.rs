//! Recover a proven burn with one customer-approved original destination mint.
//! Incoming USDC does not require an existing outgoing-principal balance.
use super::*;
use azums_providers::native::{self, cctp::RetainedBaseCall, usdc::BaseFeeQuote};
use serde::Serialize;
mod dispatch;
pub(in crate::native_financial) use dispatch::{check_destination, prepare_destination};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
#[derive(Clone)]
struct Prepared {
    id: Uuid,
    plan: transfers::Plan,
    wallet: Value,
    document: Value,
    balances: Value,
}
const PARENT_SQL: &str = "SELECT w.*,w.amount_raw::text AS principal,w.max_protocol_fee_raw::text AS protocol_maximum,w.destination_fee_held::text AS destination_remaining,m.message_sha256,m.message_hex,m.net_amount_raw::text AS expected_net,a.address AS destination_address FROM native_cctp_reservations w LEFT JOIN native_cctp_attestation_messages m ON m.organization_id=w.organization_id AND m.workflow_id=w.id JOIN native_wallet_accounts a ON a.organization_id=w.organization_id AND a.id=w.destination_wallet_id WHERE w.organization_id=$1 AND w.id=$2";
async fn parent_in(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<db::postgres::PgRow> {
    db::query(PARENT_SQL)
        .bind(org)
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(missing)
}
async fn parent(state: &IdentityState, org: Uuid, id: Uuid) -> Result<db::postgres::PgRow> {
    let mut conn = state.pool.acquire().await?;
    parent_in(&mut conn, org, id).await
}
pub(in crate::native_financial) async fn recovery_allowed(
    tx: &mut PgConnection,
    org: Uuid,
    id: Uuid,
) -> Result<()> {
    let context:Option<(Uuid,Uuid,String)>=db::query_as("SELECT w.source_wallet_id,w.destination_wallet_id,d.address FROM native_cctp_reservations w JOIN organizations o ON o.id=w.organization_id JOIN native_cctp_source_archives a ON a.organization_id=w.organization_id AND a.workflow_id=w.id JOIN native_wallet_accounts d ON d.organization_id=w.organization_id AND d.id=w.destination_wallet_id WHERE w.organization_id=$1 AND w.id=$2 AND o.status='active' AND w.source_burned AND NOT w.completed AND NOT w.source_failed AND NOT w.closed_before_burn AND w.destination_network='base_sepolia'").bind(org).bind(id).fetch_optional(&mut *tx).await?;
    let Some((source, destination, recipient)) = context else {
        return Err(denied("original destination recovery requires review"));
    };
    compliance::check(tx, org, source, &recipient.to_ascii_lowercase()).await?;
    compliance::check(tx, org, destination, &recipient.to_ascii_lowercase()).await?;
    Ok(())
}
pub(in crate::native_financial) async fn request_admission(
    tx: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<()> {
    let parent:Option<Uuid>=db::query_scalar("SELECT cctp_workflow_id FROM native_transfers WHERE organization_id=$1 AND id=$2 AND kind='cctp_mint' AND cctp_workflow_id IS NOT NULL AND network='base_sepolia' AND plan_document::jsonb->>'network'='cctp_base_call' AND plan_document::jsonb->'transfer'->>'operation'='mint'").bind(org).bind(id).fetch_optional(&mut *tx).await?;
    if let Some(parent) = parent {
        recovery_allowed(tx, org, parent).await
    } else {
        new_work(tx, state, org).await
    }
}
async fn prepare(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Prepared> {
    let row = parent(state, org, id).await?;
    if !row.try_get::<bool, _>("source_burned")?
        || row.try_get::<bool, _>("completed")?
        || row.try_get::<bool, _>("source_failed")?
        || row.try_get::<String, _>("destination_network")? != "base_sepolia"
    {
        return Err(conflict(
            "accepted original burn required for destination preparation",
        ));
    }
    let wallet = wallet_control(state, org, row.try_get("destination_wallet_id")?).await?;
    let owner = wallet["address"].as_str().ok_or_else(internal)?;
    if wallet["network"] != "base_sepolia"
        || !owner.eq_ignore_ascii_case(&row.try_get::<String, _>("destination_address")?)
    {
        return Err(denied("original customer destination differs"));
    }
    let proof = super::attestation::fresh_verified(state, org, id).await?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let original = rpc
        .prepare_base_cctp_mint(owner, &proof)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "destination mint preparation unavailable",
            )
        })?;
    original.validate(now()).map_err(bad)?;
    Ok(Prepared {
        id: Uuid::new_v4(),
        plan: transfers::Plan::CctpBaseCall(original.original_call().retain_original()),
        wallet,
        document: original.document().map_err(bad)?,
        balances: original.balances().clone(),
    })
}
fn asset<'a>(balances: &'a Value, symbol: &str) -> Result<&'a str> {
    let rows: Vec<_> = balances["assets"]
        .as_array()
        .ok_or_else(internal)?
        .iter()
        .filter(|v| v["symbol"] == symbol)
        .collect();
    if rows.len() != 1 {
        return Err(internal());
    }
    rows[0]["raw"].as_str().ok_or_else(internal)
}
fn validate(prepared: &Prepared, row: &db::postgres::PgRow) -> Result<(String, String)> {
    let original = match &prepared.plan {
        transfers::Plan::CctpBaseCall(v @ RetainedBaseCall::Mint { .. }) => v,
        _ => return Err(bad("exact original incoming mint required")),
    };
    let (sender, message_hex, attestation_hex) = match original {
        RetainedBaseCall::Mint {
            sender,
            message_hex,
            attestation_hex,
            ..
        } => (sender, message_hex, attestation_hex),
        _ => return Err(internal()),
    };
    let owner: String = row.try_get("destination_address")?;
    let description = prepared.plan.description()?;
    let at = prepared.document["observed_at_epoch"]
        .as_u64()
        .ok_or_else(internal)?;
    let quote: BaseFeeQuote = serde_json::from_value(prepared.document["fee_quote"].clone())
        .map_err(|_| bad("complete original Base fee estimate required"))?;
    quote.validate_retained_cctp(original, now()).map_err(bad)?;
    if at > now()
        || now() - at > 60
        || !sender.eq_ignore_ascii_case(&owner)
        || prepared.wallet["network"] != "base_sepolia"
        || prepared.wallet["address"]
            .as_str()
            .is_none_or(|v| !v.eq_ignore_ascii_case(&owner))
        || description["recipient"]
            .as_str()
            .is_none_or(|v| !v.eq_ignore_ascii_case(&owner))
        || message_hex != &row.try_get::<String, _>("message_hex")?
        || description["amount_raw"] != row.try_get::<String, _>("expected_net")?
        || description["gross_amount_raw"] != row.try_get::<String, _>("principal")?
        || description["max_protocol_fee_raw"] != row.try_get::<String, _>("protocol_maximum")?
        || prepared.document["unsigned_sha256"]
            != azums_providers::digest(&prepared.plan.unsigned()?)
    {
        return Err(bad(
            "destination preparation differs from the original parent",
        ));
    }
    Ok((
        quote.total().into(),
        azums_providers::digest(&native::unhex(attestation_hex).map_err(bad)?),
    ))
}
async fn admit(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    id: Uuid,
    key: &str,
    sha: &str,
    prepared: &Prepared,
) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((parent,original))=db::query_as::<_,(Option<Uuid>,String)>("SELECT cctp_workflow_id,request_sha256 FROM native_transfers WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(key).fetch_optional(&mut *tx).await? {
        if parent!=Some(id) || original!=sha{return Err(conflict("original destination request differs"));}tx.commit().await?;return Ok(());
    }
    recovery_allowed(&mut tx, org, id).await?;
    let role:Option<String>=db::query_scalar("SELECT m.role FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND u.email_verified AND u.mfa_cipher IS NOT NULL").bind(org).bind(user).fetch_optional(&mut *tx).await?;
    if role
        .as_ref()
        .is_none_or(|r| !permissions(r).contains(&"payouts:write"))
    {
        return Err(denied(
            "financial recovery authorization is no longer active",
        ));
    }
    let row = parent_in(&mut tx, org, id).await?;
    let (estimate, attestation_sha) = validate(prepared, &row)?;
    let destination: Uuid = row.try_get("destination_wallet_id")?;
    let owner = row
        .try_get::<String, _>("destination_address")?
        .to_ascii_lowercase();
    compliance::check(&mut tx, org, destination, &owner).await?;
    let policy=db::query("SELECT id,enabled,base_fee_estimates_acknowledged,recipients::text AS recipients_json,wallet_ids::text AS wallets_json,floor(extract(epoch FROM expires_at))::bigint AS expiry FROM native_transfer_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1 FOR UPDATE").bind(org).fetch_optional(&mut *tx).await?.ok_or_else(||denied("explicit destination recovery policy required"))?;
    if !policy.try_get::<bool, _>("enabled")?
        || !policy.try_get::<bool, _>("base_fee_estimates_acknowledged")?
    {
        return Err(denied(
            "active destination policy and Base fee estimate consent required",
        ));
    }
    let wallets = decode(&policy.try_get::<String, _>("wallets_json")?)?;
    let recipients = decode(&policy.try_get::<String, _>("recipients_json")?)?;
    if !wallets
        .as_array()
        .is_some_and(|v| v.contains(&json!(destination)))
        || !recipients
            .as_array()
            .is_some_and(|v| v.contains(&json!(owner)))
    {
        return Err(denied(
            "original destination is outside the current recovery policy",
        ));
    }
    let expiry = super::super::super::financial_model::expiry(
        now() as i64,
        now() as i64 + 300,
        policy.try_get("expiry")?,
        300,
    )
    .ok_or_else(|| denied("destination signing authorization expired"))?;
    let connected:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.organization_id=$1 AND a.id=$2 AND a.network='base_sepolia' AND lower(a.address)=$3 AND a.environment='staging' AND e.state='connected' FOR UPDATE OF a,e)").bind(org).bind(destination).bind(&owner).fetch_one(&mut *tx).await?;
    if !connected {
        return Err(denied("customer destination control requires review"));
    }
    let maximum: String = row.try_get("destination_remaining")?;
    let covered:bool=db::query_scalar("SELECT $1::numeric>0 AND $1::numeric<=$2::numeric AND COALESCE((SELECT sum(native_raw) FROM native_wallet_liabilities WHERE organization_id=$3 AND wallet_id=$4),0)<=$5::numeric").bind(&estimate).bind(&maximum).bind(org).bind(destination).bind(asset(&prepared.balances,"ETH")?).fetch_one(&mut *tx).await?;
    if !covered {
        return Err(denied(
            "complete mint estimate or existing native reservations exceed the remaining destination budget",
        ));
    }
    let original = match &prepared.plan {
        transfers::Plan::CctpBaseCall(v) => v,
        _ => return Err(internal()),
    };
    let nonce = i64::try_from(original.nonce())
        .map_err(|_| bad("supported original customer nonce required"))?;
    let retained:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND wallet_id=$2 AND nonce=$3 AND state NOT IN ('cancelled_unsigned','expired_unsigned'))").bind(org).bind(destination).bind(nonce).fetch_one(&mut *tx).await?;
    if retained {
        return Err(conflict(
            "destination nonce belongs to an original transaction; reconcile it first",
        ));
    }
    validate(prepared, &row)?;
    let unsigned = prepared.plan.unsigned()?;
    let plan = serde_json::to_string(&prepared.plan).map_err(|_| internal())?;
    let customer=json!({"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","organizationId":prepared.wallet["child"],"timestampMs":(now()*1000).to_string(),"parameters":{"signWith":owner,"payload":native::hex(&unsigned),"encoding":"PAYLOAD_ENCODING_HEXADECIMAL","hashFunction":"HASH_FUNCTION_KECCAK256"}}).to_string();
    db::query("INSERT INTO native_transfers(id,organization_id,wallet_id,created_by,kind,merchant_reference,network,recipient,amount_raw,max_fee_raw,policy_id,plan_document,unsigned_hex,customer_request,credential_id,nonce,idempotency_hash,request_sha256,state,created_at,expires_at,environment,plan_sha256,asset_balance_raw,native_balance_raw,cctp_workflow_id) VALUES($1,$2,$3,$4,'cctp_mint',$5,'base_sepolia',$6,0,$7::numeric,$8,$9,$10,$11,$12,$13,$14,$15,'awaiting_signature',to_timestamp($16::bigint::double precision),to_timestamp($17::bigint::double precision),'staging',$18,$19::numeric,$20::numeric,$21)").bind(prepared.id).bind(org).bind(destination).bind(user).bind(format!("cctp-mint-{}",prepared.id)).bind(&owner).bind(&maximum).bind(policy.try_get::<Uuid,_>("id")?).bind(&plan).bind(native::hex(&unsigned)).bind(customer).bind(prepared.wallet["credential_id"].as_str().ok_or_else(internal)?).bind(nonce).bind(key).bind(sha).bind(now() as i64).bind(expiry).bind(crypto::hash(&plan)).bind(asset(&prepared.balances,"USDC")?).bind(asset(&prepared.balances,"ETH")?).bind(id).execute(&mut *tx).await?;
    let document = prepared.document.to_string();
    db::query("INSERT INTO native_cctp_mint_preparations(organization_id,workflow_id,transfer_id,message_sha256,attestation_sha256,unsigned_sha256,complete_fee_estimate_raw,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8,$9)").bind(org).bind(id).bind(prepared.id).bind(row.try_get::<String,_>("message_sha256")?).bind(attestation_sha).bind(azums_providers::digest(&unsigned)).bind(estimate).bind(&document).bind(crypto::hash(&document)).execute(&mut *tx).await?;
    event(&mut tx,org,"cross_chain",id,"cross_chain.awaiting_destination_signature",json!({"id":id,"destination_transfer_id":prepared.id,"net_amount_raw":row.try_get::<String,_>("expected_net")?,"complete_fee_estimate_raw":prepared.document["fee_quote"]["total_estimate_raw"],"customer_signature_required":true,"testnet":true,"ledger_credit_created":false})).await?;
    tx.commit().await?;
    Ok(())
}
pub(in crate::native_financial) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    id: Uuid,
    h: &HeaderMap,
    body: Value,
) -> Result<Value> {
    let input: Empty = parse(body)?;
    let key = key(h)?;
    let sha = crypto::hash(&json!({"parent":id,"intent":input}).to_string());
    if let Some((parent,original))=db::query_as::<_,(Option<Uuid>,String)>("SELECT cctp_workflow_id,request_sha256 FROM native_transfers WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&key).fetch_optional(&state.pool).await? {
        if parent!=Some(id) || original!=sha{return Err(conflict("original destination request differs"));}return list(state,org,Some(id)).await;
    }
    let open:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND cctp_workflow_id=$2 AND kind='cctp_mint' AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized_failed'))").bind(org).bind(id).fetch_one(&state.pool).await?;
    if open {
        return Err(conflict(
            "reconcile the existing original destination transaction first",
        ));
    }
    let prepared = prepare(state, org, id).await?;
    admit(state, org, user, id, &key, &sha, &prepared).await?;
    list(state, org, Some(id)).await
}

#[cfg(test)]
pub(super) mod tests;
