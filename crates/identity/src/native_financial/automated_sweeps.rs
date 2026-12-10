//! Automatic unsigned proposals. This worker has no signing or dispatch path.
use super::*;
use serde::Serialize;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Input {
    source_wallet_id: Uuid,
    destination_id: Uuid,
    expected_revision: u64,
    enabled: bool,
    threshold_raw: String,
    retain_raw: String,
    max_amount_raw: String,
    max_fee_raw: String,
    interval_seconds: u64,
    valid_for_seconds: u64,
    source_token_account: Option<String>,
    destination_token_account: Option<String>,
    #[serde(default, skip_serializing_if = "transfers::is_false")]
    fee_sponsorship_requested: bool,
}
fn cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}
fn validate(input: &Input) -> Result<()> {
    for v in [
        &input.threshold_raw,
        &input.retain_raw,
        &input.max_amount_raw,
        &input.max_fee_raw,
    ] {
        azums_providers::balances::decimal(v, 6).map_err(bad)?;
    }
    canonical_amount(&input.max_amount_raw)?;
    if input.threshold_raw == "0"
        || cmp(&input.threshold_raw, &input.retain_raw).is_le()
        || input.max_fee_raw == "0"
        || !(300..=86400).contains(&input.interval_seconds)
        || !(300..=86400).contains(&input.valid_for_seconds)
    {
        return Err(bad(
            "bounded sweep threshold, retained balance and approval window required",
        ));
    }
    Ok(())
}
fn amount(input: &Input, balance: &str) -> Result<Option<String>> {
    azums_providers::balances::decimal(balance, 6).map_err(bad)?;
    if cmp(balance, &input.threshold_raw).is_lt() || cmp(balance, &input.retain_raw).is_le() {
        return Ok(None);
    }
    let available =
        super::super::checkout_model::subtract(balance, &input.retain_raw).map_err(bad)?;
    Ok(Some(if cmp(&available, &input.max_amount_raw).is_gt() {
        input.max_amount_raw.clone()
    } else {
        available
    }))
}
async fn authority(conn: &mut PgConnection, org: Uuid, user: Uuid) -> Result<()> {
    let role:Option<String>=db::query_scalar("SELECT m.role FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND u.email_verified AND u.mfa_cipher IS NOT NULL").bind(org).bind(user).fetch_optional(conn).await?;
    if role
        .as_ref()
        .is_none_or(|r| !permissions(r).contains(&"payouts:approve"))
    {
        return Err(denied("sweep approval is no longer active"));
    }
    Ok(())
}
async fn parties(
    conn: &mut PgConnection,
    org: Uuid,
    input: &Input,
) -> Result<(String, String, String, Uuid)> {
    let row=db::query("SELECT a.network,a.address AS source,b.address AS recipient,b.id AS destination_wallet FROM native_wallet_accounts a JOIN native_treasury_destinations t ON t.organization_id=a.organization_id AND t.id=$3 JOIN native_wallet_accounts b ON b.organization_id=t.organization_id AND b.id=t.wallet_id WHERE a.organization_id=$1 AND a.id=$2 AND a.network=b.network AND a.id<>b.id AND a.environment='staging' AND b.environment='staging'").bind(org).bind(input.source_wallet_id).bind(input.destination_id).fetch_optional(conn).await?.ok_or_else(missing)?;
    let network: String = row.try_get("network")?;
    if network == "base_sepolia" && input.fee_sponsorship_requested {
        return Err(denied(
            "Base sweeps require a separate smart-account paymaster workflow",
        ));
    }
    if network == "base_sepolia"
        && (input.source_token_account.is_some() || input.destination_token_account.is_some())
        || network == "solana_devnet"
            && (input.source_token_account.is_none() || input.destination_token_account.is_none())
    {
        return Err(bad(
            "choose the actual token accounts for the selected network",
        ));
    }
    for token in [
        &input.source_token_account,
        &input.destination_token_account,
    ]
    .into_iter()
    .flatten()
    {
        azums_providers::native::solana_public(token).map_err(bad)?;
    }
    let fee = input
        .max_fee_raw
        .parse::<u128>()
        .map_err(|_| bad("bounded native fee required"))?;
    if network == "solana_devnet" && fee > 1_000_000
        || network == "base_sepolia" && fee > 200_000_000_000_000_000
    {
        return Err(bad("fee exceeds the staging ceiling"));
    }
    Ok((
        network,
        row.try_get("source")?,
        row.try_get("recipient")?,
        row.try_get("destination_wallet")?,
    ))
}
pub(super) async fn list(state: &IdentityState, org: Uuid) -> Result<Value> {
    let policies:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'source_wallet_id',source_wallet_id,'destination_id',destination_id,'revision',revision,'enabled',enabled,'expires_at',expires_at,'configuration',document::json,'created_at',created_at)::text FROM (SELECT DISTINCT ON(source_wallet_id) * FROM native_sweep_policies WHERE organization_id=$1 ORDER BY source_wallet_id,revision DESC) p ORDER BY created_at DESC,id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    let proposals:Vec<String>=db::query_scalar("SELECT json_build_object('id',x.id,'policy_id',x.policy_id,'source_wallet_id',x.source_wallet_id,'amount_raw',x.input_document::jsonb->>'amount_raw','decimals',6,'asset','USDC','state',CASE WHEN x.state='pending' AND x.expires_at<=clock_timestamp() THEN 'expired' ELSE x.state END,'review_sha256',x.review_sha256,'expires_at',x.expires_at,'transfer_id',x.transfer_id,'created_at',x.created_at,'policy_current',p.enabled AND p.expires_at>clock_timestamp() AND p.revision=(SELECT max(q.revision) FROM native_sweep_policies q WHERE q.organization_id=p.organization_id AND q.source_wallet_id=p.source_wallet_id))::text FROM native_sweep_proposals x JOIN native_sweep_policies p ON p.organization_id=x.organization_id AND p.id=x.policy_id WHERE x.organization_id=$1 ORDER BY x.created_at DESC,x.id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":"staging","original_policy_id":null,"policies":policies.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"proposals":proposals.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"automation_mode":"unsigned_proposals_only","customer_signature_required":true,"automatic_signing_enabled":false,"real_money_enabled":false,"limit":100}),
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
    let input: Input = parse(body)?;
    validate(&input)?;
    let raw = serde_json::to_string(&input).map_err(|_| internal())?;
    let hash = crypto::hash(&raw);
    let k = key(h)?;
    if let Some((id,sha))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_sweep_policies WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&state.pool).await?{if sha!=hash{return Err(conflict("original sweep policy differs"));}let mut value=list(state,org).await?;value["original_policy_id"]=json!(id);return Ok(value);}
    if input.enabled {
        let mut conn = state.pool.acquire().await?;
        let (_, _, _, destination) = parties(&mut conn, org, &input).await?;
        drop(conn);
        wallet_control(state, org, input.source_wallet_id).await?;
        wallet_control(state, org, destination).await?;
    }
    let id = persist(state, org, user, input, &k, &hash, request).await?;
    let mut value = list(state, org).await?;
    value["original_policy_id"] = json!(id);
    Ok(value)
}
async fn persist(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    input: Input,
    k: &str,
    hash: &str,
    request: Uuid,
) -> Result<Uuid> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((id,sha))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_sweep_policies WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(k).fetch_optional(&mut *tx).await?{if sha!=hash{return Err(conflict("original sweep policy differs"));}tx.commit().await?;return Ok(id);}
    validate(&input)?;
    authority(&mut tx, org, user).await?;
    parties(&mut tx, org, &input).await?;
    if input.enabled {
        new_work(&mut tx, state, org).await?;
    }
    let revision:i64=db::query_scalar("SELECT COALESCE(max(revision),0) FROM native_sweep_policies WHERE organization_id=$1 AND source_wallet_id=$2").bind(org).bind(input.source_wallet_id).fetch_one(&mut *tx).await?;
    if u64::try_from(revision).ok() != Some(input.expected_revision) {
        return Err(conflict(
            "sweep policy changed; review the current revision",
        ));
    }
    let id = Uuid::new_v4();
    let raw = serde_json::to_string(&input).map_err(|_| internal())?;
    db::query("INSERT INTO native_sweep_policies(id,organization_id,source_wallet_id,destination_id,revision,enabled,created_by,interval_seconds,expires_at,document,document_sha256,idempotency_hash,request_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,clock_timestamp()+($9*interval '1 second'),$10,$11,$12,$11)").bind(id).bind(org).bind(input.source_wallet_id).bind(input.destination_id).bind(revision+1).bind(input.enabled).bind(user).bind(input.interval_seconds as i64).bind(input.valid_for_seconds as i64).bind(&raw).bind(crypto::hash(&raw)).bind(k).execute(&mut *tx).await?;
    db::query("INSERT INTO native_sweep_scheduling(policy_id) VALUES($1)")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        Some(org),
        user,
        "native.sweep_policy_reviewed",
        id,
        request,
        json!({"revision":revision+1,"enabled":input.enabled,"automatic_signing_enabled":false}),
    )
    .await?;
    tx.commit().await?;
    Ok(id)
}
fn observation_amount(value: &Value, network: &str, address: &str) -> Result<String> {
    if value["provider"] != "alchemy"
        || value["network"] != network
        || value["testnet"] != true
        || value["finality"] != "single_provider_reported_finalized"
        || value["address"].as_str().is_none_or(|s| {
            if network == "base_sepolia" {
                !s.eq_ignore_ascii_case(address)
            } else {
                s != address
            }
        })
    {
        return Err(conflict("fresh bound wallet observation required"));
    }
    let assets = value["assets"].as_array().ok_or_else(internal)?;
    let values: Vec<_> = assets.iter().filter(|a| a["symbol"] == "USDC").collect();
    let token = if network == "base_sepolia" {
        azums_providers::balances::BASE_USDC
    } else {
        azums_providers::balances::SOL_USDC
    };
    if values.len() != 1 || values[0]["decimals"] != 6 || values[0]["token_identifier"] != token {
        return Err(conflict("exact asset observation required"));
    }
    let raw = values[0]["raw"].as_str().ok_or_else(internal)?;
    azums_providers::balances::decimal(raw, 6).map_err(bad)?;
    Ok(raw.into())
}
pub(crate) async fn tick(state: &IdentityState) -> Result<usize> {
    // No external requests: only genuine observations retained by the existing worker.
    let due:Vec<(Uuid,Uuid)>=db::query_as("SELECT p.organization_id,p.id FROM native_sweep_policies p JOIN native_sweep_scheduling s ON s.policy_id=p.id WHERE p.enabled AND p.expires_at>clock_timestamp() AND s.next_check_at<=clock_timestamp() AND p.revision=(SELECT max(q.revision) FROM native_sweep_policies q WHERE q.organization_id=p.organization_id AND q.source_wallet_id=p.source_wallet_id) ORDER BY s.next_check_at,p.id LIMIT 10").fetch_all(&state.pool).await?;
    let mut count = 0;
    for (org, id) in due {
        count += propose(state, org, id).await?;
    }
    Ok(count)
}
async fn propose(state: &IdentityState, org: Uuid, id: Uuid) -> Result<usize> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let row=db::query("UPDATE native_sweep_scheduling s SET next_check_at=clock_timestamp()+(p.interval_seconds*interval '1 second') FROM native_sweep_policies p WHERE s.policy_id=$2 AND p.organization_id=$1 AND p.id=s.policy_id AND s.next_check_at<=clock_timestamp() AND p.enabled AND p.expires_at>clock_timestamp() AND p.revision=(SELECT max(q.revision) FROM native_sweep_policies q WHERE q.organization_id=p.organization_id AND q.source_wallet_id=p.source_wallet_id) RETURNING p.document,p.created_by,floor(extract(epoch FROM clock_timestamp())/p.interval_seconds)::bigint AS slot").bind(org).bind(id).fetch_optional(&mut *tx).await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(0);
    };
    let input: Input =
        serde_json::from_str(&row.try_get::<String, _>("document")?).map_err(|_| internal())?;
    db::query("UPDATE native_sweep_proposals SET state='expired' WHERE organization_id=$1 AND state='pending' AND expires_at<=clock_timestamp()").bind(org).execute(&mut *tx).await?;
    if authority(&mut tx, org, row.try_get("created_by")?)
        .await
        .is_err()
    {
        tx.commit().await?;
        return Ok(0);
    }
    let held:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_sweep_proposals WHERE organization_id=$1 AND source_wallet_id=$2 AND state='pending') OR EXISTS(SELECT 1 FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$2 AND unsettled>0)").bind(org).bind(input.source_wallet_id).fetch_one(&mut *tx).await?;
    if held {
        tx.commit().await?;
        return Ok(0);
    }
    let (network, address, recipient, _) = parties(&mut tx, org, &input).await?;
    let observation:Option<(Uuid,String)>=db::query_as("SELECT o.id,o.document FROM native_wallet_observations o JOIN native_wallet_accounts a ON a.organization_id=o.organization_id AND a.id=o.wallet_id JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE o.organization_id=$1 AND o.wallet_id=$2 AND e.state='connected' AND o.observed_at>=clock_timestamp()-interval '2 minutes' AND o.observed_at<=clock_timestamp() ORDER BY o.observed_at DESC,o.id DESC LIMIT 1").bind(org).bind(input.source_wallet_id).fetch_optional(&mut *tx).await?;
    let Some((observation, raw)) = observation else {
        tx.commit().await?;
        return Ok(0);
    };
    let balance = observation_amount(&decode(&raw)?, &network, &address)?;
    let Some(amount) = amount(&input, &balance)? else {
        tx.commit().await?;
        return Ok(0);
    };
    let proposal = Uuid::new_v4();
    let transfer = transfers::Create {
        asset: None,
        fee_sponsorship_requested: input.fee_sponsorship_requested,
        wallet_id: input.source_wallet_id,
        merchant_reference: format!("sweep_{proposal}"),
        recipient,
        amount_raw: amount,
        max_fee_raw: input.max_fee_raw,
        source_token_account: input.source_token_account,
        destination_token_account: input.destination_token_account,
    };
    let raw = serde_json::to_string(&transfer).map_err(|_| internal())?;
    let review = crypto::hash(
        &json!({"policy_id":id,"input":transfer,"observation_id":observation}).to_string(),
    );
    let original = original_key(proposal);
    let request_sha = crypto::hash(&json!({"kind":"treasury","intent":transfer}).to_string());
    let changed=db::query("INSERT INTO native_sweep_proposals(id,organization_id,policy_id,source_wallet_id,observation_id,slot,input_document,input_sha256,review_sha256,idempotency_hash,request_sha256,expires_at) SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,LEAST(expires_at,clock_timestamp()+interval '5 minutes') FROM native_sweep_policies WHERE organization_id=$2 AND id=$3 ON CONFLICT(policy_id,slot) DO NOTHING").bind(proposal).bind(org).bind(id).bind(input.source_wallet_id).bind(observation).bind(row.try_get::<i64,_>("slot")?).bind(&raw).bind(crypto::hash(&raw)).bind(&review).bind(original).bind(request_sha).execute(&mut *tx).await?.rows_affected();
    if changed == 1 {
        event(&mut tx,org,"treasury_policy",proposal,"treasury.sweep_proposed",json!({"id":proposal,"policy_id":id,"amount_raw":transfer.amount_raw,"decimals":6,"customer_signature_required":true,"funds_moved":false})).await?;
    }
    tx.commit().await?;
    Ok(changed as usize)
}
fn original_key(id: Uuid) -> String {
    crypto::hash(&format!("native-sweep-proposal:{id}"))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    expected_review_sha256: String,
}
pub(super) async fn prepare(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    id: Uuid,
    body: Value,
) -> Result<Value> {
    let review: Review = parse(body)?;
    let row=db::query("SELECT x.input_document,x.review_sha256,x.transfer_id,p.document,(x.state='pending' AND x.expires_at>clock_timestamp() AND p.enabled AND p.expires_at>clock_timestamp() AND p.revision=(SELECT max(q.revision) FROM native_sweep_policies q WHERE q.organization_id=p.organization_id AND q.source_wallet_id=p.source_wallet_id)) AS eligible FROM native_sweep_proposals x JOIN native_sweep_policies p ON p.organization_id=x.organization_id AND p.id=x.policy_id WHERE x.organization_id=$1 AND x.id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    if row.try_get::<String, _>("review_sha256")? != review.expected_review_sha256 {
        return Err(conflict("review the exact sweep proposal"));
    }
    if let Some(original) = row.try_get::<Option<Uuid>, _>("transfer_id")? {
        return transfers::list(state, org, Some(original)).await;
    }
    if !row.try_get::<bool, _>("eligible")? {
        return Err(conflict("sweep proposal is closed or its policy changed"));
    }
    let input: transfers::Create =
        serde_json::from_str(&row.try_get::<String, _>("input_document")?)
            .map_err(|_| internal())?;
    let policy: Input =
        serde_json::from_str(&row.try_get::<String, _>("document")?).map_err(|_| internal())?;
    let (plan, wallet, balance, company_quote) = transfers::prepare(state, org, &input).await?;
    treasury::control(
        state,
        org,
        wallet["network"].as_str().ok_or_else(internal)?,
        &input.recipient,
    )
    .await?;
    let raw = observation_amount(
        &balance,
        wallet["network"].as_str().ok_or_else(internal)?,
        wallet["address"].as_str().ok_or_else(internal)?,
    )?;
    if amount(&policy, &raw)?.is_none_or(|v| cmp(&v, &input.amount_raw).is_lt()) {
        return Err(conflict(
            "fresh balance no longer meets the reviewed sweep policy",
        ));
    }
    let key = original_key(id);
    let sha = crypto::hash(&json!({"kind":"treasury","intent":input}).to_string());
    let transfer = transfers::admit_proposal(
        state,
        org,
        user,
        transfers::Admission {
            company_quote: company_quote.as_ref(),
            k: &key,
            request_sha: &sha,
            input: &input,
            kind: "treasury",
            plan: &plan,
            wallet: &wallet,
            balance: &balance,
        },
        id,
    )
    .await?;
    transfers::list(state, org, Some(transfer)).await
}
pub(super) async fn check_admission(
    conn: &mut PgConnection,
    org: Uuid,
    id: Uuid,
    input: &transfers::Create,
    k: &str,
    kind: &str,
) -> Result<()> {
    let row=db::query("SELECT x.input_document,x.idempotency_hash,x.request_sha256,p.created_by FROM native_sweep_proposals x JOIN native_sweep_policies p ON p.organization_id=x.organization_id AND p.id=x.policy_id WHERE x.organization_id=$1 AND x.id=$2 AND x.state='pending' AND x.expires_at>clock_timestamp() AND p.enabled AND p.expires_at>clock_timestamp() AND p.revision=(SELECT max(q.revision) FROM native_sweep_policies q WHERE q.organization_id=p.organization_id AND q.source_wallet_id=p.source_wallet_id) FOR UPDATE OF x").bind(org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(||conflict("sweep proposal is closed or its policy changed"))?;
    authority(conn, org, row.try_get("created_by")?).await?;
    if k != original_key(id)
        || k != row.try_get::<String, _>("idempotency_hash")?
        || row.try_get::<String, _>("request_sha256")?
            != crypto::hash(&json!({"kind":"treasury","intent":input}).to_string())
        || kind != "treasury"
        || decode(&row.try_get::<String, _>("input_document")?)?
            != serde_json::to_value(input).map_err(|_| internal())?
    {
        return Err(conflict("original sweep proposal cannot be replaced"));
    }
    Ok(())
}
pub(super) async fn link(
    conn: &mut PgConnection,
    org: Uuid,
    proposal: Uuid,
    transfer: Uuid,
) -> Result<()> {
    let changed=db::query("UPDATE native_sweep_proposals p SET state='prepared',transfer_id=$3 FROM native_transfers t WHERE p.organization_id=$1 AND p.id=$2 AND p.state='pending' AND t.organization_id=p.organization_id AND t.id=$3 AND t.wallet_id=p.source_wallet_id AND t.kind='treasury' AND t.idempotency_hash=p.idempotency_hash AND t.request_sha256=p.request_sha256").bind(org).bind(proposal).bind(transfer).execute(conn).await?.rows_affected();
    if changed != 1 {
        return Err(conflict("sweep proposal cannot be prepared twice"));
    }
    Ok(())
}
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::assert_storage;
