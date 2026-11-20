//! Native admission, customer signatures and an irreversible dispatch fence.
//! Platform Turnkey credentials never authorize a customer signature.
use super::*;
use azums_providers::native::{
    self, VerifiedTransaction,
    usdc::{BaseUsdcTransfer, SolanaUsdcTransfer},
};
use data_encoding::BASE64;
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize)]
#[serde(
    tag = "network",
    content = "transfer",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(super) enum Plan {
    BaseSepolia(BaseUsdcTransfer),
    SolanaDevnet(SolanaUsdcTransfer),
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Signature {
    pub r: String,
    pub s: String,
    pub v: String,
}
impl Plan {
    fn unsigned(&self) -> Result<Vec<u8>> {
        match self {
            Self::BaseSepolia(v) => v.unsigned(),
            Self::SolanaDevnet(v) => v.message(),
        }
        .map_err(bad)
    }
    fn description(&self) -> Result<Value> {
        match self {
            Self::BaseSepolia(v) => v.description(),
            Self::SolanaDevnet(v) => v.description(),
        }
        .map_err(bad)
    }
    fn verified(&self, s: &Signature) -> Result<VerifiedTransaction> {
        match self {
            Self::BaseSepolia(v) => {
                let parity = if matches!(s.v.as_str(), "0" | "00" | "0x00" | "0x0" | "27" | "1b") {
                    0
                } else if matches!(s.v.as_str(), "1" | "01" | "0x01" | "0x1" | "28" | "1c") {
                    1
                } else {
                    return Err(bad("signature recovery parity invalid"));
                };
                v.verify_signature(&s.r, &s.s, parity).map_err(bad)
            }
            Self::SolanaDevnet(v) => {
                let mut bytes = native::unhex(&s.r).map_err(bad)?;
                bytes.extend(native::unhex(&s.s).map_err(bad)?);
                v.verify_signature(&bytes).map_err(bad)
            }
        }
    }
    async fn observe(
        &self,
        rpc: &azums_providers::alchemy::Alchemy,
        signed: &VerifiedTransaction,
    ) -> Result<Value> {
        let proof = match self {
            Self::BaseSepolia(v) => rpc.observe_base_usdc(v, signed).await,
            Self::SolanaDevnet(v) => rpc.observe_solana_usdc(v, signed).await,
        }
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "original transaction is not independently reconciled yet",
            )
        })?;
        Ok(proof.document())
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Create {
    pub wallet_id: Uuid,
    pub merchant_reference: String,
    pub recipient: String,
    pub amount_raw: String,
    pub max_fee_raw: String,
    pub source_token_account: Option<String>,
    pub destination_token_account: Option<String>,
}
pub(super) fn dispatch_enabled() -> bool {
    std::env::var("AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED").as_deref() == Ok("true")
}
pub(super) async fn list(state: &IdentityState, org: Uuid, id: Option<Uuid>) -> Result<Value> {
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'wallet_id',wallet_id,'kind',kind,'merchant_reference',merchant_reference,'network',network,'recipient',recipient,'asset','USDC','decimals',6,'amount_raw',amount_raw::text,'max_fee_raw',max_fee_raw::text,'fee_unit',CASE network WHEN 'base_sepolia' THEN 'wei' ELSE 'lamports' END,'state',state,'transaction_id',transaction_id,'signing_attempts',signing_attempts,'dispatch_attempts',dispatch_attempts,'created_at',created_at,'expires_at',expires_at,'testnet',true,'ledger_credit_created',false,'signing_activity_id',(SELECT a.activity_id FROM native_signing_activities a WHERE a.organization_id=native_transfers.organization_id AND a.transfer_id=native_transfers.id),'signing_status',(SELECT o.provider_status FROM native_signing_observations o WHERE o.organization_id=native_transfers.organization_id AND o.transfer_id=native_transfers.id ORDER BY o.recorded_at DESC,o.id DESC LIMIT 1))::text FROM native_transfers WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id DESC LIMIT 100")
 .bind(org).bind(id).fetch_all(&state.pool).await?;
    if id.is_some() && rows.is_empty() {
        return Err(missing());
    }
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"transfers":rows.iter().map(|s|decode(s)).collect::<Result<Vec<_>>>()?,"dispatch_enabled":dispatch_enabled(),"limit":100,"real_money_enabled":false}),
    )
}
pub(super) async fn prepare(
    state: &IdentityState,
    org: Uuid,
    input: &Create,
) -> Result<(Plan, Value, Value)> {
    canonical_amount(&input.amount_raw)?;
    text(&input.merchant_reference, 80)?;
    let max_fee = input
        .max_fee_raw
        .parse::<u128>()
        .map_err(|_| bad("exact native fee ceiling required"))?;
    if max_fee == 0 || max_fee.to_string() != input.max_fee_raw {
        return Err(bad("canonical native fee ceiling required"));
    }
    let wallet = wallet_control(state, org, input.wallet_id).await?;
    let network: Network =
        serde_json::from_value(wallet["network"].clone()).map_err(|_| internal())?;
    let sender = wallet["address"].as_str().ok_or_else(internal)?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let plan = match network {
        Network::BaseSepolia => {
            if input.source_token_account.is_some() || input.destination_token_account.is_some() {
                return Err(bad("Base uses EOA recipients"));
            };
            let p = rpc
                .prepare_base_usdc(sender, &input.recipient, &input.amount_raw)
                .await
                .map_err(|_| {
                    Error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "native USDC preparation unavailable",
                    )
                })?;
            let quote = p
                .gas_price_wei
                .parse::<u128>()
                .map_err(|_| internal())?
                .checked_mul(u128::from(p.gas_limit))
                .ok_or_else(internal)?;
            if quote > max_fee || max_fee > 200_000_000_000_000_000 {
                return Err(denied("native fee exceeds the approved ceiling"));
            };
            Plan::BaseSepolia(p)
        }
        Network::SolanaDevnet => {
            if max_fee > 1_000_000 {
                return Err(denied("native fee exceeds staging ceiling"));
            };
            let p = rpc
                .prepare_solana_usdc(
                    sender,
                    &input.recipient,
                    input
                        .source_token_account
                        .as_deref()
                        .ok_or_else(|| bad("existing source USDC token account required"))?,
                    input
                        .destination_token_account
                        .as_deref()
                        .ok_or_else(|| bad("existing recipient USDC token account required"))?,
                    &input.amount_raw,
                )
                .await
                .map_err(|_| {
                    Error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "native USDC token accounts could not be verified",
                    )
                })?;
            let fee = rpc
                .read(
                    network,
                    "getFeeForMessage",
                    json!([BASE64.encode(&p.message().map_err(bad)?),{"commitment":"finalized"}]),
                )
                .await
                .map_err(|_| internal())?;
            if fee["value"]
                .as_u64()
                .is_none_or(|v| u128::from(v) > max_fee)
            {
                return Err(denied("native fee exceeds the approved ceiling"));
            };
            Plan::SolanaDevnet(p)
        }
    };
    let balance = rpc.wallet_balances(network, sender).await.map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "fresh exact balances required for admission",
        )
    })?;
    Ok((plan, wallet, balance))
}
pub(super) struct Admission<'a> {
    pub k: &'a str,
    pub request_sha: &'a str,
    pub input: &'a Create,
    pub kind: &'a str,
    pub plan: &'a Plan,
    pub wallet: &'a Value,
    pub balance: &'a Value,
}
pub(super) async fn admit(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    admission: Admission<'_>,
) -> Result<Uuid> {
    let Admission {
        k,
        request_sha,
        input,
        kind,
        plan,
        wallet,
        balance,
    } = admission;
    canonical_amount(&input.amount_raw)?;
    let description = plan.description()?;
    if !matches!(kind, "payout" | "treasury" | "batch_item")
        || description["network"] != wallet["network"]
        || description["sender"] != wallet["address"]
        || description["recipient"].as_str().is_none_or(|v| {
            if wallet["network"] == "base_sepolia" {
                !v.eq_ignore_ascii_case(&input.recipient)
            } else {
                v != input.recipient
            }
        })
        || description["amount_raw"] != input.amount_raw
    {
        return Err(bad("exact admitted intent differs from the native message"));
    }
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((id,sha))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_transfers WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(k).fetch_optional(&mut *tx).await?{if sha!=request_sha{return Err(conflict("original native transfer intent differs"))};tx.commit().await?;return Ok(id)}
    new_work(&mut tx, state, org).await?;
    let batch:Option<(Uuid,String)>=db::query_as("SELECT batch_id,request_sha256 FROM native_batch_items WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(k).fetch_optional(&mut *tx).await?;
    if batch
        .as_ref()
        .is_some_and(|(_, original)| kind != "batch_item" || original != request_sha)
    {
        return Err(conflict("original batch child cannot be replaced"));
    }
    if kind == "batch_item" && batch.is_none() {
        return Err(missing());
    }
    let p=db::query("SELECT *,recipients::text AS recipients_json,wallet_ids::text AS wallets_json,max_operation_raw::text AS max_operation,max_daily_raw::text AS max_daily,floor(extract(epoch FROM expires_at))::bigint AS expiry FROM native_transfer_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1 FOR UPDATE").bind(org).fetch_optional(&mut *tx).await?.ok_or_else(||denied("configure an explicit testnet transfer policy first"))?;
    if !p.try_get::<bool, _>("enabled")? {
        return Err(denied("native financial policy is paused"));
    }
    let recipients: Value = decode(&p.try_get::<String, _>("recipients_json")?)?;
    let wallets: Value = decode(&p.try_get::<String, _>("wallets_json")?)?;
    let network = wallet["network"].as_str().ok_or_else(internal)?;
    let recipient = if network == "base_sepolia" {
        input.recipient.to_ascii_lowercase()
    } else {
        input.recipient.clone()
    };
    if !wallets
        .as_array()
        .is_some_and(|v| v.contains(&json!(input.wallet_id)))
        || !recipients
            .as_array()
            .is_some_and(|v| v.contains(&json!(recipient)))
    {
        return Err(denied("wallet or recipient is outside the approved policy"));
    }
    let expiry = super::super::financial_model::expiry(
        now() as i64,
        now() as i64 + 300,
        p.try_get("expiry")?,
        300,
    )
    .ok_or_else(|| denied("financial authorization window expired"))?;
    let max_operation: String = p.try_get("max_operation")?;
    let max_daily: String = p.try_get("max_daily")?;
    let caps:(bool,bool)=db::query_as("SELECT $2::numeric<=$3::numeric,COALESCE(sum(amount_raw),0)+$2::numeric<=$4::numeric FROM native_transfers WHERE organization_id=$1 AND created_at>=date_trunc('day',clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC' AND state NOT IN ('cancelled_unsigned','expired_unsigned')")
 .bind(org).bind(&input.amount_raw).bind(max_operation).bind(max_daily).fetch_one(&mut *tx).await?;
    if !caps.0 || !caps.1 {
        return Err(denied("native financial operation or daily limit exceeded"));
    }
    let connected:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.id=$1 AND a.organization_id=$2 AND e.state='connected' AND a.network=$3 AND a.address=$4 AND a.environment='staging' FOR UPDATE OF a,e)").bind(input.wallet_id).bind(org).bind(network).bind(wallet["address"].as_str().ok_or_else(internal)?).fetch_one(&mut *tx).await?;
    if !connected {
        return Err(denied("customer wallet requires review"));
    }
    let balance_asset = |symbol: &str| -> Result<String> {
        balance["assets"]
            .as_array()
            .and_then(|v| v.iter().find(|a| a["symbol"] == symbol))
            .and_then(|a| a["raw"].as_str())
            .map(str::to_owned)
            .ok_or_else(internal)
    };
    let balances:(bool,bool)=db::query_as("SELECT COALESCE(sum(amount_raw),0)+$3::numeric<=$4::numeric,COALESCE(sum(max_fee_raw),0)+$5::numeric<=$6::numeric FROM native_transfers WHERE organization_id=$1 AND wallet_id=$2 AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized')")
 .bind(org).bind(input.wallet_id).bind(&input.amount_raw).bind(balance_asset("USDC")?).bind(&input.max_fee_raw).bind(balance_asset(if network=="base_sepolia"{"ETH"}else{"SOL"})?).fetch_one(&mut *tx).await?;
    if !balances.0 || !balances.1 {
        return Err(denied("fresh provider balances do not cover reservations"));
    }
    if let Plan::SolanaDevnet(p) = plan {
        let description = p.description().map_err(bad)?;
        let source_raw = description["source_balance_raw"]
            .as_str()
            .ok_or_else(internal)?;
        let covered: bool = db::query_scalar("SELECT COALESCE(sum(amount_raw),0)+$4::numeric<=$5::numeric FROM native_transfers WHERE organization_id=$1 AND wallet_id=$2 AND source_token_account=$3 AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized')")
            .bind(org).bind(input.wallet_id).bind(&input.source_token_account).bind(&input.amount_raw).bind(source_raw).fetch_one(&mut *tx).await?;
        if !covered {
            return Err(denied(
                "source token account does not cover retained reservations",
            ));
        }
    }
    let id = Uuid::new_v4();
    let unsigned = plan.unsigned()?;
    let sign=json!({"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","organizationId":wallet["child"],"timestampMs":(now()*1000).to_string(),"parameters":{"signWith":wallet["address"],"payload":native::hex(&unsigned),"encoding":"PAYLOAD_ENCODING_HEXADECIMAL","hashFunction":if network=="base_sepolia"{"HASH_FUNCTION_KECCAK256"}else{"HASH_FUNCTION_NOT_APPLICABLE"}}}).to_string();
    let nonce = match plan {
        Plan::BaseSepolia(p) => Some(i64::try_from(p.nonce).map_err(|_| internal())?),
        _ => None,
    };
    let plan_document = serde_json::to_string(plan).map_err(|_| internal())?;
    db::query("INSERT INTO native_transfers(id,organization_id,wallet_id,created_by,kind,merchant_reference,network,recipient,amount_raw,max_fee_raw,policy_id,plan_document,unsigned_hex,customer_request,credential_id,nonce,idempotency_hash,request_sha256,state,created_at,expires_at,environment,plan_sha256,source_token_account,asset_balance_raw,native_balance_raw,batch_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::numeric,$10::numeric,$11,$12,$13,$14,$15,$16,$17,$18,'awaiting_signature',to_timestamp($19::bigint::double precision),to_timestamp($20::bigint::double precision),'staging',$21,$22,$23::numeric,$24::numeric,$25)")
 .bind(id).bind(org).bind(input.wallet_id).bind(user).bind(kind).bind(&input.merchant_reference).bind(network).bind(&recipient).bind(&input.amount_raw).bind(&input.max_fee_raw).bind(p.try_get::<Uuid,_>("id")?).bind(&plan_document).bind(native::hex(&unsigned)).bind(sign).bind(wallet["credential_id"].as_str().ok_or_else(internal)?).bind(nonce).bind(k).bind(request_sha).bind(now() as i64).bind(expiry).bind(crypto::hash(&plan_document)).bind(&input.source_token_account).bind(balance_asset("USDC")?).bind(balance_asset(if network=="base_sepolia"{"ETH"}else{"SOL"})?).bind(batch.map(|(id,_)|id)).execute(&mut *tx).await?;
    event(&mut tx,org,"transfer",id,"transfer.awaiting_customer_signature",json!({"id":id,"kind":kind,"network":network,"amount_raw":input.amount_raw,"decimals":6,"testnet":true,"ledger_credit_created":false})).await?;
    tx.commit().await?;
    Ok(id)
}
pub(super) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
    kind: &str,
) -> Result<Value> {
    let input: Create = parse(body)?;
    let k = key(h)?;
    let sha = crypto::hash(&json!({"kind":kind,"intent":input}).to_string());
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_transfers WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&state.pool).await?{if original!=sha{return Err(conflict("original native transfer intent differs"))};return list(state,org,Some(id)).await}
    let (plan, wallet, balance) = prepare(state, org, &input).await?;
    let id = admit(
        state,
        org,
        user,
        Admission {
            k: &k,
            request_sha: &sha,
            input: &input,
            kind,
            plan: &plan,
            wallet: &wallet,
            balance: &balance,
        },
    )
    .await?;
    list(state, org, Some(id)).await
}
pub(super) async fn signing_request(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let r=db::query("SELECT state,customer_request,credential_id,plan_document,expires_at>clock_timestamp() AS valid FROM native_transfers WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    if r.try_get::<String, _>("state")? != "awaiting_signature" || !r.try_get::<bool, _>("valid")? {
        return Err(conflict("original signing authorization is not open"));
    }
    let plan: Plan =
        serde_json::from_str(&r.try_get::<String, _>("plan_document")?).map_err(|_| internal())?;
    Ok(
        json!({"id":id,"original_body":r.try_get::<String,_>("customer_request")?,"credential_id":r.try_get::<String,_>("credential_id")?,"intent":plan.description()?,"rp_id":"staging.getazums.com","requires_customer_passkey":true,"platform_can_sign":false}),
    )
}
pub(super) async fn accept_signature(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    signature: Signature,
) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    let row=db::query("SELECT state,plan_document,transaction_id FROM native_transfers WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let plan: Plan = serde_json::from_str(&row.try_get::<String, _>("plan_document")?)
        .map_err(|_| internal())?;
    let signed = plan.verified(&signature)?;
    if let Some(original) = row.try_get::<Option<String>, _>("transaction_id")? {
        if original != signed.id() {
            return Err(conflict("original native signature cannot be replaced"));
        };
        tx.commit().await?;
        return list(state, org, Some(id)).await;
    }
    if !matches!(
        row.try_get::<String, _>("state")?.as_str(),
        "awaiting_signature" | "signing" | "signing_unknown"
    ) {
        return Err(conflict(
            "original signature cannot be attached in this state",
        ));
    }
    let raw = serde_json::to_vec(&signature).map_err(|_| internal())?;
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("native-signature:{org}:{id}"),
        &raw,
    )
    .map_err(|_| internal())?;
    db::query("UPDATE native_transfers SET state='signed',signature_cipher=$3,transaction_id=$4,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(cipher).bind(signed.id()).execute(&mut *tx).await?;
    tx.commit().await?;
    list(state, org, Some(id)).await
}
pub(super) async fn sign(state: &IdentityState, org: Uuid, id: Uuid, body: Value) -> Result<Value> {
    let assertion: azums_providers::passkey::Assertion = parse(body)?;
    let mut tx = state.pool.begin().await?;
    new_work(&mut tx, state, org).await?;
    let r=db::query("SELECT wallet_id,state,customer_request,credential_id,expires_at>clock_timestamp() AS valid FROM native_transfers WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if r.try_get::<String, _>("state")? != "awaiting_signature" || !r.try_get::<bool, _>("valid")? {
        return Err(conflict(
            "original signing attempt is closed; reconcile it instead",
        ));
    }
    let original: String = r.try_get("customer_request")?;
    let credential: String = r.try_get("credential_id")?;
    assertion
        .validate(
            original.as_bytes(),
            &state.config.browser_origin,
            "staging.getazums.com",
            &credential,
        )
        .map_err(bad)?;
    let wallet: Uuid = r.try_get("wallet_id")?;
    db::query("UPDATE native_transfers SET state='signing',signing_attempts=1,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND signing_attempts=0").bind(org).bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    if wallet_control(state, org, wallet).await.is_err() {
        db::query("UPDATE native_transfers SET state='signing_unknown' WHERE organization_id=$1 AND id=$2 AND state='signing'").bind(org).bind(id).execute(&state.pool).await?;
        return Err(denied(
            "customer control requires review; signing attempt stays closed",
        ));
    }
    let result = azums_providers::passkey::submit_customer_assertion(
        &state.config.environment,
        original.as_bytes(),
        &assertion,
    )
    .await;
    let result = result.ok();
    if let Some(value) = result.as_ref()
        && let Ok(retained) = signing::retain(state, org, id, value.clone()).await
        && retained["transfers"][0]["state"] == "signed"
    {
        return Ok(retained);
    }
    let signature = result.and_then(|v| {
        if v["activity"]["status"] == "ACTIVITY_STATUS_COMPLETED" {
            v.pointer("/activity/result/signRawPayloadResult")
                .and_then(|v| serde_json::from_value::<Signature>(v.clone()).ok())
        } else {
            None
        }
    });
    if let Some(signature) = signature
        && let Ok(v) = accept_signature(state, org, id, signature).await
    {
        return Ok(v);
    }
    db::query("UPDATE native_transfers SET state='signing_unknown',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='signing'").bind(org).bind(id).execute(&state.pool).await?;
    Err(conflict(
        "customer signing result is uncertain; do not repeat the signing request",
    ))
}
async fn signed_plan(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<(Plan, VerifiedTransaction, Uuid)> {
    let r=db::query("SELECT plan_document,signature_cipher,wallet_id FROM native_transfers WHERE organization_id=$1 AND id=$2 AND signature_cipher IS NOT NULL").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let plan: Plan =
        serde_json::from_str(&r.try_get::<String, _>("plan_document")?).map_err(|_| internal())?;
    let raw = crypto::unseal(
        &state.config.identity_key,
        &format!("native-signature:{org}:{id}"),
        &r.try_get::<Vec<u8>, _>("signature_cipher")?,
    )
    .map_err(|_| internal())?;
    let signature: Signature = serde_json::from_slice(&raw).map_err(|_| internal())?;
    let signed = plan.verified(&signature)?;
    Ok((plan, signed, r.try_get("wallet_id")?))
}
pub(super) async fn dispatch(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    if !dispatch_enabled() {
        return Err(denied(
            "native transfer execution requires separate operator activation",
        ));
    }
    let (plan, signed, wallet) = signed_plan(state, org, id).await?;
    let kind: String =
        db::query_scalar("SELECT kind FROM native_transfers WHERE organization_id=$1 AND id=$2")
            .bind(org)
            .bind(id)
            .fetch_one(&state.pool)
            .await?;
    if kind == "treasury" {
        treasury::control(
            state,
            org,
            plan.description()?["network"]
                .as_str()
                .ok_or_else(internal)?,
            plan.description()?["recipient"]
                .as_str()
                .ok_or_else(internal)?,
        )
        .await?;
    }
    let control = wallet_control(state, org, wallet).await?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let network = signed.network();
    let balance = rpc
        .wallet_balances(network, control["address"].as_str().ok_or_else(internal)?)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "fresh balances unavailable; nothing submitted",
            )
        })?;
    let description = plan.description()?;
    // Recheck actual source identity, decimals, network, balance and fee quote
    // immediately before the dispatch fence. No replacement message is signed.
    let fee: u128 =
        match &plan {
            Plan::BaseSepolia(p) => {
                let fresh = rpc
                    .prepare_base_usdc(&p.sender, &p.recipient, &p.amount_raw)
                    .await
                    .map_err(|_| {
                        Error(
                            StatusCode::SERVICE_UNAVAILABLE,
                            "source could not be reverified; nothing submitted",
                        )
                    })?;
                if fresh.nonce != p.nonce {
                    return Err(conflict(
                        "source nonce changed; reconcile the original transaction",
                    ));
                }
                p.gas_price_wei
                    .parse::<u128>()
                    .map_err(|_| internal())?
                    .checked_mul(u128::from(p.gas_limit))
                    .ok_or_else(internal)?
            }
            Plan::SolanaDevnet(_) => {
                rpc.prepare_solana_usdc(
                    description["sender"].as_str().ok_or_else(internal)?,
                    description["recipient"].as_str().ok_or_else(internal)?,
                    description["source_token_account"]
                        .as_str()
                        .ok_or_else(internal)?,
                    description["destination_token_account"]
                        .as_str()
                        .ok_or_else(internal)?,
                    description["amount_raw"].as_str().ok_or_else(internal)?,
                )
                .await
                .map_err(|_| {
                    Error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "token accounts could not be reverified; nothing submitted",
                    )
                })?;
                let v = rpc
                    .read(
                        network,
                        "getFeeForMessage",
                        json!([BASE64.encode(&plan.unsigned()?),{"commitment":"finalized"}]),
                    )
                    .await
                    .map_err(|_| internal())?;
                u128::from(v["value"].as_u64().ok_or_else(|| {
                    conflict("original Solana message expired or fee unavailable")
                })?)
            }
        };
    let raw = |symbol: &str| -> Result<&str> {
        balance["assets"]
            .as_array()
            .and_then(|v| v.iter().find(|v| v["symbol"] == symbol))
            .and_then(|v| v["raw"].as_str())
            .ok_or_else(internal)
    };
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    new_work(&mut tx, state, org).await?;
    let covered: bool=db::query_scalar("SELECT amount_raw<=$3::numeric AND max_fee_raw<=$4::numeric AND $5::numeric<=max_fee_raw FROM native_transfers WHERE organization_id=$1 AND id=$2")
        .bind(org).bind(id).bind(raw("USDC")?).bind(raw(if network==Network::BaseSepolia{"ETH"}else{"SOL"})?).bind(fee.to_string()).fetch_one(&mut *tx).await?;
    if !covered {
        return Err(denied(
            "fresh balances or fee no longer cover the original intent",
        ));
    }
    let admitted:Option<Uuid>=db::query_scalar("UPDATE native_transfers t SET state='dispatching',dispatch_attempts=1,updated_at=clock_timestamp() WHERE t.organization_id=$1 AND t.id=$2 AND t.state='signed' AND t.dispatch_attempts=0 AND t.expires_at>clock_timestamp() AND EXISTS(SELECT 1 FROM native_transfer_policies p WHERE p.id=t.policy_id AND p.enabled AND p.expires_at>clock_timestamp() AND p.revision=(SELECT max(revision) FROM native_transfer_policies WHERE organization_id=$1)) AND EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.id=t.wallet_id AND e.state='connected') RETURNING t.id").bind(org).bind(id).fetch_optional(&mut *tx).await?;
    if admitted.is_none() {
        return Err(conflict(
            "original dispatch is closed, expired or held by policy",
        ));
    };
    tx.commit().await?;
    // Persist before any possible external economic effect. Every reply is still
    // uncertain until an independent read verifies the original signed transaction.
    let _result = native_wallets::alchemy(&state.config)?
        .submit_verified(signed.network(), &signed)
        .await;
    db::query("UPDATE native_transfers SET state='unknown_outcome',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='dispatching'").bind(org).bind(id).execute(&state.pool).await?;
    list(state, org, Some(id)).await
}
pub(super) async fn reconcile(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let (plan, signed, _) = signed_plan(state, org, id).await?;
    let value = plan
        .observe(&native_wallets::alchemy(&state.config)?, &signed)
        .await?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let row = db::query(
        "SELECT state FROM native_transfers WHERE organization_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(org)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if row.try_get::<String, _>("state")? != "finalized" {
        db::query("UPDATE native_transfers SET state='finalized',finalized_evidence=$3,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(value.to_string()).execute(&mut *tx).await?;
        event(
            &mut tx,
            org,
            "transfer",
            id,
            "transfer.finalized_testnet",
            value,
        )
        .await?;
        db::query("INSERT INTO native_usage_events(id,organization_id,source_kind,source_id,service) SELECT $1,$2,'transfer',id,kind FROM native_transfers WHERE organization_id=$2 AND id=$3 ON CONFLICT DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    list(state, org, Some(id)).await
}
pub(super) async fn cancel_unsigned(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let changed=db::query("UPDATE native_transfers SET state='cancelled_unsigned',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='awaiting_signature' AND signing_attempts=0 AND signature_cipher IS NULL AND dispatch_attempts=0").bind(org).bind(id).execute(&state.pool).await?.rows_affected();
    if changed != 1 {
        return Err(conflict(
            "signed or uncertain original transfers cannot be cancelled or released",
        ));
    };
    list(state, org, Some(id)).await
}
pub(crate) async fn tick(state: &IdentityState) -> Result<usize> {
    if !enabled(&state.config) {
        return Ok(0);
    }
    db::query("UPDATE native_transfers SET state='expired_unsigned',updated_at=clock_timestamp() WHERE state='awaiting_signature' AND expires_at<=clock_timestamp() AND signing_attempts=0 AND signature_cipher IS NULL AND dispatch_attempts=0").execute(&state.pool).await?;
    db::query("UPDATE native_transfers SET state=CASE state WHEN 'signing' THEN 'signing_unknown' ELSE 'unknown_outcome' END,updated_at=clock_timestamp() WHERE state IN ('signing','dispatching') AND updated_at<clock_timestamp()-interval '90 seconds'").execute(&state.pool).await?;
    let row:Option<(Uuid,Uuid)>=db::query_as("WITH due AS(SELECT id FROM native_transfers WHERE state IN ('signed','unknown_outcome') AND signature_cipher IS NOT NULL AND updated_at<clock_timestamp()-interval '1 minute' ORDER BY updated_at,id FOR UPDATE SKIP LOCKED LIMIT 1) UPDATE native_transfers t SET updated_at=clock_timestamp() FROM due WHERE t.id=due.id RETURNING t.organization_id,t.id").fetch_optional(&state.pool).await?;
    let Some((org, id)) = row else { return Ok(0) };
    let observed = tokio::time::timeout(
        std::time::Duration::from_secs(25),
        reconcile(state, org, id),
    )
    .await;
    // Missing final evidence is a pending original, never failure or retry permission.
    if matches!(observed, Ok(Ok(_))) {
        Ok(1)
    } else {
        Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "original reconciliation deferred",
        ))
    }
}
