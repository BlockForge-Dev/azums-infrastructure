use super::super::checkout_model::{self as model, Facts};
use super::*;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Create {
    collection_id: Uuid,
    merchant_reference: String,
    title: String,
    amount_raw: String,
    expires_in_seconds: u64,
}
pub(super) async fn list(state: &IdentityState, org: Uuid, target: Option<Uuid>) -> Result<Value> {
    let ids:Vec<Uuid>=db::query_scalar("SELECT id FROM native_payment_orders WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id DESC LIMIT 100").bind(org).bind(target).fetch_all(&state.pool).await?;
    if target.is_some() && ids.is_empty() {
        return Err(missing());
    }
    let mut values = Vec::new();
    for id in ids {
        values.push(view(state, org, id, true).await?)
    }
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"orders":values,"limit":100,"real_money_enabled":false}),
    )
}
async fn view(state: &IdentityState, org: Uuid, id: Uuid, owned: bool) -> Result<Value> {
    let mut conn = state.pool.acquire().await?;
    view_on(&mut conn, state, org, id, owned).await
}
// Reuse the transaction connection during assessment. Acquiring another pool
// slot while holding the organization lock deadlocks a saturated pool.
async fn view_on(
    conn: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    owned: bool,
) -> Result<Value> {
    let r=db::query("SELECT o.*,floor(extract(epoch FROM o.created_at))::bigint AS created_epoch,floor(extract(epoch FROM o.expires_at))::bigint AS expiry_epoch,o.amount_raw::text AS raw,r.address,r.owner_address,r.network,r.asset,r.token_identifier,r.decimals,r.activation_position,e.state AS wallet_state,p.last_result,(SELECT COALESCE(sum(d.amount_raw) FILTER(WHERE d.block_time>floor(extract(epoch FROM o.created_at))::bigint AND d.block_time<=floor(extract(epoch FROM o.expires_at))::bigint),0)::text FROM native_deposits d WHERE d.organization_id=o.organization_id AND d.receiving_id=o.receiving_id) AS on_time_raw,(SELECT COALESCE(sum(d.amount_raw) FILTER(WHERE d.block_time>floor(extract(epoch FROM o.expires_at))::bigint),0)::text FROM native_deposits d WHERE d.organization_id=o.organization_id AND d.receiving_id=o.receiving_id) AS late_raw,(SELECT count(*) FROM native_deposits d WHERE d.organization_id=o.organization_id AND d.receiving_id=o.receiving_id AND d.block_time<=floor(extract(epoch FROM o.created_at))::bigint) AS before_order_count FROM native_payment_orders o JOIN native_receiving_accounts r ON r.organization_id=o.organization_id AND r.id=o.receiving_id JOIN native_receiving_polling p ON p.receiving_id=r.id JOIN native_wallet_accounts a ON a.id=r.wallet_id AND a.organization_id=r.organization_id JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE o.organization_id=$1 AND o.id=$2")
 .bind(org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
    let expiry: i64 = r.try_get("expiry_epoch")?;
    let collection: Uuid = r.try_get("receiving_id")?;
    let expected: String = r.try_get("raw")?;
    let on_time: String = r.try_get("on_time_raw")?;
    let late: String = r.try_get("late_raw")?;
    let status: String = r.try_get("last_result")?;
    let held = r.try_get::<String, _>("wallet_state")? != "connected"
        || status == "evidence_conflict"
        || r.try_get::<i64, _>("before_order_count")? > 0;
    let summary = model::classify(Facts {
        expected: &expected,
        finalized: &on_time,
        pending: "0",
        late: &late,
        wrong_asset: 0,
        conflicts: 0,
        source_holds: u64::from(held),
        expired: now() as i64 > expiry,
    })
    .map_err(bad)?;
    let phase = summary
        .state
        .strip_suffix("_fixture")
        .ok_or_else(internal)?;
    let network: String = r.try_get("network")?;
    let address: String = r.try_get("address")?;
    let token: String = r.try_get("token_identifier")?;
    let name: String = db::query_scalar("SELECT name FROM organizations WHERE id=$1")
        .bind(org)
        .fetch_one(&mut *conn)
        .await?;
    let mut v = json!({"id":id,"title":r.try_get::<String,_>("title")?,"network":network,"asset":r.try_get::<String,_>("asset")?,"token_identifier":token,"decimals":6,"amount_raw":expected,
 "amount_decimal":azums_providers::balances::decimal(&expected,6).map_err(bad)?,"receiving_address":address,
 "qr_payload":address,"qr_kind":if network=="solana_devnet" {"checkout_link"} else {"receiving_address"},"merchant_name":name,"business_identity_verified":false,"state":phase,
 "finalized_on_time_raw":summary.finalized_on_time_raw,"late_observed_raw":summary.late_observed_raw,"remaining_raw":summary.remaining_raw,"overpaid_raw":summary.overpaid_raw,
 "review_required":summary.review_required,"expires_at_epoch":expiry,"server_now_epoch":now(),"monitoring_status":status,
 "testnet":true,"finality":"single_provider_reported_finalized","independent_finality_certified":false,
 "ledger_credit_created":false,"business_fulfillment_asserted":false,"real_money_enabled":false});
    {
        let cipher: Vec<u8> = r.try_get("public_token_cipher")?;
        let raw = crypto::unseal(
            &state.config.identity_key,
            &format!("native-checkout:{org}:{id}"),
            &cipher,
        )
        .map_err(|_| internal())?;
        let token = String::from_utf8(raw).map_err(|_| internal())?;
        if network == "solana_devnet" {
            v["qr_payload"] = json!(format!(
                "solana:https://staging.getazums.com/v1/native-checkout/{token}/solana-pay"
            ));
            v["qr_kind"] = json!("solana_pay_transaction");
        }
        if owned {
            v["collection_id"] = json!(collection);
            v["merchant_reference"] = json!(r.try_get::<String, _>("merchant_reference")?);
            v["checkout_path"] = json!(format!("/pay/{token}"));
        }
    }
    Ok(v)
}
pub(super) async fn create(
    state: &IdentityState,
    org: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Create = parse(body)?;
    canonical_amount(&input.amount_raw)?;
    let reference = text(&input.merchant_reference, 80)?;
    let title = text(&input.title, 120)?;
    if !(60..=86400).contains(&input.expires_in_seconds) {
        return Err(bad(
            "checkout expiry must be between one minute and one day",
        ));
    }
    let k = key(h)?;
    let sha=crypto::hash(&json!({"collection_id":input.collection_id,"merchant_reference":reference,"title":title,"amount_raw":input.amount_raw,"expires_in_seconds":input.expires_in_seconds}).to_string());
    let mut tx = state.pool.begin().await?;
    let user = session(&mut tx, h, true, &state.config).await?.user_id;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((old,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_payment_orders WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await?{
  if original!=sha{return Err(conflict("original checkout intent differs"))};tx.commit().await?;return view(state,org,old,true).await
 }
    new_work(&mut tx, state, org).await?;
    let receiving=db::query("SELECT r.id,e.state FROM native_receiving_accounts r JOIN native_wallet_accounts a ON a.id=r.wallet_id AND a.organization_id=r.organization_id JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE r.organization_id=$1 AND r.id=$2 FOR UPDATE OF r,e").bind(org).bind(input.collection_id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if receiving.try_get::<String, _>("state")? != "connected" {
        return Err(denied("customer wallet control requires review"));
    }
    let used:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_payment_orders WHERE receiving_id=$1) OR EXISTS(SELECT 1 FROM native_deposits WHERE receiving_id=$1)").bind(input.collection_id).fetch_one(&mut *tx).await?;
    if used {
        return Err(conflict(
            "checkout requires a fresh dedicated receiving account; existing destinations are never reassigned",
        ));
    }
    let id = Uuid::new_v4();
    let public = crypto::random_token();
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("native-checkout:{org}:{id}"),
        public.as_bytes(),
    )
    .map_err(|_| internal())?;
    db::query("WITH t AS(SELECT clock_timestamp() AS stamp) INSERT INTO native_payment_orders(id,organization_id,receiving_id,created_by,environment,merchant_reference,title,amount_raw,public_token_hash,public_token_cipher,idempotency_hash,request_sha256,created_at,expires_at) SELECT $1,$2,$3,$4,$5,$6,$7,$8::numeric,$9,$10,$11,$12,stamp,stamp+($13*interval '1 second') FROM t")
 .bind(id).bind(org).bind(input.collection_id).bind(user).bind(&state.config.environment).bind(reference).bind(title).bind(&input.amount_raw).bind(crypto::hash(&public)).bind(cipher).bind(k).bind(sha).bind(input.expires_in_seconds as i64).execute(&mut *tx).await?;
    audit(&mut tx,Some(org),user,"native.checkout_created",id,request,json!({"collection_id":input.collection_id,"amount_raw":input.amount_raw,"testnet":true,"ledger_credit_created":false})).await?;
    tx.commit().await?;
    view(state, org, id, true).await
}
pub(super) async fn public(state: &IdentityState, token: &str) -> Result<Value> {
    if token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_digit() || b"abcdef".contains(&b))
    {
        return Err(missing());
    }
    let mut conn = state.pool.acquire().await?;
    let row:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM native_payment_orders WHERE public_token_hash=$1 AND environment=$2").bind(crypto::hash(token)).bind(&state.config.environment).fetch_optional(&mut *conn).await?;
    let (org, id) = row.ok_or_else(missing)?;
    rate(&mut conn, &format!("native-public-checkout:{id}"), 120).await?;
    drop(conn);
    view(state, org, id, false).await
}
pub(super) async fn assess_destination(
    state: &IdentityState,
    org: Uuid,
    collection: Uuid,
) -> Result<()> {
    let Some(id) = db::query_scalar::<_, Uuid>(
        "SELECT id FROM native_payment_orders WHERE organization_id=$1 AND receiving_id=$2",
    )
    .bind(org)
    .bind(collection)
    .fetch_optional(&state.pool)
    .await?
    else {
        return Ok(());
    };
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let v = view_on(&mut tx, state, org, id, false).await?;
    let phase = v["state"].as_str().ok_or_else(internal)?;
    let evidence = json!({"id":id,"state":phase,"finalized_on_time_raw":v["finalized_on_time_raw"],"late_observed_raw":v["late_observed_raw"],"remaining_raw":v["remaining_raw"],"testnet":true,"ledger_credit_created":false});
    event(
        &mut tx,
        org,
        "checkout",
        id,
        &format!("checkout.{phase}_testnet"),
        evidence,
    )
    .await?;
    if matches!(phase, "paid" | "overpaid") {
        db::query("INSERT INTO native_usage_events(id,organization_id,source_kind,source_id,service) VALUES($1,$2,'checkout',$3,'checkout') ON CONFLICT DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
