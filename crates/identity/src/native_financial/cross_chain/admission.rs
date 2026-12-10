//! One canonical Solana -> Base parent and its exact unsigned original burn.
//! All provider reads precede the transaction; no signing or broadcasting here.
use super::*;
use azums_providers::native::{
    self,
    cctp::{BurnEventContext, BurnEventKey, SolanaCctpBurnIntent},
};
use serde::Serialize;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Create {
    pub source_wallet_id: Uuid,
    pub destination_wallet_id: Uuid,
    pub merchant_reference: String,
    pub source_token_account: String,
    pub amount_raw: String,
    pub max_protocol_fee_raw: String,
    pub source_network_fee_budget_lamports: u64,
    pub source_event_rent_budget_lamports: u64,
    pub destination_fee_budget_wei: String,
    pub destination_fee_risk_acknowledged: bool,
}
impl Create {
    fn validate(&self) -> Result<u64> {
        canonical_amount(&self.amount_raw)?;
        let protocol = self
            .max_protocol_fee_raw
            .parse::<u64>()
            .map_err(|_| bad("exact maximum protocol fee required"))?;
        if protocol.to_string() != self.max_protocol_fee_raw
            || protocol >= self.amount_raw.parse::<u64>().map_err(|_| internal())?
        {
            return Err(bad("maximum protocol fee must be below original principal"));
        }
        native::solana_public(&self.source_token_account).map_err(bad)?;

        if text(&self.merchant_reference, 80)? != self.merchant_reference
            || self.source_wallet_id == self.destination_wallet_id
            || self.source_wallet_id.is_nil()
            || self.destination_wallet_id.is_nil()
        {
            return Err(bad(
                "two distinct customer wallets and an exact reference required",
            ));
        }
        native::solana_public(&self.source_token_account).map_err(bad)?;
        let fee = self
            .max_protocol_fee_raw
            .parse::<u64>()
            .map_err(|_| bad("exact protocol fee ceiling required"))?;
        if fee.to_string() != self.max_protocol_fee_raw
            || fee >= self.amount_raw.parse::<u64>().map_err(|_| internal())?
        {
            return Err(bad(
                "protocol fee must leave a positive destination obligation",
            ));
        }
        let source = self
            .source_network_fee_budget_lamports
            .checked_add(self.source_event_rent_budget_lamports)
            .ok_or_else(|| bad("source fee budget overflow"))?;
        let destination = self
            .destination_fee_budget_wei
            .parse::<u128>()
            .map_err(|_| bad("exact destination wei budget required"))?;
        if self.source_network_fee_budget_lamports == 0
            || self.source_network_fee_budget_lamports > 1_000_000
            || self.source_event_rent_budget_lamports == 0
            || source > 10_000_000
            || destination == 0
            || destination > 200_000_000_000_000_000
            || destination.to_string() != self.destination_fee_budget_wei
            || !self.destination_fee_risk_acknowledged
        {
            return Err(bad(
                "finite independent native budgets and destination fee acknowledgement required",
            ));
        }
        Ok(source)
    }
}
#[derive(Clone)]
struct Prepared {
    parent: Uuid,
    source_id: Uuid,
    source_wallet: Value,
    destination_wallet: Value,
    plan: transfers::Plan,
    source: Value,
    destination: Value,
    event_archive: String,
}
async fn prepare(state: &IdentityState, org: Uuid, input: &Create) -> Result<Prepared> {
    input.validate()?;
    let source_wallet = wallet_control(state, org, input.source_wallet_id).await?;
    let destination_wallet = wallet_control(state, org, input.destination_wallet_id).await?;
    if source_wallet["network"] != "solana_devnet"
        || destination_wallet["network"] != "base_sepolia"
    {
        return Err(bad(
            "this route requires customer Solana Devnet and Base Sepolia wallets",
        ));
    }
    let owner = source_wallet["address"].as_str().ok_or_else(internal)?;
    let recipient = destination_wallet["address"]
        .as_str()
        .ok_or_else(internal)?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let destination = rpc
        .preflight_base_cctp_destination(
            recipient,
            &input.amount_raw,
            &input.destination_fee_budget_wei,
        )
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "destination capacity could not be verified; nothing admitted",
            )
        })?;
    let event = BurnEventKey::generate().map_err(|_| internal())?;
    let original = rpc
        .prepare_solana_cctp_burn(&SolanaCctpBurnIntent {
            owner: owner.into(),
            source_token_account: input.source_token_account.clone(),
            message_event_account: event.public_address().map_err(|_| internal())?,
            base_mint_recipient: recipient.into(),
            base_destination_caller: recipient.into(),
            amount_raw: input.amount_raw.clone(),
            max_protocol_fee_raw: input.max_protocol_fee_raw.clone(),
            network_fee_budget_lamports: input.source_network_fee_budget_lamports,
            event_rent_budget_lamports: input.source_event_rent_budget_lamports,
        })
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "source capacity could not be verified; nothing admitted",
            )
        })?;
    destination
        .validate(
            recipient,
            &input.amount_raw,
            &input.destination_fee_budget_wei,
            now(),
        )
        .map_err(bad)?;
    original.validate(now()).map_err(bad)?;
    let parent = Uuid::new_v4();
    let source_id = Uuid::new_v4();
    let plan = transfers::Plan::CctpSolanaBurn(original.original_burn().clone());
    let context = BurnEventContext {
        environment: state.config.environment.clone(),
        organization_id: org,
        workflow_id: parent,
        source_transfer_id: source_id,
        unsigned_sha256: azums_providers::digest(&plan.unsigned()?),
    };
    let event_archive = serde_json::to_string(
        &event
            .archive(&original, &state.config.identity_key, &context, now())
            .map_err(bad)?,
    )
    .map_err(|_| internal())?;
    Ok(Prepared {
        parent,
        source_id,
        source_wallet,
        destination_wallet,
        plan,
        source: original.document().map_err(bad)?,
        destination: destination.document(),
        event_archive,
    })
}
fn amount<'a>(value: &'a Value, pointer: &str) -> Result<&'a str> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .ok_or_else(|| bad("exact bound provider capacity required"))
}
fn validate_prepared(input: &Create, p: &Prepared) -> Result<()> {
    for document in [&p.source, &p.destination] {
        let observed = document["observed_at_epoch"]
            .as_u64()
            .ok_or_else(|| bad("bound provider observation time required"))?;
        if observed > now() || now() - observed > 60 {
            return Err(conflict(
                "provider capacity expired; no authorization was created",
            ));
        }
    }
    let plan = match &p.plan {
        transfers::Plan::CctpSolanaBurn(v) => v,
        _ => return Err(internal()),
    };
    if p.source_wallet["network"] != "solana_devnet"
        || p.destination_wallet["network"] != "base_sepolia"
        || p.source_wallet["address"] != plan.owner
        || p.destination_wallet["address"]
            .as_str()
            .is_none_or(|a| !a.eq_ignore_ascii_case(&plan.base_mint_recipient))
        || plan
            .base_destination_caller
            .as_deref()
            .is_none_or(|a| !a.eq_ignore_ascii_case(&plan.base_mint_recipient))
        || plan.amount_raw != input.amount_raw
        || plan.max_protocol_fee_raw != input.max_protocol_fee_raw
        || plan.source_token_account != input.source_token_account
        || p.source["unsigned_sha256"] != azums_providers::digest(&p.plan.unsigned()?)
        || p.destination["network"] != "base_sepolia"
        || p.destination["owner"]
            .as_str()
            .is_none_or(|a| !a.eq_ignore_ascii_case(&plan.base_mint_recipient))
        || p.destination["amount_raw"] != input.amount_raw
        || p.destination["native_budget_wei"] != input.destination_fee_budget_wei
        || amount(&p.source, "/source_costs/network_fee_lamports")?
            .parse::<u64>()
            .map_err(|_| internal())?
            > input.source_network_fee_budget_lamports
        || amount(&p.source, "/source_costs/event_account_rent_lamports")?
            .parse::<u64>()
            .map_err(|_| internal())?
            > input.source_event_rent_budget_lamports
    {
        return Err(bad(
            "exact cross-chain provider capacity differs from the admitted intent",
        ));
    }
    Ok(())
}
async fn admit(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    k: &str,
    sha: &str,
    input: &Create,
    prepared: &Prepared,
) -> Result<Uuid> {
    let source_budget = input.validate()?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_cctp_workflows WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(k).fetch_optional(&mut *tx).await? {
        if original!=sha {return Err(conflict("original cross-chain intent differs"));}tx.commit().await?;return Ok(id);
    }
    new_work(&mut tx, state, org).await?;
    let role:Option<String>=db::query_scalar("SELECT m.role FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND u.email_verified AND u.mfa_cipher IS NOT NULL").bind(org).bind(user).fetch_optional(&mut *tx).await?;
    if role
        .as_ref()
        .is_none_or(|r| !permissions(r).contains(&"payouts:write"))
    {
        return Err(denied(
            "financial admission authorization is no longer active",
        ));
    }
    let policy=db::query("SELECT id,enabled,base_fee_estimates_acknowledged,recipients::text AS recipients_json,wallet_ids::text AS wallets_json,max_operation_raw::text AS max_operation,max_daily_raw::text AS max_daily,floor(extract(epoch FROM expires_at))::bigint AS expiry FROM native_transfer_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1 FOR UPDATE").bind(org).fetch_optional(&mut *tx).await?.ok_or_else(||denied("configure an explicit testnet transfer policy first"))?;
    if !policy.try_get::<bool, _>("enabled")?
        || !policy.try_get::<bool, _>("base_fee_estimates_acknowledged")?
    {
        return Err(denied(
            "active policy and Base fee estimate consent required",
        ));
    }
    let expiry = super::super::super::financial_model::expiry(
        now() as i64,
        now() as i64 + 300,
        policy.try_get("expiry")?,
        300,
    )
    .ok_or_else(|| denied("financial authorization window expired"))?;
    let recipient = prepared.destination_wallet["address"]
        .as_str()
        .ok_or_else(internal)?
        .to_ascii_lowercase();
    let owner = prepared.source_wallet["address"]
        .as_str()
        .ok_or_else(internal)?;
    let wallets = decode(&policy.try_get::<String, _>("wallets_json")?)?;
    let recipients = decode(&policy.try_get::<String, _>("recipients_json")?)?;
    if !wallets.as_array().is_some_and(|a| {
        a.contains(&json!(input.source_wallet_id))
            && a.contains(&json!(input.destination_wallet_id))
    }) || !recipients
        .as_array()
        .is_some_and(|a| a.contains(&json!(recipient)))
    {
        return Err(denied(
            "both wallets and destination must be in the approved policy",
        ));
    }
    compliance::check(&mut tx, org, input.source_wallet_id, &recipient).await?;
    compliance::check(&mut tx, org, input.destination_wallet_id, &recipient).await?;
    let caps:(bool,bool)=db::query_as("SELECT $2::numeric<=$3::numeric,COALESCE(sum(amount_raw),0)+$2::numeric<=$4::numeric FROM native_daily_principal_admissions WHERE organization_id=$1 AND created_at>=date_trunc('day',clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'").bind(org).bind(&input.amount_raw).bind(policy.try_get::<String,_>("max_operation")?).bind(policy.try_get::<String,_>("max_daily")?).fetch_one(&mut *tx).await?;
    if !caps.0 || !caps.1 {
        return Err(denied("native financial operation or daily limit exceeded"));
    }
    for (id, network, address) in [
        (input.source_wallet_id, "solana_devnet", owner),
        (
            input.destination_wallet_id,
            "base_sepolia",
            recipient.as_str(),
        ),
    ] {
        let connected:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.id=$1 AND a.organization_id=$2 AND e.state='connected' AND a.network=$3 AND CASE WHEN $3='base_sepolia' THEN lower(a.address)=lower($4) ELSE a.address=$4 END AND a.environment='staging' FOR UPDATE OF a,e)").bind(id).bind(org).bind(network).bind(address).fetch_one(&mut *tx).await?;
        if !connected {
            return Err(denied("customer wallet requires review"));
        }
    }
    let source_balance = amount(
        &prepared.source,
        "/source_snapshot/source_token_balance_raw",
    )?;
    let source_native = amount(&prepared.source, "/source_snapshot/payer_lamports_raw")?;
    let destination_native = amount(&prepared.destination, "/native_balance_wei")?;
    let covers:bool=db::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$2 AND unsettled>0) AND COALESCE((SELECT sum(native_raw) FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$3),0)+$4::numeric<=$5::numeric AND $6::numeric>=$7::numeric AND $8::numeric>=$9::numeric").bind(org).bind(input.source_wallet_id).bind(input.destination_wallet_id).bind(&input.destination_fee_budget_wei).bind(destination_native).bind(source_balance).bind(&input.amount_raw).bind(source_native).bind(source_budget.to_string()).fetch_one(&mut *tx).await?;
    if !covers {
        return Err(denied(
            "fresh balances do not cover independent original reservations",
        ));
    }
    validate_prepared(input, prepared)?;
    // Revalidate the provider-bound projection after the tenant lock and all awaits.
    let plan = match &prepared.plan {
        transfers::Plan::CctpSolanaBurn(p) => p,
        _ => return Err(internal()),
    };
    if plan.owner != owner
        || !plan.base_mint_recipient.eq_ignore_ascii_case(&recipient)
        || plan
            .base_destination_caller
            .as_deref()
            .is_none_or(|v| !v.eq_ignore_ascii_case(&recipient))
        || plan.amount_raw != input.amount_raw
        || plan.max_protocol_fee_raw != input.max_protocol_fee_raw
        || plan.source_token_account != input.source_token_account
    {
        return Err(bad("original burn differs from approved intent"));
    }
    for evidence in [&prepared.source, &prepared.destination] {
        let observed = evidence["observed_at_epoch"]
            .as_u64()
            .ok_or_else(internal)?;
        if now() < observed || now() - observed > 60 {
            return Err(conflict("original preparation expired; nothing admitted"));
        }
    }
    let policy_id: Uuid = policy.try_get("id")?;
    db::query("INSERT INTO native_cctp_workflows(id,organization_id,environment,source_wallet_id,destination_wallet_id,source_network,destination_network,merchant_reference,amount_raw,max_protocol_fee_raw,source_fee_budget_raw,destination_fee_budget_raw,policy_id,created_by,idempotency_hash,request_sha256,created_at,source_authorization_expires_at) VALUES($1,$2,'staging',$3,$4,'solana_devnet','base_sepolia',$5,$6::numeric,$7::numeric,$8::numeric,$9::numeric,$10,$11,$12,$13,to_timestamp($14::bigint::double precision),to_timestamp($15::bigint::double precision))").bind(prepared.parent).bind(org).bind(input.source_wallet_id).bind(input.destination_wallet_id).bind(&input.merchant_reference).bind(&input.amount_raw).bind(&input.max_protocol_fee_raw).bind(source_budget.to_string()).bind(&input.destination_fee_budget_wei).bind(policy_id).bind(user).bind(k).bind(sha).bind(now() as i64).bind(expiry).execute(&mut *tx).await?;
    let unsigned = prepared.plan.unsigned()?;
    let document = serde_json::to_string(&prepared.plan).map_err(|_| internal())?;
    let sign=json!({"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","organizationId":prepared.source_wallet["child"],"timestampMs":(now()*1000).to_string(),"parameters":{"signWith":owner,"payload":native::hex(&unsigned),"encoding":"PAYLOAD_ENCODING_HEXADECIMAL","hashFunction":"HASH_FUNCTION_NOT_APPLICABLE"}}).to_string();
    db::query("INSERT INTO native_transfers(id,organization_id,wallet_id,created_by,kind,merchant_reference,network,recipient,amount_raw,max_fee_raw,policy_id,plan_document,unsigned_hex,customer_request,credential_id,idempotency_hash,request_sha256,state,created_at,expires_at,environment,plan_sha256,source_token_account,asset_balance_raw,native_balance_raw,cctp_workflow_id) VALUES($1,$2,$3,$4,'cctp_burn',$5,'solana_devnet',$6,0,$7::numeric,$8,$9,$10,$11,$12,$13,$14,'awaiting_signature',to_timestamp($15::bigint::double precision),to_timestamp($16::bigint::double precision),'staging',$17,$18,$19::numeric,$20::numeric,$21)").bind(prepared.source_id).bind(org).bind(input.source_wallet_id).bind(user).bind(format!("cctp-source-{}",prepared.parent)).bind(&recipient).bind(input.source_network_fee_budget_lamports.to_string()).bind(policy_id).bind(&document).bind(native::hex(&unsigned)).bind(sign).bind(prepared.source_wallet["credential_id"].as_str().ok_or_else(internal)?).bind(crypto::hash(&format!("cctp-source:{}",prepared.parent))).bind(sha).bind(now() as i64).bind(expiry).bind(crypto::hash(&document)).bind(&input.source_token_account).bind(source_balance).bind(source_native).bind(prepared.parent).execute(&mut *tx).await?;
    db::query("INSERT INTO native_cctp_event_archives(organization_id,workflow_id,source_transfer_id,unsigned_sha256,archive_document,archive_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(org).bind(prepared.parent).bind(prepared.source_id).bind(azums_providers::digest(&unsigned)).bind(&prepared.event_archive).bind(crypto::hash(&prepared.event_archive)).execute(&mut *tx).await?;
    let source = prepared.source.to_string();
    let destination = prepared.destination.to_string();
    db::query("INSERT INTO native_cctp_preparations(organization_id,workflow_id,source_transfer_id,network_fee_budget_lamports,event_rent_budget_lamports,source_document,source_sha256,destination_document,destination_sha256,destination_fee_risk_acknowledged) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,true)").bind(org).bind(prepared.parent).bind(prepared.source_id).bind(input.source_network_fee_budget_lamports as i64).bind(input.source_event_rent_budget_lamports as i64).bind(&source).bind(crypto::hash(&source)).bind(&destination).bind(crypto::hash(&destination)).execute(&mut *tx).await?;
    event(&mut tx,org,"cross_chain",prepared.parent,"cross_chain.awaiting_customer_signature",json!({"id":prepared.parent,"source_transfer_id":prepared.source_id,"amount_raw":input.amount_raw,"asset":"USDC","decimals":6,"destination_fee_risk_acknowledged":true,"testnet":true,"ledger_credit_created":false})).await?;
    tx.commit().await?;
    Ok(prepared.parent)
}
pub(in crate::native_financial) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
) -> Result<Value> {
    let input: Create = parse(body)?;
    input.validate()?;
    let k = key(h)?;
    let sha = crypto::hash(&serde_json::to_string(&input).map_err(|_| internal())?);
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_cctp_workflows WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&state.pool).await? {
        if original!=sha{return Err(conflict("original cross-chain intent differs"));}return list(state,org,Some(id)).await;
    }
    let prepared = prepare(state, org, &input).await?;
    let id = admit(state, org, user, &k, &sha, &input, &prepared).await?;
    list(state, org, Some(id)).await
}

#[cfg(test)]
pub(super) mod tests;
