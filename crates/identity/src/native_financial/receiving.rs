use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    wallet_id: Uuid,
    #[serde(default)]
    asset: Option<assets::SolanaAsset>,
    token_account: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observe {
    transaction_id: String,
}
pub(super) async fn account(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<(Uuid, ReceivingAccount)> {
    let r=db::query("SELECT wallet_id,proof_document FROM native_receiving_accounts WHERE organization_id=$1 AND id=$2 AND environment=$3").bind(org).bind(id).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    Ok((
        r.try_get("wallet_id")?,
        serde_json::from_str(&r.try_get::<String, _>("proof_document")?).map_err(|_| internal())?,
    ))
}
pub(super) async fn list(state: &IdentityState, org: Uuid, id: Option<Uuid>) -> Result<Value> {
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',r.id,'wallet_id',r.wallet_id,'network',r.network,'asset',r.asset,'token_identifier',r.token_identifier,'decimals',r.decimals,'receiving_address',r.address,'owner_address',r.owner_address,'activation_position',r.activation_position,'created_at',r.created_at,'monitoring_status',p.last_result,'last_success_at',p.last_success_at,'verified_deposits',(SELECT count(*) FROM native_deposits d WHERE d.receiving_id=r.id),'received_raw',(SELECT COALESCE(sum(amount_raw),0)::text FROM native_deposits d WHERE d.receiving_id=r.id),'testnet',true,'ledger_credit_created',false)::text FROM native_receiving_accounts r JOIN native_receiving_polling p ON p.receiving_id=r.id WHERE r.organization_id=$1 AND r.environment=$2 AND ($3::uuid IS NULL OR r.id=$3) ORDER BY r.created_at DESC,r.id DESC LIMIT 100")
 .bind(org).bind(&state.config.environment).bind(id).fetch_all(&state.pool).await?;
    if id.is_some() && rows.is_empty() {
        return Err(missing());
    }
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"collections":rows.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"limit":100,"real_money_enabled":false}),
    )
}
pub(super) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Create = parse(body)?;
    let k = key(h)?;
    let asset = assets::selected(input.asset);
    assets::admit(state, org, asset).await?;
    let mut intent = json!({"wallet_id":input.wallet_id,"token_account":input.token_account});
    if asset.local_only() {
        intent["asset"] = json!(asset.symbol());
    }
    let sha = crypto::hash(&intent.to_string());
    let old:Option<(Uuid,String)>=db::query_as("SELECT id,request_sha256 FROM native_receiving_accounts WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3").bind(org).bind(&state.config.environment).bind(&k).fetch_optional(&state.pool).await?;
    if let Some((id, original)) = old {
        if original != sha {
            return Err(conflict("original receiving intent differs"));
        };
        return list(state, org, Some(id)).await;
    }
    let wallet = wallet_control(state, org, input.wallet_id).await?;
    let network: Network =
        serde_json::from_value(wallet["network"].clone()).map_err(|_| internal())?;
    let account = native_wallets::alchemy(&state.config)?
        .receiving_token_account(
            network,
            asset,
            wallet["address"].as_str().ok_or_else(internal)?,
            input.token_account.as_deref(),
        )
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "existing receiving account could not be verified",
            )
        })?;
    let document = serde_json::to_string(&account).map_err(|_| internal())?;
    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    // Recheck after the provider read; concurrent duplicate requests admit once.
    if let Some((old,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_receiving_accounts WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3").bind(org).bind(&state.config.environment).bind(&k).fetch_optional(&mut *tx).await?{
  if original!=sha{return Err(conflict("original receiving intent differs"))};tx.commit().await?;return list(state,org,Some(old)).await
 }
    new_work(&mut tx, state, org).await?;
    let connected:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.id=$1 AND a.organization_id=$2 AND e.state='connected')").bind(input.wallet_id).bind(org).fetch_one(&mut *tx).await?;
    if !connected {
        return Err(denied("customer wallet control requires review"));
    }
    db::query("INSERT INTO native_receiving_accounts(id,organization_id,wallet_id,environment,network,asset,token_identifier,decimals,address,owner_address,activation_position,proof_document,proof_sha256,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,$4,$5,$15,$6,6,$7,$8,$9,$10,$11,$12,$13,$14)")
 .bind(id).bind(org).bind(input.wallet_id).bind(&state.config.environment).bind(network.name()).bind(&account.token_identifier).bind(&account.address).bind(&account.owner).bind(i64::try_from(account.position).map_err(|_|internal())?).bind(&document).bind(crypto::hash(&document)).bind(user).bind(k).bind(sha).bind(asset.symbol()).execute(&mut *tx).await?;
    db::query("INSERT INTO native_receiving_polling(receiving_id,last_position) VALUES($1,$2)")
        .bind(id)
        .bind(i64::try_from(account.position).map_err(|_| internal())?)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "native.receiving_registered",
        id,
        request,
        json!({"network":network,"signing_authority_granted":false,"ledger_credit_created":false}),
    )
    .await?;
    tx.commit().await?;
    list(state, org, Some(id)).await
}
pub(super) async fn retain(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    deposits: Vec<Deposit>,
) -> Result<usize> {
    let mut tx = state.pool.begin().await?;
    // Every financial writer takes the tenant lock before its account/intent.
    // This is also the order used by admission and payment-order creation.
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    db::query(
        "SELECT id FROM native_receiving_accounts WHERE organization_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(org)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(missing)?;
    let mut inserted = 0;
    for d in deposits {
        let value = serde_json::to_value(&d).map_err(|_| internal())?;
        let doc = value.to_string();
        let original:Option<(Uuid,String)>=db::query_as("SELECT receiving_id,evidence_document FROM native_deposits WHERE network=$1 AND transaction_id=$2 AND event_index=$3")
  .bind(d.network.name()).bind(&d.transaction_id).bind(&d.event_index).fetch_optional(&mut *tx).await?;
        if let Some((receiving, original)) = original {
            let mut economic = value.clone();
            let mut previous = decode(&original)?;
            // A later finalized-head read can change the evidence digest, but
            // never sender, token, amount, transaction position or block time.
            economic
                .as_object_mut()
                .ok_or_else(internal)?
                .remove("evidence_sha256");
            previous
                .as_object_mut()
                .ok_or_else(internal)?
                .remove("evidence_sha256");
            if receiving != id || economic != previous {
                db::query("UPDATE native_receiving_polling SET last_result='evidence_conflict' WHERE receiving_id=$1").bind(id).execute(&mut *tx).await?;
                event(&mut tx,org,"collection",id,"deposit.conflict",json!({"transaction_id":d.transaction_id,"event_index":d.event_index,"ledger_credit_created":false})).await?;
                tx.commit().await?;
                return Err(conflict("original transfer evidence requires review"));
            }
            continue;
        }
        let deposit = Uuid::new_v4();
        db::query("INSERT INTO native_deposits(id,organization_id,receiving_id,network,transaction_id,event_index,sender,recipient,token_identifier,amount_raw,decimals,position,block_hash,block_time,evidence_sha256,evidence_document) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::numeric,6,$11,$12,$13,$14,$15)")
  .bind(deposit).bind(org).bind(id).bind(d.network.name()).bind(&d.transaction_id).bind(&d.event_index).bind(&d.sender).bind(&d.recipient).bind(&d.token_identifier).bind(&d.amount_raw).bind(i64::try_from(d.position).map_err(|_|internal())?).bind(&d.block_hash).bind(i64::try_from(d.block_time).map_err(|_|internal())?).bind(&d.evidence_sha256).bind(&doc).execute(&mut *tx).await?;
        event(&mut tx,org,"deposit",deposit,"deposit.finalized_testnet",json!({"id":deposit,"collection_id":id,"network":d.network,"transaction_id":d.transaction_id,"amount_raw":d.amount_raw,"decimals":6,"finality":"single_provider_reported_finalized","independent_finality_certified":false,"testnet":true,"ledger_credit_created":false})).await?;
        inserted += 1;
    }
    tx.commit().await?;
    orders::assess_destination(state, org, id).await?;
    Ok(inserted)
}
pub(super) async fn observe(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    body: Value,
    _request: Uuid,
) -> Result<Value> {
    let input: Observe = parse(body)?;
    let (wallet, proof) = account(state, org, id).await?;
    wallet_control(state, org, wallet).await?;
    let deposits = native_wallets::alchemy(&state.config)?
        .deposit(&proof, &input.transaction_id)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "matching finalized transfer evidence is not available",
            )
        })?;
    retain(state, org, id, deposits).await?;
    list(state, org, Some(id)).await
}
