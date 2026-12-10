//! Atomic smart-account principal and company prefund admission.
use super::*;

struct Reserve<'a> {
    request_id: Uuid,
    transfer_id: Uuid,
    smart_account_id: Uuid,
    wallet_id: Uuid,
    recipient: &'a str,
    reference: &'a str,
    amount_raw: &'a str,
    maximum: &'a str,
    request: &'a Value,
    owned: &'a Value,
    paymaster: &'a Value,
    approval: &'a GasAllocation,
    idempotency: &'a str,
    intent_sha256: &'a str,
}
async fn reserve(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    candidate: Reserve<'_>,
) -> Result<Uuid> {
    let c = candidate;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if let Some((id,sha))=db::query_as::<_,(Uuid,String)>("SELECT id,intent_sha256 FROM native_base_paymaster_requests WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(c.idempotency).fetch_optional(&mut *tx).await? {
        if sha!=c.intent_sha256 { return Err(conflict("original sponsored payout differs")); }
        tx.commit().await?;return Ok(id);
    }
    new_work(&mut tx, state, org).await?;
    let role:Option<String>=db::query_scalar("SELECT m.role FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND u.email_verified AND u.mfa_cipher IS NOT NULL").bind(org).bind(user).fetch_optional(&mut *tx).await?;
    if role.as_deref().is_none_or(|r| {
        !permissions(r).contains(&"payouts:approve") || !permissions(r).contains(&"payouts:write")
    }) {
        return Err(denied("active financial approver with MFA required"));
    }
    let tenant = c.approval.tenant(org, now()).map_err(bad)?;
    canonical_amount(c.amount_raw)?;
    text(c.reference, 80)?;
    exact_prefund(c.maximum)?;
    azums_providers::native::evm_address(c.recipient).map_err(bad)?;
    let observed = c.owned["observed_at_epoch"].as_u64().ok_or_else(internal)?;
    let created = c.request["created_at_epoch"]
        .as_u64()
        .ok_or_else(internal)?;
    let expiry = c.request["expires_at_epoch"]
        .as_u64()
        .ok_or_else(internal)?;
    if observed > now()
        || now() - observed > 60
        || created > now()
        || now() >= expiry
        || expiry - created > 60
        || c.request["amount_raw"] != c.amount_raw
        || c.request["recipient"] != c.recipient
        || c.request["maximum_prefund_wei"] != c.maximum
        || c.owned["account"] != c.request["account"]
        || c.owned["owner"] != c.request["owner"]
        || c.owned["nonce"] != c.request["nonce"]
        || c.owned["ownership_verified"] != true
        || c.request["policy_approval_id"] != json!(c.approval.provider_approval_id)
        || c.request["policy_approval_sha256"] != c.approval.provider_approval_sha256
    {
        return Err(denied(
            "fresh bound customer account and sponsorship request required",
        ));
    }
    let controlled:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_base_smart_accounts s JOIN native_wallet_accounts a ON a.organization_id=s.organization_id AND a.id=s.wallet_id JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE s.organization_id=$1 AND s.id=$2 AND s.wallet_id=$3 AND s.address=$4 AND s.owner_address=$5 AND e.state='connected' AND a.environment='staging' AND a.network='base_sepolia' FOR UPDATE OF s,a,e)").bind(org).bind(c.smart_account_id).bind(c.wallet_id).bind(c.request["account"].as_str().ok_or_else(internal)?).bind(c.request["owner"].as_str().ok_or_else(internal)?).fetch_one(&mut *tx).await?;
    if !controlled {
        return Err(denied("original customer smart account requires review"));
    }
    compliance::check(&mut tx, org, c.wallet_id, c.recipient).await?;
    let p=db::query("SELECT id,enabled,testnet_unscreened_acknowledged,recipients::text AS recipients,wallet_ids::text AS wallets,max_operation_raw::text AS operation,max_daily_raw::text AS daily,floor(extract(epoch FROM expires_at))::bigint AS expiry FROM native_transfer_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1 FOR UPDATE").bind(org).fetch_optional(&mut *tx).await?.ok_or_else(||denied("explicit financial policy required"))?;
    if !p.try_get::<bool, _>("enabled")?
        || !p.try_get::<bool, _>("testnet_unscreened_acknowledged")?
        || p.try_get::<i64, _>("expiry")? < expiry as i64
        || !decode(&p.try_get::<String, _>("wallets")?)?
            .as_array()
            .is_some_and(|v| v.contains(&json!(c.wallet_id)))
        || !decode(&p.try_get::<String, _>("recipients")?)?
            .as_array()
            .is_some_and(|v| v.contains(&json!(c.recipient)))
    {
        return Err(denied(
            "smart-account payout is outside the current financial policy",
        ));
    }
    let caps:(bool,bool)=db::query_as("SELECT $2::numeric<=$3::numeric,COALESCE(sum(amount_raw),0)+$2::numeric<=$4::numeric FROM native_daily_principal_admissions WHERE organization_id=$1 AND created_at>=date_trunc('day',clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'").bind(org).bind(c.amount_raw).bind(p.try_get::<String,_>("operation")?).bind(p.try_get::<String,_>("daily")?).fetch_one(&mut *tx).await?;
    if !caps.0 || !caps.1 {
        return Err(denied("operation or daily principal limit exceeded"));
    }
    let covered:bool=db::query_scalar("SELECT COALESCE(sum(principal_held),0)+$3::numeric<=$4::numeric FROM native_base_paymaster_liabilities WHERE organization_id=$1 AND smart_account_id=$2").bind(org).bind(c.smart_account_id).bind(c.amount_raw).bind(c.owned["usdc_raw"].as_str().ok_or_else(internal)?).fetch_one(&mut *tx).await?;
    if !covered {
        return Err(denied(
            "smart-account USDC does not cover retained principal",
        ));
    }
    let gas=db::query("SELECT *,daily_limit_wei::text AS daily,per_operation_limit_wei::text AS per_operation,floor(extract(epoch FROM expires_at))::bigint AS expiry FROM native_base_gas_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1 FOR UPDATE").bind(org).fetch_optional(&mut *tx).await?.ok_or_else(||denied("explicit Base gas policy required"))?;
    if !gas.try_get::<bool, _>("enabled")? || gas.try_get::<i64, _>("expiry")? < expiry as i64 {
        return Err(denied("Base gas sponsorship policy is closed"));
    }
    // One company-wide lock includes outstanding liabilities across UTC midnight
    // and across approval revisions. Rotating IDs must not reset the budget.
    db::query("SELECT pg_advisory_xact_lock(hashtextextended('native-base-paymaster-budget',0))")
        .execute(&mut *tx)
        .await?;
    let budget:(bool,bool,bool,bool,bool,bool)=db::query_as("SELECT $2::numeric<=$3::numeric,$2::numeric<=$4::numeric,COALESCE(sum(prefund_held),0)+COALESCE(sum(c.actual_entrypoint_cost_wei) FILTER(WHERE (c.recorded_at AT TIME ZONE 'UTC')::date=(clock_timestamp() AT TIME ZONE 'UTC')::date),0)+$2::numeric<=$5::numeric,COALESCE(sum(prefund_held) FILTER(WHERE l.organization_id=$1),0)+COALESCE(sum(c.actual_entrypoint_cost_wei) FILTER(WHERE l.organization_id=$1 AND (c.recorded_at AT TIME ZONE 'UTC')::date=(clock_timestamp() AT TIME ZONE 'UTC')::date),0)+$2::numeric<=$6::numeric,count(*) FILTER(WHERE budget_day=(clock_timestamp() AT TIME ZONE 'UTC')::date AND state<>'expired_unsigned')+1<=$7,count(*) FILTER(WHERE l.organization_id=$1 AND budget_day=(clock_timestamp() AT TIME ZONE 'UTC')::date AND state<>'expired_unsigned')+1<=$8 FROM native_base_paymaster_liabilities l LEFT JOIN native_base_paymaster_costs c ON c.organization_id=l.organization_id AND c.transfer_id=l.transfer_id")
        .bind(org).bind(c.maximum).bind(&tenant.per_operation_limit_wei).bind(gas.try_get::<String,_>("per_operation")?).bind(&c.approval.global_daily_limit_wei).bind(gas.try_get::<String,_>("daily")?).bind(c.approval.global_daily_quote_requests as i64).bind(gas.try_get::<i32,_>("daily_quote_requests")? as i64).fetch_one(&mut *tx).await?;
    let tenant_limits: (bool, bool) =
        db::query_as("SELECT $1::numeric<=$2::numeric,$3::numeric<=$4::numeric")
            .bind(gas.try_get::<String, _>("daily")?)
            .bind(&tenant.daily_limit_wei)
            .bind(gas.try_get::<String, _>("per_operation")?)
            .bind(&tenant.per_operation_limit_wei)
            .fetch_one(&mut *tx)
            .await?;
    if !tenant_limits.0
        || !tenant_limits.1
        || gas.try_get::<i32, _>("daily_quote_requests")? as u32 > tenant.daily_quote_requests
    {
        return Err(denied(
            "tenant Base gas policy exceeds the operator allocation",
        ));
    }
    let nonce = c.request["nonce"]
        .as_str()
        .and_then(|s| {
            s.parse::<i64>()
                .ok()
                .filter(|v| *v >= 0 && v.to_string() == s)
        })
        .ok_or_else(|| bad("financial account nonce exceeds its supported range"))?;
    let collision:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND base_smart_account_id=$2 AND nonce=$3 AND state NOT IN ('cancelled_unsigned','expired_unsigned')) OR EXISTS(SELECT 1 FROM native_base_paymaster_requests WHERE organization_id=$1 AND smart_account_id=$2 AND request_document::jsonb->>'nonce'=$3::bigint::text AND state IN ('prepared','provider_unknown'))").bind(org).bind(c.smart_account_id).bind(nonce).fetch_one(&mut *tx).await?;
    if collision {
        return Err(conflict(
            "reconcile the existing original account nonce first",
        ));
    }
    if !budget.0 || !budget.1 || !budget.2 || !budget.3 || !budget.4 || !budget.5 {
        return Err(denied("approved Base gas or request budget is exhausted"));
    }
    let approval = c.approval.document().map_err(bad)?;
    db::query("INSERT INTO native_base_gas_approvals(id,provider_approval_id,document,document_sha256) VALUES($1,$2,$3,$4) ON CONFLICT(id) DO NOTHING").bind(c.approval.approval_id).bind(c.approval.provider_approval_id).bind(&approval).bind(crypto::hash(&approval)).execute(&mut *tx).await?;
    let stored: String =
        db::query_scalar("SELECT document_sha256 FROM native_base_gas_approvals WHERE id=$1")
            .bind(c.approval.approval_id)
            .fetch_one(&mut *tx)
            .await?;
    if stored != crypto::hash(&approval) {
        return Err(conflict("original gas allocation cannot change"));
    }
    let document = c.request.to_string();
    db::query("INSERT INTO native_base_paymaster_requests(id,organization_id,smart_account_id,wallet_id,approval_id,gas_policy_id,financial_policy_id,planned_transfer_id,recipient,merchant_reference,amount_raw,maximum_prefund_wei,budget_day,request_document,request_sha256,owner_document,owner_document_sha256,paymaster_document,paymaster_document_sha256,state,created_by,expires_at,idempotency_hash,intent_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::numeric,$12::numeric,(clock_timestamp() AT TIME ZONE 'UTC')::date,$13,$14,$15,$16,$21,$22,'prepared',$17,to_timestamp($18::bigint),$19,$20)").bind(c.request_id).bind(org).bind(c.smart_account_id).bind(c.wallet_id).bind(c.approval.approval_id).bind(gas.try_get::<Uuid,_>("id")?).bind(p.try_get::<Uuid,_>("id")?).bind(c.transfer_id).bind(c.recipient).bind(c.reference).bind(c.amount_raw).bind(c.maximum).bind(&document).bind(crypto::hash(&document)).bind(c.owned.to_string()).bind(crypto::hash(&c.owned.to_string())).bind(user).bind(expiry as i64).bind(c.idempotency).bind(c.intent_sha256).bind(c.paymaster.to_string()).bind(crypto::hash(&c.paymaster.to_string())).execute(&mut *tx).await?;
    event(&mut tx,org,"gas",c.request_id,"gas.base_request_reserved",json!({"id":c.request_id,"smart_account_id":c.smart_account_id,"amount_raw":c.amount_raw,"maximum_prefund_wei":c.maximum,"provider_request_sent":false,"customer_signature_required":true,"financial_execution_authorized":false})).await?;
    tx.commit().await?;
    Ok(c.request_id)
}

async fn replay(state: &IdentityState, org: Uuid, k: &str, sha: &str) -> Result<bool> {
    let prior:Option<String>=db::query_scalar("SELECT intent_sha256 FROM native_base_paymaster_requests WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(k).fetch_optional(&state.pool).await?;
    if let Some(original) = prior {
        if original != sha {
            return Err(conflict("original sponsored payout differs"));
        }
        return Ok(true);
    }
    Ok(false)
}
async fn claim(state: &IdentityState, org: Uuid, id: Uuid) -> Result<bool> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    new_work(&mut tx, state, org).await?;
    let row:Option<Uuid>=db::query_scalar("UPDATE native_base_paymaster_requests SET state='provider_unknown',provider_attempts=1,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='prepared' AND provider_attempts=0 AND expires_at>clock_timestamp() RETURNING id").bind(org).bind(id).fetch_optional(&mut *tx).await?;
    if row.is_some() {
        event(&mut tx,org,"gas",id,"gas.base_quote_request_admitted",json!({"id":id,"provider_attempts":1,"financial_execution_authorized":false,"automatic_retry_allowed":false})).await?;
    }
    tx.commit().await?;
    Ok(row.is_some())
}
pub(in crate::native_financial) async fn create(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
) -> Result<Value> {
    let mut input: Create = parse(body)?;
    azums_providers::native::evm_address(&input.recipient).map_err(bad)?;
    input.recipient = input.recipient.to_ascii_lowercase();
    canonical_amount(&input.amount_raw)?;
    text(&input.merchant_reference, 80)?;
    exact_prefund(&input.maximum_prefund_wei)?;
    let k = key(h)?;
    let sha = crypto::hash(&serde_json::to_string(&input).map_err(|_| internal())?);
    if replay(state, org, &k, &sha).await? {
        return read(state, org).await;
    }
    let (code, provider, allocation) = configuration(state)?;
    let account=db::query("SELECT wallet_id,address,owner_address,salt FROM native_base_smart_accounts WHERE organization_id=$1 AND id=$2").bind(org).bind(input.smart_account_id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let wallet_id: Uuid = account.try_get("wallet_id")?;
    let wallet = wallet_control(state, org, wallet_id).await?;
    let owner: String = account.try_get("owner_address")?;
    if wallet["network"] != "base_sepolia"
        || wallet["address"]
            .as_str()
            .is_none_or(|a| !a.eq_ignore_ascii_case(&owner))
    {
        return Err(denied("original customer account requires review"));
    }
    let rpc = native_wallets::alchemy(&state.config)?;
    let owned = rpc
        .observe_light_account(
            &code,
            &owner,
            &account.try_get::<String, _>("address")?,
            &account.try_get::<String, _>("salt")?,
        )
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "fresh customer account observation is unavailable",
            )
        })?;
    let reviewed_paymaster = rpc
        .observe_company_paymaster(&allocation, &owned)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "reviewed company paymaster code could not be verified",
            )
        })?;
    let request = azums_providers::native::paymaster::SponsorshipRequest::prepare(
        &code,
        &provider,
        &owned,
        &input.recipient,
        &input.amount_raw,
        &input.maximum_prefund_wei,
        now(),
    )
    .map_err(bad)?;
    let request_document = request.document();
    let owner_document = owned.document();
    let paymaster_document = reviewed_paymaster.document();
    let id = Uuid::new_v4();
    let transfer_id = Uuid::new_v4();
    let admitted = reserve(
        state,
        org,
        user,
        Reserve {
            request_id: id,
            transfer_id,
            smart_account_id: input.smart_account_id,
            wallet_id,
            recipient: &input.recipient,
            reference: &input.merchant_reference,
            amount_raw: &input.amount_raw,
            maximum: &input.maximum_prefund_wei,
            request: &request_document,
            owned: &owner_document,
            paymaster: &paymaster_document,
            approval: &allocation,
            idempotency: &k,
            intent_sha256: &sha,
        },
    )
    .await?;
    if admitted != id || !claim(state, org, id).await? {
        return read(state, org).await;
    }
    // The committed one-attempt fence precedes the possible billable provider call.
    let quote = rpc
        .request_base_sponsorship(&request, &provider, &code, &owned)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "the original sponsorship quote is uncertain; review the saved request",
            )
        })?;
    quote
        .validate(&code, &provider, &owned, now())
        .map_err(bad)?;
    allocation
        .validate_company_operation(quote.original_operation(), now())
        .map_err(bad)?;
    let operation = quote.original_operation().clone();
    let context = context(state, org, transfer_id, &operation)?;
    let archive = quote
        .capture_admission(
            &state.config.identity_key,
            &context,
            &code,
            &provider,
            &owned,
            now(),
        )
        .map_err(bad)?;
    let prepared = Attachment {
        operation,
        binding: quote.original_binding().map_err(bad)?,
        archive: serde_json::to_string(&archive).map_err(|_| internal())?,
        wallet,
    };
    attach(state, org, id, &prepared).await?;
    read(state, org).await
}

pub(in crate::native_financial) async fn close(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    body: Value,
) -> Result<Value> {
    if body != json!({}) {
        return Err(bad("closing a quote accepts no replacement data"));
    }
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let row=db::query("SELECT state,provider_attempts FROM native_base_paymaster_requests WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let status: String = row.try_get("state")?;
    if status == "quoted" {
        return Err(conflict("review the original payout before closing it"));
    }
    if !matches!(
        status.as_str(),
        "expired_unsigned" | "closed_without_transfer"
    ) {
        let next = if row.try_get::<i32, _>("provider_attempts")? == 0 {
            "expired_unsigned"
        } else {
            "closed_without_transfer"
        };
        db::query("UPDATE native_base_paymaster_requests SET state=$3,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(next).execute(&mut *tx).await?;
        event(&mut tx,org,"gas",id,"gas.base_quote_closed_without_transfer",json!({"id":id,"state":next,"provider_request_history_retained":true,"provider_credit_charge_reversed":false,"financial_transfer_created":false})).await?;
    }
    tx.commit().await?;
    read(state, org).await
}

struct Attachment {
    operation: SponsoredUsdcOperation,
    binding: Value,
    archive: String,
    wallet: Value,
}
async fn attach(state: &IdentityState, org: Uuid, id: Uuid, p: &Attachment) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let r=db::query("SELECT *,amount_raw::text AS principal,maximum_prefund_wei::text AS maximum FROM native_base_paymaster_requests WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if r.try_get::<String, _>("state")? == "quoted" {
        let retained:String=db::query_scalar("SELECT operation_document FROM native_base_paymaster_quotes WHERE organization_id=$1 AND request_id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
        if decode(&retained)? != serde_json::to_value(&p.operation).map_err(|_| internal())? {
            return Err(conflict("original sponsored operation cannot change"));
        }
        tx.commit().await?;
        return Ok(());
    }
    new_work(&mut tx, state, org).await?;
    let original = decode(&r.try_get::<String, _>("request_document")?)?;
    let op = &p.operation;
    let transfer_id: Uuid = r.try_get("planned_transfer_id")?;
    let nonce = op
        .nonce
        .parse::<i64>()
        .map_err(|_| bad("financial account nonce exceeds its supported range"))?;
    let expiry = p.binding["expires_at_epoch"]
        .as_u64()
        .ok_or_else(internal)?;
    if r.try_get::<String, _>("state")? != "provider_unknown"
        || now() >= expiry
        || original["owner"] != op.owner
        || original["account"] != op.account
        || original["nonce"] != op.nonce
        || op.recipient != r.try_get::<String, _>("recipient")?
        || op.amount_raw != r.try_get::<String, _>("principal")?
        || p.binding["user_operation_hash"]
            != format!(
                "0x{}",
                azums_providers::native::hex(&op.hash().map_err(bad)?)
            )
        || exact_prefund(&op.fees.prefund_wei().map_err(bad)?)?
            > exact_prefund(&r.try_get::<String, _>("maximum")?)?
    {
        return Err(conflict("original sponsorship quote expired or changed"));
    }
    let gas:bool=db::query_scalar("SELECT COALESCE((SELECT id=$2 AND enabled AND expires_at>clock_timestamp() FROM native_base_gas_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1),false)").bind(org).bind(r.try_get::<Uuid,_>("gas_policy_id")?).fetch_one(&mut *tx).await?;
    let financial:bool=db::query_scalar("SELECT COALESCE((SELECT id=$2 AND enabled AND expires_at>clock_timestamp() FROM native_transfer_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1),false)").bind(org).bind(r.try_get::<Uuid,_>("financial_policy_id")?).fetch_one(&mut *tx).await?;
    if !gas || !financial {
        return Err(denied("the current financial or gas policy changed"));
    }
    compliance::check(&mut tx, org, r.try_get("wallet_id")?, &op.recipient).await?;
    let plan = transfers::Plan::BaseSponsored(op.clone());
    let unsigned = plan.unsigned()?;
    let child = p.wallet["child"]
        .as_str()
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(internal)?;
    let request=json!({"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","timestampMs":format!("{}000",now()),"organizationId":child,"parameters":{"signWith":op.owner,"payload":azums_providers::native::hex(&unsigned),"encoding":"PAYLOAD_ENCODING_HEXADECIMAL","hashFunction":"HASH_FUNCTION_KECCAK256"}}).to_string();
    let document = serde_json::to_string(&plan).map_err(|_| internal())?;
    let owner = decode(&r.try_get::<String, _>("owner_document")?)?;
    db::query("INSERT INTO native_transfers(id,organization_id,wallet_id,base_smart_account_id,environment,network,kind,merchant_reference,recipient,amount_raw,max_fee_raw,policy_id,plan_document,plan_sha256,unsigned_hex,customer_request,credential_id,nonce,asset_balance_raw,native_balance_raw,created_by,idempotency_hash,request_sha256,state,created_at,expires_at) VALUES($1,$2,$3,$4,'staging','base_sepolia','payout',$5,$6,$7::numeric,$8::numeric,$9,$10,$11,$12,$13,$14,$15,$16::numeric,$17::numeric,$18,$19,$20,'awaiting_signature',to_timestamp($21::bigint),to_timestamp($22::bigint))")
        .bind(transfer_id).bind(org).bind(r.try_get::<Uuid,_>("wallet_id")?).bind(r.try_get::<Uuid,_>("smart_account_id")?).bind(r.try_get::<String,_>("merchant_reference")?).bind(&op.recipient).bind(&op.amount_raw).bind(r.try_get::<String,_>("maximum")?).bind(r.try_get::<Uuid,_>("financial_policy_id")?).bind(&document).bind(crypto::hash(&document)).bind(azums_providers::native::hex(&unsigned)).bind(request).bind(p.wallet["credential_id"].as_str().ok_or_else(internal)?).bind(nonce).bind(owner["usdc_raw"].as_str().ok_or_else(internal)?).bind(owner["native_wei_raw"].as_str().ok_or_else(internal)?).bind(r.try_get::<Uuid,_>("created_by")?).bind(crypto::hash(&format!("base-sponsored:{id}"))).bind(r.try_get::<String,_>("intent_sha256")?).bind(now() as i64).bind(expiry as i64).execute(&mut *tx).await?;
    let operation = serde_json::to_string(op).map_err(|_| internal())?;
    let binding = p.binding.to_string();
    db::query("INSERT INTO native_base_paymaster_quotes(organization_id,request_id,transfer_id,operation_document,operation_sha256,quote_document,quote_sha256,admission_archive,admission_archive_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(org).bind(id).bind(transfer_id).bind(&operation).bind(crypto::hash(&operation)).bind(&binding).bind(crypto::hash(&binding)).bind(&p.archive).bind(crypto::hash(&p.archive)).execute(&mut *tx).await?;
    db::query("UPDATE native_base_paymaster_requests SET state='quoted',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
    event(&mut tx,org,"transfer",transfer_id,"transfer.awaiting_customer_signature",json!({"id":transfer_id,"kind":"payout","network":"base_sepolia","execution_model":"user_operation","amount_raw":op.amount_raw,"decimals":6,"testnet":true,"company_sponsorship_requested":true,"customer_signature_required":true,"ledger_credit_created":false})).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
pub(super) mod tests;
