//! Native admission, customer signatures and an irreversible dispatch fence.
//! Platform Turnkey credentials never authorize a customer signature.
use super::*;
use azums_providers::native::{
    self, VerifiedTransaction,
    cctp::{RetainedBaseCall, SolanaCctpBurn},
    usdc::{BaseUsdcTransfer, SolanaUsdcTransfer, UsdcObservation},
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
    CctpSolanaBurn(SolanaCctpBurn),
    CctpBaseCall(RetainedBaseCall),
    BaseSponsored(azums_providers::native::paymaster::SponsoredUsdcOperation),
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Signature {
    pub r: String,
    pub s: String,
    pub v: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_payer_signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_account_signature: Option<String>,
}
impl Plan {
    pub(super) fn unsigned(&self) -> Result<Vec<u8>> {
        match self {
            Self::BaseSepolia(v) => v.unsigned(),
            Self::SolanaDevnet(v) => v.message(),
            Self::CctpSolanaBurn(v) => v.message(),
            Self::CctpBaseCall(v) => v.unsigned(),
            Self::BaseSponsored(v) => v.customer_signing_preimage(),
        }
        .map_err(bad)
    }
    pub(super) fn description(&self) -> Result<Value> {
        match self {
            Self::BaseSepolia(v) => v.description(),
            Self::SolanaDevnet(v) => v.description(),
            Self::CctpSolanaBurn(v) => {
                let mut d = v.document().map_err(bad)?;
                d["sender"] = json!(v.owner);
                d["recipient"] = json!(v.base_mint_recipient);
                return Ok(d);
            }
            Self::CctpBaseCall(v) => v.description(),
            Self::BaseSponsored(v) => return base_sponsorship::description(v),
        }
        .map_err(bad)
    }
    pub(super) fn verified(&self, s: &Signature) -> Result<VerifiedTransaction> {
        if s.event_account_signature.is_some() && !matches!(self, Self::CctpSolanaBurn(_)) {
            return Err(bad(
                "event signatures belong only to the original CCTP source burn",
            ));
        }
        match self {
            Self::BaseSponsored(_) => {
                Err(conflict("UserOperation is not a raw native transaction"))
            }
            Self::BaseSepolia(v) => {
                if s.fee_payer_signature.is_some() {
                    return Err(bad("Base EOA cannot use a Solana fee signature"));
                }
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
                if let Some(fee) = &s.fee_payer_signature {
                    v.verify_sponsored_signatures(&bytes, &native::unhex(fee).map_err(bad)?)
                        .map_err(bad)
                } else {
                    v.verify_signature(&bytes).map_err(bad)
                }
            }
            Self::CctpSolanaBurn(v) => {
                if s.fee_payer_signature.is_some() {
                    return Err(bad("CCTP event signer is not a fee payer"));
                }
                let mut customer = native::unhex(&s.r).map_err(bad)?;
                customer.extend(native::unhex(&s.s).map_err(bad)?);
                let event = native::unhex(
                    s.event_account_signature
                        .as_deref()
                        .ok_or_else(|| conflict("original event signature requires recovery"))?,
                )
                .map_err(bad)?;
                v.verify_signatures(&customer, &event).map_err(bad)
            }
            Self::CctpBaseCall(v) => {
                if s.fee_payer_signature.is_some() {
                    return Err(bad("Base CCTP requires its original EOA signature"));
                }
                v.verify_signature(&s.r, &s.s, parity(&s.v)?).map_err(bad)
            }
        }
    }
    async fn observe(
        &self,
        rpc: &azums_providers::alchemy::Alchemy,
        signed: &VerifiedTransaction,
    ) -> Result<UsdcObservation> {
        let proof = match self {
            Self::BaseSepolia(v) => rpc.observe_base_usdc(v, signed).await,
            Self::SolanaDevnet(v) => rpc.observe_solana_usdc(v, signed).await,
            Self::CctpSolanaBurn(_) | Self::CctpBaseCall(_) | Self::BaseSponsored(_) => {
                return Err(conflict(
                    "cross-chain finality must be accepted with its parent",
                ));
            }
        }
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "original transaction is not independently reconciled yet",
            )
        })?;
        Ok(proof)
    }
}
fn parity(v: &str) -> Result<u8> {
    match v {
        "0" | "00" | "0x00" | "0x0" | "27" | "1b" => Ok(0),
        "1" | "01" | "0x01" | "0x1" | "28" | "1c" => Ok(1),
        _ => Err(bad("signature recovery parity invalid")),
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Create {
    pub wallet_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<assets::SolanaAsset>,
    pub merchant_reference: String,
    pub recipient: String,
    pub amount_raw: String,
    pub max_fee_raw: String,
    pub source_token_account: Option<String>,
    pub destination_token_account: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub fee_sponsorship_requested: bool,
}
pub(super) fn is_false(value: &bool) -> bool {
    !*value
}
pub(super) fn dispatch_enabled() -> bool {
    #[cfg(test)]
    if crate::local_financial_system::active() {
        return crate::local_financial_system::execution_enabled();
    }
    std::env::var("AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED").as_deref() == Ok("true")
}
fn base_budget(plan: &BaseUsdcTransfer) -> Result<u128> {
    let quote = plan
        .fee_quote
        .as_ref()
        .ok_or_else(|| conflict("complete Base fee quote required"))?;
    quote.validate(plan, now()).map_err(bad)?;
    quote
        .total()
        .parse()
        .map_err(|_| bad("bounded complete Base fee quote required"))
}
pub(super) async fn list(state: &IdentityState, org: Uuid, id: Option<Uuid>) -> Result<Value> {
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',id,'wallet_id',wallet_id,'kind',kind,'merchant_reference',merchant_reference,'network',network,'recipient',recipient,'asset',asset,'decimals',6,'amount_raw',amount_raw::text,'max_fee_raw',max_fee_raw::text,'fee_unit',CASE network WHEN 'base_sepolia' THEN 'wei' ELSE 'lamports' END,'state',state,'execution_outcome',finalized_evidence::jsonb->'execution_outcome','network_fee',native_network_fee(organization_id,id),'transaction_id',native_public_transaction_id(native_transfers),'execution_model',CASE WHEN base_smart_account_id IS NULL THEN 'native_transaction' ELSE 'user_operation' END,'smart_account_id',base_smart_account_id,'user_operation_hash',CASE WHEN base_smart_account_id IS NOT NULL THEN COALESCE(transaction_id,(SELECT q.quote_document::jsonb->>'user_operation_hash' FROM native_base_paymaster_quotes q WHERE q.organization_id=native_transfers.organization_id AND q.transfer_id=native_transfers.id)) ELSE NULL END,'signing_attempts',signing_attempts,'dispatch_attempts',dispatch_attempts,'fee_sponsored',company_fee_payer IS NOT NULL OR base_smart_account_id IS NOT NULL,'customer_signature_retained',(base_smart_account_id IS NOT NULL AND signature_cipher IS NOT NULL) OR EXISTS(SELECT 1 FROM native_company_fee_customer_proofs c WHERE c.organization_id=native_transfers.organization_id AND c.transfer_id=native_transfers.id),'created_at',created_at,'expires_at',expires_at,'testnet',true,'ledger_credit_created',false,'signing_activity_id',(SELECT a.activity_id FROM native_signing_activities a WHERE a.organization_id=native_transfers.organization_id AND a.transfer_id=native_transfers.id),'signing_status',(SELECT o.provider_status FROM native_signing_observations o WHERE o.organization_id=native_transfers.organization_id AND o.transfer_id=native_transfers.id ORDER BY o.recorded_at DESC,o.id DESC LIMIT 1))::text FROM native_transfers WHERE organization_id=$1 AND cctp_workflow_id IS NULL AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id DESC LIMIT 100")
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
) -> Result<(Plan, Value, Value, Option<sponsorship::FeeQuote>)> {
    canonical_amount(&input.amount_raw)?;
    let asset = assets::selected(input.asset);
    assets::admit(state, org, asset).await?;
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
    #[cfg(test)]
    crate::local_financial_system::screening::prepare(
        state,
        org,
        input.wallet_id,
        network.name(),
        &input.recipient,
        asset.symbol(),
        &input.amount_raw,
        &input.merchant_reference,
    )
    .await?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let mut company_quote = None;
    let plan = match network {
        Network::BaseSepolia => {
            if asset.local_only() {
                return Err(bad("test USDT is only available on isolated Solana"));
            }
            if input.fee_sponsorship_requested {
                return Err(denied(
                    "Base gas sponsorship requires an approved smart-account paymaster workflow",
                ));
            }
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
            let quote = base_budget(&p)?;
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
                .prepare_solana_token(
                    asset,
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
            let p = if input.fee_sponsorship_requested {
                let (sponsored, quote) =
                    sponsorship::quote(state, org, p, &input.max_fee_raw).await?;
                company_quote = Some(quote);
                sponsored
            } else {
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
                p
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
    Ok((plan, wallet, balance, company_quote))
}
pub(super) struct Admission<'a> {
    pub k: &'a str,
    pub request_sha: &'a str,
    pub input: &'a Create,
    pub kind: &'a str,
    pub plan: &'a Plan,
    pub wallet: &'a Value,
    pub balance: &'a Value,
    pub company_quote: Option<&'a sponsorship::FeeQuote>,
}
pub(super) async fn admit(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    admission: Admission<'_>,
) -> Result<Uuid> {
    admit_inner(state, org, user, admission, None).await
}
pub(super) async fn admit_proposal(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    admission: Admission<'_>,
    proposal: Uuid,
) -> Result<Uuid> {
    admit_inner(state, org, user, admission, Some(proposal)).await
}
async fn admit_inner(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    admission: Admission<'_>,
    proposal: Option<Uuid>,
) -> Result<Uuid> {
    let Admission {
        k,
        request_sha,
        input,
        kind,
        plan,
        wallet,
        balance,
        company_quote,
    } = admission;
    if !matches!(plan, Plan::BaseSepolia(_) | Plan::SolanaDevnet(_)) {
        return Err(bad("ordinary transfers cannot admit cross-chain legs"));
    }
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
    let asset = assets::selected(input.asset);
    assets::admit(state, org, asset).await?;
    if description["asset"] != asset.symbol() {
        return Err(bad("original asset differs from the prepared message"));
    }
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((id,sha))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM native_transfers WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(k).fetch_optional(&mut *tx).await?{if sha!=request_sha{return Err(conflict("original native transfer intent differs"))};tx.commit().await?;return Ok(id)}
    if let Some(id) = proposal {
        automated_sweeps::check_admission(&mut tx, org, id, input, k, kind).await?;
    }
    new_work(&mut tx, state, org).await?;
    let role:Option<String>=db::query_scalar("SELECT m.role FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND u.email_verified AND u.mfa_cipher IS NOT NULL").bind(org).bind(user).fetch_optional(&mut *tx).await?;
    if role.as_ref().is_none_or(|r| {
        !permissions(r).contains(&"payouts:write")
            || (kind == "treasury" && !permissions(r).contains(&"payouts:approve"))
    }) {
        return Err(denied(
            "financial admission authorization is no longer active",
        ));
    }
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
    if let Plan::BaseSepolia(plan) = plan {
        if !p.try_get::<bool, _>("base_fee_estimates_acknowledged")? {
            return Err(denied(
                "review Base L1 and operator fee estimates before new transfers",
            ));
        }
        let ceiling = input
            .max_fee_raw
            .parse::<u128>()
            .map_err(|_| bad("exact fee budget required"))?;
        if ceiling == 0
            || ceiling.to_string() != input.max_fee_raw
            || base_budget(plan)? > ceiling
            || ceiling > 200_000_000_000_000_000
        {
            return Err(denied("complete Base fee estimate exceeds reviewed budget"));
        }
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
    compliance::check(&mut tx, org, input.wallet_id, &recipient).await?;
    #[cfg(test)]
    crate::local_financial_system::screening::check(
        &mut tx,
        org,
        input.wallet_id,
        &recipient,
        asset.symbol(),
        &input.amount_raw,
    )
    .await?;
    let mut expiry = super::super::financial_model::expiry(
        now() as i64,
        now() as i64 + 300,
        p.try_get("expiry")?,
        300,
    )
    .ok_or_else(|| denied("financial authorization window expired"))?;
    let max_operation: String = p.try_get("max_operation")?;
    let max_daily: String = p.try_get("max_daily")?;
    let caps:(bool,bool)=db::query_as("SELECT $2::numeric<=$3::numeric,COALESCE(sum(amount_raw),0)+$2::numeric<=$4::numeric FROM native_daily_asset_admissions WHERE organization_id=$1 AND asset=$5 AND created_at>=date_trunc('day',clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'")
 .bind(org).bind(&input.amount_raw).bind(max_operation).bind(max_daily).bind(asset.symbol()).fetch_one(&mut *tx).await?;
    if !caps.0 || !caps.1 {
        return Err(denied("native financial operation or daily limit exceeded"));
    }
    let connected:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.id=$1 AND a.organization_id=$2 AND e.state='connected' AND a.network=$3 AND a.address=$4 AND a.environment='staging' FOR UPDATE OF a,e)").bind(input.wallet_id).bind(org).bind(network).bind(wallet["address"].as_str().ok_or_else(internal)?).fetch_one(&mut *tx).await?;
    if !connected {
        return Err(denied("customer wallet requires review"));
    }
    if network == "solana_devnet" {
        let unsettled:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$2 AND unsettled>0)").bind(org).bind(input.wallet_id).fetch_one(&mut *tx).await?;
        if unsettled {
            return Err(conflict(
                "reconcile the original Solana transfer before preparing another",
            ));
        }
    }
    let balance_asset = |symbol: &str| -> Result<String> {
        balance["assets"]
            .as_array()
            .and_then(|v| v.iter().find(|a| a["symbol"] == symbol))
            .and_then(|a| a["raw"].as_str())
            .map(str::to_owned)
            .ok_or_else(internal)
    };
    let sponsored = matches!(plan, Plan::SolanaDevnet(p) if p.fee_payer().is_some());
    if sponsored != input.fee_sponsorship_requested || sponsored != company_quote.is_some() {
        return Err(bad("exact company fee admission evidence required"));
    }
    let company = if let (Plan::SolanaDevnet(p), Some(quote)) = (plan, company_quote) {
        let admitted =
            sponsorship::admit(&mut tx, state, org, p, quote, &input.max_fee_raw, expiry).await?;
        expiry = admitted.expires();
        Some(admitted)
    } else {
        None
    };
    let balances:(bool,bool)=db::query_as("SELECT COALESCE((SELECT principal_raw FROM native_wallet_asset_liabilities WHERE organization_id=$1 AND wallet_id=$2 AND asset=$7),0)+$3::numeric<=$4::numeric,COALESCE((SELECT native_raw FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$2),0)+$5::numeric<=$6::numeric")
 .bind(org).bind(input.wallet_id).bind(&input.amount_raw).bind(balance_asset(asset.symbol())?).bind(if sponsored { "0" } else { &input.max_fee_raw }).bind(balance_asset(if network=="base_sepolia"{"ETH"}else{"SOL"})?).bind(asset.symbol()).fetch_one(&mut *tx).await?;
    if !balances.0 || !balances.1 {
        return Err(denied("fresh provider balances do not cover reservations"));
    }
    if let Plan::SolanaDevnet(p) = plan {
        let description = p.description().map_err(bad)?;
        let source_raw = description["source_balance_raw"]
            .as_str()
            .ok_or_else(internal)?;
        let covered: bool = db::query_scalar("SELECT COALESCE(sum(amount_raw),0)+$4::numeric<=$5::numeric FROM native_transfers WHERE organization_id=$1 AND wallet_id=$2 AND source_token_account=$3 AND state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed')")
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
    if let Some(nonce) = nonce {
        let retained:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND wallet_id=$2 AND nonce=$3 AND state NOT IN ('cancelled_unsigned','expired_unsigned'))").bind(org).bind(input.wallet_id).bind(nonce).fetch_one(&mut *tx).await?;
        if retained {
            return Err(conflict(
                "source nonce belongs to an original transfer; reconcile it first",
            ));
        }
    }
    let plan_document = serde_json::to_string(plan).map_err(|_| internal())?;
    db::query("INSERT INTO native_transfers(id,organization_id,wallet_id,created_by,kind,merchant_reference,network,recipient,amount_raw,max_fee_raw,policy_id,plan_document,unsigned_hex,customer_request,credential_id,nonce,idempotency_hash,request_sha256,state,created_at,expires_at,environment,plan_sha256,source_token_account,asset_balance_raw,native_balance_raw,batch_id,company_fee_approval_id,company_fee_payer,gas_policy_id,asset) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::numeric,$10::numeric,$11,$12,$13,$14,$15,$16,$17,$18,'awaiting_signature',to_timestamp($19::bigint::double precision),to_timestamp($20::bigint::double precision),'staging',$21,$22,$23::numeric,$24::numeric,$25,$26,$27,$28,$29)")
 .bind(id).bind(org).bind(input.wallet_id).bind(user).bind(kind).bind(&input.merchant_reference).bind(network).bind(&recipient).bind(&input.amount_raw).bind(&input.max_fee_raw).bind(p.try_get::<Uuid,_>("id")?).bind(&plan_document).bind(native::hex(&unsigned)).bind(sign).bind(wallet["credential_id"].as_str().ok_or_else(internal)?).bind(nonce).bind(k).bind(request_sha).bind(now() as i64).bind(expiry).bind(crypto::hash(&plan_document)).bind(&input.source_token_account).bind(balance_asset(asset.symbol())?).bind(balance_asset(if network=="base_sepolia"{"ETH"}else{"SOL"})?).bind(batch.map(|(id,_)|id)).bind(company.as_ref().map(|a|a.approval_id())).bind(company.as_ref().map(|a|a.fee_payer())).bind(company.as_ref().map(|a|a.policy_id())).bind(asset.symbol()).execute(&mut *tx).await?;
    if let Some(company) = &company {
        sponsorship::reserve(&mut tx, org, id, company).await?;
    }
    if let Some(proposal) = proposal {
        automated_sweeps::link(&mut tx, org, proposal, id).await?;
    }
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
    let (plan, wallet, balance, company_quote) = prepare(state, org, &input).await?;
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
            company_quote: company_quote.as_ref(),
        },
    )
    .await?;
    result(state, org, id).await
}
pub(super) async fn signing_request(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let r=db::query("SELECT t.state,t.customer_request,t.credential_id,t.plan_document,t.expires_at>clock_timestamp() AS valid,e.authorization_method,e.browser_public_key FROM native_transfers t JOIN native_wallet_accounts a ON a.organization_id=t.organization_id AND a.id=t.wallet_id JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE t.organization_id=$1 AND t.id=$2").bind(org).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    if r.try_get::<String, _>("state")? != "awaiting_signature" || !r.try_get::<bool, _>("valid")? {
        return Err(conflict("original signing authorization is not open"));
    }
    let plan: Plan =
        serde_json::from_str(&r.try_get::<String, _>("plan_document")?).map_err(|_| internal())?;
    let authorization_method: String = r.try_get("authorization_method")?;
    let browser_public_key: Option<String> = r.try_get("browser_public_key")?;
    if !matches!(authorization_method.as_str(), "passkey" | "browser_key")
        || authorization_method == "browser_key" && browser_public_key.is_none()
    {
        return Err(denied(
            "original wallet authorization method requires review",
        ));
    }
    Ok(
        json!({"id":id,"original_body":r.try_get::<String,_>("customer_request")?,"credential_id":r.try_get::<String,_>("credential_id")?,"intent":plan.description()?,"rp_id":"staging.getazums.com","requires_customer_passkey":authorization_method=="passkey","authorization_method":authorization_method,"browser_public_key":browser_public_key,"platform_can_sign":false}),
    )
}
pub(super) async fn accept_signature(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    signature: Signature,
) -> Result<Value> {
    if signature.fee_payer_signature.is_some() || signature.event_account_signature.is_some() {
        return Err(bad(
            "company fee signatures cannot be supplied by a customer",
        ));
    }
    if base_sponsorship::is_original(state, org, id).await? {
        return base_sponsorship::accept_signature(state, org, id, signature).await;
    }
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let row=db::query("SELECT state,plan_document,transaction_id FROM native_transfers WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let plan: Plan = serde_json::from_str(&row.try_get::<String, _>("plan_document")?)
        .map_err(|_| internal())?;
    if let Plan::CctpSolanaBurn(p) = &plan {
        cross_chain::retain_customer(&mut tx, state, org, id, p, &signature).await?;
        tx.commit().await?;
        let _held = cross_chain::complete_event(state, org, id).await;
        return result(state, org, id).await;
    }
    if let Plan::SolanaDevnet(p) = &plan
        && p.fee_payer().is_some()
    {
        sponsorship::retain_customer(&mut tx, state, org, id, p, &signature).await?;
        tx.commit().await?;
        // An unavailable company approval must not roll back a known customer proof.
        let _held = sponsorship::complete(state, org, id).await;
        return result(state, org, id).await;
    }
    let signed = plan.verified(&signature)?;
    if let Some(original) = row.try_get::<Option<String>, _>("transaction_id")? {
        if original != signed.id() {
            return Err(conflict("original native signature cannot be replaced"));
        };
        tx.commit().await?;
        return result(state, org, id).await;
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
    result(state, org, id).await
}
enum CustomerSigningProof {
    Passkey(azums_providers::passkey::Assertion),
    Browser {
        public_key: String,
        proof: azums_providers::browser_key::BrowserProof,
    },
}

fn browser_signing_proof(
    original: &[u8],
    original_credential: &str,
    registered_public: &str,
    body: Value,
) -> Result<azums_providers::browser_key::BrowserProof> {
    let proof: azums_providers::browser_key::BrowserProof = parse(body)?;
    if azums_providers::browser_key::validate_public_key(registered_public).map_err(bad)?
        != original_credential
    {
        return Err(conflict("original browser customer credential differs"));
    }
    azums_providers::browser_key::verify(original, registered_public, &proof).map_err(bad)?;
    Ok(proof)
}

pub(super) async fn sign(state: &IdentityState, org: Uuid, id: Uuid, body: Value) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    cross_chain::request_admission(&mut tx, state, org, id).await?;
    base_sponsorship::check_signing(state, &mut tx, org, id).await?;
    compliance::check_original(&mut tx, org, id).await?;
    #[cfg(test)]
    crate::local_financial_system::screening::original(&mut tx, org, id).await?;
    let r=db::query("SELECT wallet_id,state,customer_request,credential_id,expires_at>clock_timestamp() AS valid FROM native_transfers WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if r.try_get::<String, _>("state")? != "awaiting_signature" || !r.try_get::<bool, _>("valid")? {
        return Err(conflict(
            "original signing attempt is closed; reconcile it instead",
        ));
    }
    let original: String = r.try_get("customer_request")?;
    let credential: String = r.try_get("credential_id")?;
    let wallet: Uuid = r.try_get("wallet_id")?;
    let (enrollment, authorization_method): (Uuid, String) = db::query_as(
        "SELECT a.enrollment_id,e.authorization_method FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE a.organization_id=$1 AND a.id=$2",
    )
    .bind(org)
    .bind(wallet)
    .fetch_one(&mut *tx)
    .await?;
    if !super::super::wallet_ownership::verified_on(&mut tx, org, enrollment).await? {
        return Err(denied("verify customer wallet control first"));
    }
    let authorization = match authorization_method.as_str() {
        "passkey" => {
            let assertion: azums_providers::passkey::Assertion = parse(body)?;
            let (attestation, registered, origin, _) =
                super::super::wallet_ownership::registration_on(&mut tx, state, org, enrollment)
                    .await?;
            if credential != attestation.credential_id {
                return Err(conflict("original customer credential differs"));
            }
            let previous:i64=db::query_scalar("SELECT coalesce(max(authenticator_counter),0)::bigint FROM native_wallet_ownership_proofs WHERE organization_id=$1 AND enrollment_id=$2").bind(org).bind(enrollment).fetch_one(&mut *tx).await?;
            assertion
                .verify_registered(
                    original.as_bytes(),
                    &origin,
                    "staging.getazums.com",
                    &credential,
                    &registered,
                    u32::try_from(previous).map_err(|_| internal())?,
                )
                .map_err(bad)?;
            CustomerSigningProof::Passkey(assertion)
        }
        "browser_key" => {
            if !super::super::browser_wallets::enabled(&state.config) {
                return Err(denied("browser wallet financial authorization is paused"));
            }
            let public_key =
                super::super::browser_wallets::registered_public_on(&mut tx, org, enrollment)
                    .await?
                    .ok_or_else(|| denied("original browser wallet registration is unavailable"))?;
            let proof = browser_signing_proof(original.as_bytes(), &credential, &public_key, body)?;
            CustomerSigningProof::Browser { public_key, proof }
        }
        _ => {
            return Err(denied(
                "original wallet authorization method requires review",
            ));
        }
    };
    db::query("UPDATE native_transfers SET state='signing',signing_attempts=1,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND signing_attempts=0").bind(org).bind(id).execute(&mut *tx).await?;
    #[cfg(test)]
    crate::local_financial_system::process_barrier("before_signing_fence").await;
    tx.commit().await?;
    if wallet_control(state, org, wallet).await.is_err() {
        db::query("UPDATE native_transfers SET state='signing_unknown' WHERE organization_id=$1 AND id=$2 AND state='signing'").bind(org).bind(id).execute(&state.pool).await?;
        return Err(denied(
            "customer control requires review; signing attempt stays closed",
        ));
    }
    let result = match &authorization {
        CustomerSigningProof::Passkey(assertion) => {
            native_wallets::submit_customer_assertion(
                &state.config.environment,
                original.as_bytes(),
                assertion,
            )
            .await
        }
        CustomerSigningProof::Browser { public_key, proof } => {
            native_wallets::submit_browser_proof(
                &state.config.environment,
                original.as_bytes(),
                public_key,
                proof,
            )
            .await
        }
    };
    #[cfg(test)]
    crate::local_financial_system::process_barrier("after_signing_provider_commit").await;
    let result = result.ok();
    if let Some(value) = result.as_ref()
        && let Ok(retained) = signing::retain(state, org, id, value.clone()).await
        && (retained["transfers"][0]["state"] == "signed"
            || matches!(
                retained["workflows"][0]["stage"].as_str(),
                Some("source_signed" | "destination_signed")
            ))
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
pub(super) async fn signed_plan(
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
    if base_sponsorship::is_original(state, org, id).await? {
        return base_sponsorship::dispatch(state, org, id).await;
    }
    if !dispatch_enabled() {
        return Err(denied(
            "native transfer execution requires separate operator activation",
        ));
    }
    let (plan, signed, wallet) = signed_plan(state, org, id).await?;
    if matches!(plan, Plan::CctpSolanaBurn(_) | Plan::CctpBaseCall(_))
        && !cross_chain::execution_enabled()
    {
        return Err(denied(
            "cross-chain execution requires separate operator activation",
        ));
    }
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
    let maximum: String = db::query_scalar(
        "SELECT max_fee_raw::text FROM native_transfers WHERE organization_id=$1 AND id=$2",
    )
    .bind(org)
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    let cctp_source = if let Plan::CctpSolanaBurn(p) = &plan {
        if !cross_chain::execution_enabled() {
            return Err(denied(
                "cross-chain execution requires separate operator activation",
            ));
        }
        Some(cross_chain::prepare_source_dispatch(state, org, id, p).await?)
    } else {
        None
    };
    let cctp_mint = if let Plan::CctpBaseCall(original @ RetainedBaseCall::Mint { .. }) = &plan {
        Some(cross_chain::prepare_mint_dispatch(state, org, id, original).await?)
    } else {
        None
    };
    let company_quote = if let Plan::SolanaDevnet(p) = &plan
        && p.fee_payer().is_some()
    {
        Some(sponsorship::refresh(state, org, p, &maximum).await?)
    } else {
        None
    };
    // Recheck actual source identity, decimals, network, balance and fee quote
    // immediately before the dispatch fence. No replacement message is signed.
    let fee: u128 = match &plan {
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
            // The customer signed this original message. Never replace it
            // with the newly prepared nonce/gas fields.
            let quote = rpc.quote_base_usdc_fees(p).await.map_err(|_| {
                Error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "complete original fee estimate unavailable; nothing submitted",
                )
            })?;
            quote.validate(p, now()).map_err(bad)?;
            quote.total().parse().map_err(|_| internal())?
        }
        Plan::CctpSolanaBurn(_) => cctp_source.as_ref().ok_or_else(internal)?.fee()?,
        Plan::CctpBaseCall(RetainedBaseCall::Mint { .. }) => {
            cctp_mint.as_ref().ok_or_else(internal)?.fee()?
        }
        Plan::CctpBaseCall(_) => return Err(conflict("exact admitted cross-chain mint required")),
        Plan::BaseSponsored(_) => return Err(conflict("original UserOperation dispatch required")),
        Plan::SolanaDevnet(p) => {
            rpc.prepare_solana_token(
                p.asset(),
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
            u128::from(
                v["value"].as_u64().ok_or_else(|| {
                    conflict("original Solana message expired or fee unavailable")
                })?,
            )
        }
    };
    let transfer_asset = description["asset"].as_str().ok_or_else(internal)?;
    if transfer_asset == "TEST_USDT" {
        assets::admit(state, org, assets::SolanaAsset::LocalUsdt).await?;
    }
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
    cross_chain::request_admission(&mut tx, state, org, id).await?;
    compliance::check_original(&mut tx, org, id).await?;
    #[cfg(test)]
    crate::local_financial_system::screening::original(&mut tx, org, id).await?;
    if let Some(proof) = &cctp_source {
        cross_chain::check_source_dispatch(&mut tx, org, id, proof).await?;
    }
    if let Some(proof) = &cctp_mint {
        cross_chain::check_mint_dispatch(&mut tx, org, id, proof).await?;
    }
    if let (Plan::SolanaDevnet(p), Some(quote)) = (&plan, company_quote.as_ref()) {
        sponsorship::check_dispatch(&mut tx, state, org, id, p, quote, &maximum).await?;
    }
    let covered: bool=db::query_scalar("SELECT COALESCE((SELECT ($6::boolean OR COALESCE((SELECT principal_raw FROM native_wallet_asset_liabilities a WHERE a.organization_id=l.organization_id AND a.wallet_id=l.wallet_id AND a.asset=$7),0)<=$3::numeric) AND l.native_raw<=$4::numeric FROM native_wallet_liabilities l WHERE l.organization_id=$1 AND l.wallet_id=t.wallet_id),false) AND $5::numeric<=t.max_fee_raw FROM native_transfers t WHERE t.organization_id=$1 AND t.id=$2")
        .bind(org).bind(id).bind(raw(transfer_asset)?).bind(raw(if network==Network::BaseSepolia{"ETH"}else{"SOL"})?).bind(fee.to_string()).bind(cctp_mint.is_some()).bind(transfer_asset).fetch_one(&mut *tx).await?;
    if !covered {
        return Err(denied(
            "fresh balances or fee no longer cover the original intent",
        ));
    }
    #[cfg(test)]
    crate::local_financial_system::process_barrier("before_dispatch_fence").await;
    claim_dispatch(&mut tx, org, id).await?;
    tx.commit().await?;
    #[cfg(test)]
    crate::local_financial_system::process_barrier("after_dispatch_fence").await;
    // Persist before any possible external economic effect. Every reply is still
    // uncertain until an independent read verifies the original signed transaction.
    let _result = native_wallets::alchemy(&state.config)?
        .submit_verified(signed.network(), &signed)
        .await;
    db::query("UPDATE native_transfers SET state='unknown_outcome',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='dispatching'").bind(org).bind(id).execute(&state.pool).await?;
    result(state, org, id).await
}
/// The shared durable fence, committed before any possible external submission.
/// Called under the canonical organization lock after all product checks.
pub(super) async fn claim_dispatch(tx: &mut PgConnection, org: Uuid, id: Uuid) -> Result<()> {
    let admitted:Option<Uuid>=db::query_scalar("UPDATE native_transfers t SET state='dispatching',dispatch_attempts=1,updated_at=clock_timestamp() WHERE t.organization_id=$1 AND t.id=$2 AND t.state='signed' AND t.dispatch_attempts=0 AND t.expires_at>clock_timestamp() AND EXISTS(SELECT 1 FROM native_transfer_policies p WHERE p.id=t.policy_id AND p.enabled AND (t.network<>'base_sepolia' OR p.base_fee_estimates_acknowledged) AND p.expires_at>clock_timestamp() AND p.revision=(SELECT max(revision) FROM native_transfer_policies WHERE organization_id=$1)) AND EXISTS(SELECT 1 FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.id=a.enrollment_id AND e.organization_id=a.organization_id WHERE a.id=t.wallet_id AND e.state='connected') RETURNING t.id").bind(org).bind(id).fetch_optional(&mut *tx).await?;
    if admitted.is_none() {
        return Err(conflict(
            "original dispatch is closed, expired or held by policy",
        ));
    };
    Ok(())
}
pub(super) async fn reconcile(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    if base_sponsorship::is_original(state, org, id).await? {
        return base_sponsorship::reconcile(state, org, id).await;
    }
    let (plan, signed, _) = signed_plan(state, org, id).await?;
    if matches!(plan, Plan::CctpSolanaBurn(_) | Plan::CctpBaseCall(_)) {
        return cross_chain::reconcile_original(state, org, id, &plan, &signed).await;
    }
    let value = plan
        .observe(&native_wallets::alchemy(&state.config)?, &signed)
        .await?;
    retain_finalized(state, org, id, value).await?;
    result(state, org, id).await
}
// Only the original signed transaction's verified receipt reaches this helper.
// It has no public endpoint accepting supplied financial evidence.
pub(super) async fn retain_finalized(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    observed: UsdcObservation,
) -> Result<()> {
    retain_finalized_document(state, org, id, observed.document()).await
}
#[cfg(test)]
pub(super) async fn retain_protocol_finality(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    value: Value,
) -> Result<()> {
    retain_finalized_document(state, org, id, value).await
}
async fn retain_finalized_document(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    value: Value,
) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    retain_finalized_in(&mut tx, org, id, value).await?;
    tx.commit().await?;
    Ok(())
}
pub(super) async fn retain_finalized_in(
    tx: &mut PgConnection,
    org: Uuid,
    id: Uuid,
    value: Value,
) -> Result<()> {
    let target = match value["execution_outcome"].as_str() {
        Some("succeeded") => "finalized",
        Some("failed") if value["amount_raw"] == "0" => "finalized_failed",
        _ => return Err(conflict("execution result is incomplete")),
    };
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let row = db::query(
        "SELECT state,network,asset,transaction_id,recipient,amount_raw::text,finalized_evidence,cctp_workflow_id,kind,COALESCE((SELECT address FROM native_base_smart_accounts s WHERE s.organization_id=native_transfers.organization_id AND s.id=native_transfers.base_smart_account_id),(SELECT address FROM native_wallet_accounts a WHERE a.organization_id=native_transfers.organization_id AND a.id=native_transfers.wallet_id)) AS sender FROM native_transfers WHERE organization_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(org)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if value["transaction_id"]
        != row
            .try_get::<Option<String>, _>("transaction_id")?
            .map(Value::String)
            .unwrap_or(Value::Null)
        || value["network"] != row.try_get::<String, _>("network")?
        || value["recipient"] != row.try_get::<String, _>("recipient")?
        || value["sender"] != row.try_get::<String, _>("sender")?
        || (target == "finalized"
            && value["amount_raw"] != row.try_get::<String, _>("amount_raw")?)
        || value["asset"] != row.try_get::<String, _>("asset")?
        || value["decimals"] != 6
        || value["testnet"] != true
        || value["finality"] != "single_provider_reported_finalized"
    {
        return Err(conflict(
            "final evidence differs from the original transfer",
        ));
    }
    let current = row.try_get::<String, _>("state")?;
    if matches!(current.as_str(), "finalized" | "finalized_failed") {
        let old: Value = serde_json::from_str(&row.try_get::<String, _>("finalized_evidence")?)
            .map_err(|_| internal())?;
        if current != target
            || [
                "transaction_id",
                "network",
                "sender",
                "recipient",
                "amount_raw",
                "position",
                "block_hash",
                "execution_outcome",
                "network_fee",
                "rent_lamports_raw",
            ]
            .iter()
            .any(|k| old[*k] != value[*k])
        {
            return Err(conflict(
                "the original finalized outcome cannot be replaced",
            ));
        }
    } else {
        db::query("UPDATE native_transfers SET state=$4,finalized_evidence=$3,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(value.to_string()).bind(target).execute(&mut *tx).await?;
        let parent: Option<Uuid> = row.try_get("cctp_workflow_id")?;
        let name = if parent.is_some() {
            if target == "finalized_failed" {
                "cross_chain.leg_failed"
            } else {
                "cross_chain.leg_finalized"
            }
        } else if target == "finalized" {
            "transfer.finalized_testnet"
        } else {
            "transfer.failed_finalized_testnet"
        };
        event(
            &mut *tx,
            org,
            if parent.is_some() {
                "cross_chain"
            } else {
                "transfer"
            },
            parent.unwrap_or(id),
            name,
            value,
        )
        .await?;
        if target == "finalized" {
            db::query("INSERT INTO native_usage_events(id,organization_id,source_kind,source_id,service) SELECT $1,$2,'transfer',id,kind FROM native_transfers WHERE organization_id=$2 AND id=$3 AND cctp_workflow_id IS NULL ON CONFLICT DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(id).execute(&mut *tx).await?;
        }
    }
    Ok(())
}
pub(super) async fn cancel_unsigned(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let changed=db::query("UPDATE native_transfers SET state='cancelled_unsigned',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='awaiting_signature' AND signing_attempts=0 AND signature_cipher IS NULL AND dispatch_attempts=0").bind(org).bind(id).execute(&mut *tx).await?.rows_affected();
    if changed != 1 {
        return Err(conflict(
            "only an unattempted unsigned original can be cancelled",
        ));
    }
    tx.commit().await?;
    result(state, org, id).await
}
/// Close each original under the same organization-then-company lock order as
/// admission. One original per transaction avoids multi-payer lock inversions.
async fn expire_unsigned(state: &IdentityState) -> Result<()> {
    let due:Vec<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM native_transfers WHERE state='awaiting_signature' AND expires_at<=clock_timestamp() AND signing_attempts=0 AND signature_cipher IS NULL AND dispatch_attempts=0 ORDER BY expires_at,id LIMIT 100").fetch_all(&state.pool).await?;
    for (org, id) in due {
        let mut tx = state.pool.begin().await?;
        db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
        db::query("UPDATE native_transfers SET state='expired_unsigned',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='awaiting_signature' AND expires_at<=clock_timestamp() AND signing_attempts=0 AND signature_cipher IS NULL AND dispatch_attempts=0").bind(org).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
    }
    Ok(())
}
// A parent's source deadline does not release a signed/uncertain burn. A fully
// reconciled allowance may precede closure, with its consumed fees retained.
pub(super) async fn expire_cross_chain_unsigned(state: &IdentityState) -> Result<usize> {
    let due:Vec<(Uuid,Uuid,Uuid)>=db::query_as("SELECT w.organization_id,w.id,w.created_by FROM native_cctp_workflows w WHERE w.source_authorization_expires_at<=clock_timestamp() AND NOT EXISTS(SELECT 1 FROM native_cctp_closures x WHERE x.workflow_id=w.id) AND NOT EXISTS(SELECT 1 FROM native_transfers t WHERE t.cctp_workflow_id=w.id AND ((t.kind IN ('cctp_burn','cctp_mint') AND (t.state NOT IN ('cancelled_unsigned','expired_unsigned') OR t.signing_attempts<>0 OR t.dispatch_attempts<>0 OR t.signature_cipher IS NOT NULL)) OR t.state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed'))) ORDER BY w.source_authorization_expires_at,w.id LIMIT 100").fetch_all(&state.pool).await?;
    let mut changed = 0;
    for (org, id, user) in due {
        let mut tx = state.pool.begin().await?;
        db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
        // Re-evaluate under the canonical organization lock after any waiter.
        let eligible:bool=db::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND cctp_workflow_id=$2 AND ((kind IN ('cctp_burn','cctp_mint') AND (state NOT IN ('cancelled_unsigned','expired_unsigned') OR signing_attempts<>0 OR dispatch_attempts<>0 OR signature_cipher IS NOT NULL)) OR state NOT IN ('cancelled_unsigned','expired_unsigned','finalized','finalized_failed')))").bind(org).bind(id).fetch_one(&mut *tx).await?;
        if eligible {
            changed+=db::query("INSERT INTO native_cctp_closures(organization_id,workflow_id,reason,created_by) VALUES($1,$2,'closed_before_burn',$3) ON CONFLICT(workflow_id) DO NOTHING").bind(org).bind(id).bind(user).execute(&mut *tx).await?.rows_affected() as usize;
        }
        tx.commit().await?;
    }
    Ok(changed)
}
pub(crate) async fn tick(state: &IdentityState) -> Result<usize> {
    if !enabled(&state.config) {
        return Ok(0);
    }
    expire_unsigned(state).await?;
    expire_cross_chain_unsigned(state).await?;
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

pub(super) async fn result(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let parent: Option<Option<Uuid>> = db::query_scalar(
        "SELECT cctp_workflow_id FROM native_transfers WHERE organization_id=$1 AND id=$2",
    )
    .bind(org)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?;
    match parent {
        Some(Some(parent)) => cross_chain::list(state, org, Some(parent)).await,
        Some(None) => list(state, org, Some(id)).await,
        None => Err(missing()),
    }
}

#[cfg(test)]
mod browser_proof_tests {
    use super::*;
    use data_encoding::BASE64URL_NOPAD;
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
    };

    #[test]
    fn browser_signing_binds_the_original_transfer_credential_and_bytes() {
        let rng = SystemRandom::new();
        let document = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
            .unwrap_or_else(|_| panic!("isolated browser signing key"));
        let key =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, document.as_ref(), &rng)
                .unwrap_or_else(|_| panic!("isolated browser signing key"));
        let public = native::hex(key.public_key().as_ref());
        let credential = azums_providers::browser_key::validate_public_key(&public)
            .unwrap_or_else(|_| panic!("isolated browser public key"));
        let original = b"immutable original unsigned transfer authorization";
        let signature = key
            .sign(&rng, original)
            .unwrap_or_else(|_| panic!("isolated browser signature"));
        let body =
            json!({"public_key":public,"signature":BASE64URL_NOPAD.encode(signature.as_ref())});
        assert!(browser_signing_proof(original, &credential, &public, body.clone()).is_ok());
        assert!(
            browser_signing_proof(b"changed transfer", &credential, &public, body.clone()).is_err()
        );
        assert!(
            browser_signing_proof(
                original,
                "another original credential",
                &public,
                body.clone()
            )
            .is_err()
        );
        let mut secret = body;
        secret["private_key"] = json!("forbidden");
        assert!(browser_signing_proof(original, &credential, &public, secret).is_err());
    }
}
