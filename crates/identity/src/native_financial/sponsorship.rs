//! Company fee liability in the existing native financial admission transaction.
//! This module is being wired locally; no operator approval or key is provisioned.
use super::*;
use azums_providers::{
    native::sponsorship::{CompanyApproval, CompanyFeeSigner},
    native::usdc::SolanaUsdcTransfer,
};
use data_encoding::BASE64;

pub(super) fn operator(state: &IdentityState) -> Result<Option<CompanyFeeSigner>> {
    let Some(path) = native_wallets::private_setting("AZUMS_SOLANA_COMPANY_FEES_FILE") else {
        return Ok(None);
    };
    CompanyFeeSigner::load(
        &state.config.environment,
        std::path::Path::new(&path),
        now(),
    )
    .map(Some)
    .map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "company fee approval is unavailable",
        )
    })
}
fn required_operator(state: &IdentityState) -> Result<CompanyFeeSigner> {
    operator(state)?.ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "company fee sponsorship is not configured",
    ))
}

/// Only this module's genuine RPC preparation constructs an admission quote.
/// It is not deserialized from customer JSON or a provider callback.
pub(super) struct FeeQuote {
    approval: CompanyApproval,
    approval_sha256: String,
    fee_lamports: u64,
    balance_lamports: u64,
    balance_slot: u64,
    fee_slot: u64,
    observed_epoch: u64,
    unsigned_sha256: String,
}
impl FeeQuote {
    fn validate(&self, org: Uuid, plan: &SolanaUsdcTransfer, maximum: &str) -> Result<()> {
        self.approval.validate(now()).map_err(bad)?;
        let allowed = self.approval.allowance(org).map_err(bad)?;
        let limit = azums_providers::native::sponsorship::lamports(maximum).map_err(bad)?;
        let description = plan.description().map_err(bad)?;
        let minimum = description["source_observation_slot"]
            .as_u64()
            .ok_or_else(internal)?
            .max(
                description["destination_observation_slot"]
                    .as_u64()
                    .ok_or_else(internal)?,
            );
        if self.approval_sha256 != self.approval.digest().map_err(bad)?
            || self.unsigned_sha256 != azums_providers::digest(&plan.message().map_err(bad)?)
            || plan.fee_payer() != Some(self.approval.fee_payer.as_str())
            || self.observed_epoch > now()
            || now().saturating_sub(self.observed_epoch) > 60
            || self.balance_slot < minimum
            || self.fee_slot < minimum
            || self.fee_lamports == 0
            || self.fee_lamports > limit
            || self.balance_lamports < limit
            || limit
                > azums_providers::native::sponsorship::lamports(
                    &allowed.per_transfer_limit_lamports,
                )
                .map_err(bad)?
        {
            return Err(denied(
                "fresh exact company fee evidence and approved budget required",
            ));
        }
        Ok(())
    }
    fn document(&self) -> Value {
        json!({"network":"solana_devnet","fee_payer":self.approval.fee_payer,"approval_id":self.approval.approval_id,"approval_sha256":self.approval_sha256,"unsigned_sha256":self.unsigned_sha256,"fee_lamports":self.fee_lamports.to_string(),"balance_lamports":self.balance_lamports.to_string(),"balance_slot":self.balance_slot,"fee_slot":self.fee_slot,"observed_epoch":self.observed_epoch,"basis":"network_verified_rpc_observation","independent_finality_certified":false,"customer_collection_authorized":false})
    }
}

pub(super) async fn quote(
    state: &IdentityState,
    org: Uuid,
    original: SolanaUsdcTransfer,
    maximum: &str,
) -> Result<(SolanaUsdcTransfer, FeeQuote)> {
    let signer = required_operator(state)?;
    let approval = signer.approval().clone();
    approval.allowance(org).map_err(bad)?;
    let plan = original.with_fee_payer(&approval.fee_payer).map_err(bad)?;
    let observed_epoch = now();
    let evidence = observe_original(state, &plan).await?;
    let quote = FeeQuote {
        approval_sha256: approval.digest().map_err(bad)?,
        approval,
        fee_lamports: evidence.0,
        balance_lamports: evidence.1,
        balance_slot: evidence.2,
        fee_slot: evidence.3,
        observed_epoch,
        unsigned_sha256: azums_providers::digest(&plan.message().map_err(bad)?),
    };
    quote.validate(org, &plan, maximum)?;
    Ok((plan, quote))
}

/// Read-only original-message check. Never refreshes a signed blockhash or signs.
pub(super) async fn observe_original(
    state: &IdentityState,
    plan: &SolanaUsdcTransfer,
) -> Result<(u64, u64, u64, u64)> {
    let payer = plan
        .fee_payer()
        .ok_or_else(|| bad("original company fee payer required"))?;
    let description = plan.description().map_err(bad)?;
    let minimum = description["source_observation_slot"]
        .as_u64()
        .ok_or_else(internal)?
        .max(
            description["destination_observation_slot"]
                .as_u64()
                .ok_or_else(internal)?,
        );
    let rpc = native_wallets::alchemy(&state.config)?;
    rpc.verify_network(Network::SolanaDevnet)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "fee network identity unavailable",
            )
        })?;
    let config = json!({"encoding":"base64","commitment":"finalized","minContextSlot":minimum});
    let account = rpc
        .read(
            Network::SolanaDevnet,
            "getAccountInfo",
            json!([payer, config]),
        )
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "company fee balance unavailable",
            )
        })?;
    if account["value"]["owner"] != "11111111111111111111111111111111"
        || account["value"]["executable"] != false
        || account["value"]["data"] != json!(["", "base64"])
    {
        return Err(denied("ordinary existing company fee account required"));
    }
    let balance_slot = account["context"]["slot"]
        .as_u64()
        .filter(|n| *n >= minimum)
        .ok_or_else(|| conflict("company fee balance observation is stale"))?;
    if account["value"]["owner"] != "11111111111111111111111111111111"
        || account["value"]["executable"] != false
        || account["value"]["data"] != json!(["", "base64"])
    {
        return Err(denied(
            "existing ordinary system-owned company fee account required",
        ));
    }
    let balance = account["value"]["lamports"].as_u64().ok_or_else(internal)?;
    let fee=rpc.read(Network::SolanaDevnet,"getFeeForMessage",json!([BASE64.encode(&plan.message().map_err(bad)?),{"commitment":"finalized","minContextSlot":minimum}])).await.map_err(|_|Error(StatusCode::SERVICE_UNAVAILABLE,"original sponsored fee quote unavailable"))?;
    let fee_slot = fee["context"]["slot"]
        .as_u64()
        .filter(|n| *n >= minimum)
        .ok_or_else(|| conflict("original sponsored fee observation is stale"))?;
    let fee = fee["value"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or_else(|| conflict("original message expired or sponsored fee unavailable"))?;
    if balance_slot < minimum || fee_slot < minimum {
        return Err(conflict("company fee observation is stale"));
    }
    Ok((fee, balance, balance_slot, fee_slot))
}

pub(super) struct Admission<'a> {
    quote: &'a FeeQuote,
    policy_id: Uuid,
    day: String,
    maximum: String,
    expires: i64,
}
impl Admission<'_> {
    pub(super) fn approval_id(&self) -> Uuid {
        self.quote.approval.approval_id
    }
    pub(super) fn fee_payer(&self) -> &str {
        &self.quote.approval.fee_payer
    }
    pub(super) fn policy_id(&self) -> Uuid {
        self.policy_id
    }
    pub(super) fn expires(&self) -> i64 {
        self.expires
    }
}
/// Caller holds the organization row. All company admissions then lock this
/// fee-payer/day row; no path locks another organization's financial rows.
pub(super) async fn admit<'a>(
    tx: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    plan: &SolanaUsdcTransfer,
    quote: &'a FeeQuote,
    maximum: &str,
    financial_expiry: i64,
) -> Result<Admission<'a>> {
    quote.validate(org, plan, maximum)?;
    let current = required_operator(state)?;
    if current.approval().digest().map_err(bad)? != quote.approval_sha256 {
        return Err(conflict(
            "company approval changed; original quote is not current",
        ));
    }
    let p=db::query("SELECT id,enabled,daily_limit_lamports::text AS daily,per_transfer_limit_lamports::text AS per,floor(extract(epoch FROM expires_at))::bigint AS expiry FROM native_gas_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1 FOR UPDATE").bind(org).fetch_optional(&mut *tx).await?.ok_or_else(||denied("review a gas sponsorship policy first"))?;
    if !p.try_get::<bool, _>("enabled")? {
        return Err(denied("customer gas sponsorship policy is paused"));
    }
    let allowed = quote.approval.allowance(org).map_err(bad)?;
    let daily: String = p.try_get("daily")?;
    let per: String = p.try_get("per")?;
    let bounds: bool = db::query_scalar(
        "SELECT $1::numeric<=$2::numeric AND $3::numeric<=$4::numeric AND $2::numeric<=$5::numeric",
    )
    .bind(maximum)
    .bind(&per)
    .bind(&daily)
    .bind(&allowed.daily_limit_lamports)
    .bind(&allowed.per_transfer_limit_lamports)
    .fetch_one(&mut *tx)
    .await?;
    let expiry = financial_expiry
        .min(p.try_get("expiry")?)
        .min(i64::try_from(quote.approval.expires_at_epoch).map_err(|_| internal())?);
    if !bounds || expiry <= i64::try_from(now()).map_err(|_| internal())? {
        return Err(denied(
            "current finite customer and company gas limits required",
        ));
    }
    let document = quote.approval.document().map_err(bad)?.to_string();
    db::query("INSERT INTO native_company_fee_approvals(id,fee_payer,document,document_sha256,issued_at,expires_at) VALUES($1,$2,$3,$4,to_timestamp($5::bigint::double precision),to_timestamp($6::bigint::double precision)) ON CONFLICT(id) DO NOTHING").bind(quote.approval.approval_id).bind(&quote.approval.fee_payer).bind(&document).bind(&quote.approval_sha256).bind(i64::try_from(quote.approval.issued_at_epoch).map_err(|_|internal())?).bind(i64::try_from(quote.approval.expires_at_epoch).map_err(|_|internal())?).execute(&mut *tx).await?;
    let retained: String =
        db::query_scalar("SELECT document_sha256 FROM native_company_fee_approvals WHERE id=$1")
            .bind(quote.approval.approval_id)
            .fetch_one(&mut *tx)
            .await?;
    if retained != quote.approval_sha256 {
        return Err(conflict(
            "original company approval identity cannot be replaced",
        ));
    }
    lock_company(tx, &quote.approval.fee_payer).await?;
    // Waiting for another tenant must not make a once-fresh quote or cached
    // operator key current again. Re-read the private approval after the lock.
    quote.validate(org, plan, maximum)?;
    if required_operator(state)?.approval().digest().map_err(bad)? != quote.approval_sha256 {
        return Err(conflict("company approval changed while admission waited"));
    }
    if expiry <= i64::try_from(now()).map_err(|_| internal())? {
        return Err(denied("gas sponsorship expired while admission waited"));
    }
    let day: String = db::query_scalar("SELECT (clock_timestamp() AT TIME ZONE 'UTC')::date::text")
        .fetch_one(&mut *tx)
        .await?;
    db::query("INSERT INTO native_company_fee_days(fee_payer,budget_day) VALUES($1,$2::date) ON CONFLICT DO NOTHING").bind(&quote.approval.fee_payer).bind(&day).execute(&mut *tx).await?;
    db::query("SELECT fee_payer FROM native_company_fee_days WHERE fee_payer=$1 AND budget_day=$2::date FOR UPDATE").bind(&quote.approval.fee_payer).bind(&day).fetch_one(&mut *tx).await?;
    let held:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_company_fee_reservations WHERE fee_payer=$1 AND state='review')").bind(&quote.approval.fee_payer).fetch_one(&mut *tx).await?;
    if held {
        return Err(denied("company fee evidence requires review"));
    }
    let within:bool=db::query_scalar("SELECT COALESCE(sum(CASE WHEN state='reserved' THEN maximum_lamports WHEN state IN ('consumed','review') AND (closed_at AT TIME ZONE 'UTC')::date=$2::date THEN actual_lamports ELSE 0 END),0)+$3::numeric<=$4::numeric FROM native_company_fee_reservations WHERE fee_payer=$1").bind(&quote.approval.fee_payer).bind(&day).bind(maximum).bind(&quote.approval.global_daily_limit_lamports).fetch_one(&mut *tx).await?;
    let tenant:bool=db::query_scalar("SELECT COALESCE(sum(CASE WHEN state='reserved' THEN maximum_lamports WHEN state IN ('consumed','review') AND (closed_at AT TIME ZONE 'UTC')::date=$2::date THEN actual_lamports ELSE 0 END),0)+$3::numeric<=$4::numeric FROM native_company_fee_reservations WHERE organization_id=$1").bind(org).bind(&day).bind(maximum).bind(&daily).fetch_one(&mut *tx).await?;
    // Retain finalized fees newer than this balance observation as exposure too.
    // An older RPC balance cannot fund a second spend of already charged lamports.
    let balance:bool=db::query_scalar("SELECT COALESCE(sum(CASE WHEN r.state='reserved' THEN r.maximum_lamports WHEN r.state IN ('consumed','review') AND COALESCE((t.finalized_evidence::jsonb->>'position')::numeric>$2::numeric,true) THEN r.actual_lamports ELSE 0 END),0)+$3::numeric<=$4::numeric FROM native_company_fee_reservations r JOIN native_transfers t ON t.organization_id=r.organization_id AND t.id=r.transfer_id WHERE r.fee_payer=$1").bind(&quote.approval.fee_payer).bind(quote.balance_slot.to_string()).bind(maximum).bind(quote.balance_lamports.to_string()).fetch_one(&mut *tx).await?;
    if !within || !tenant || !balance {
        return Err(denied(
            "company balance or approved gas budget does not cover reservations",
        ));
    }
    Ok(Admission {
        quote,
        policy_id: p.try_get("id")?,
        day,
        maximum: maximum.into(),
        expires: expiry,
    })
}
/// Store after the original transfer insert, in the same still-locked transaction.
pub(super) async fn reserve(
    tx: &mut PgConnection,
    org: Uuid,
    id: Uuid,
    admission: &Admission<'_>,
) -> Result<()> {
    let document = admission.quote.document().to_string();
    db::query("INSERT INTO native_company_fee_reservations(transfer_id,organization_id,approval_id,fee_payer,gas_policy_id,budget_day,maximum_lamports,balance_lamports,observation,observation_sha256) VALUES($1,$2,$3,$4,$5,$6::date,$7::numeric,$8::numeric,$9,$10)").bind(id).bind(org).bind(admission.approval_id()).bind(admission.fee_payer()).bind(admission.policy_id).bind(&admission.day).bind(&admission.maximum).bind(admission.quote.balance_lamports.to_string()).bind(&document).bind(crypto::hash(&document)).execute(&mut *tx).await?;
    event(tx,org,"gas",id,"gas.fee_reserved",json!({"transfer_id":id,"approval_id":admission.approval_id(),"maximum_lamports":admission.maximum,"customer_collection_authorized":false,"customer_signing_authority_granted":false})).await
}

// A payer-wide lock also covers admissions straddling UTC midnight. The day row
// alone is insufficient because outstanding prior-day liability remains payable.
async fn lock_company(tx: &mut PgConnection, payer: &str) -> Result<()> {
    db::query("SELECT pg_advisory_xact_lock(hashtextextended('native-company-fee:'||$1,0))")
        .bind(payer)
        .execute(tx)
        .await?;
    Ok(())
}
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    expected_revision: i64,
    enabled: bool,
    daily_limit_lamports: String,
    per_transfer_limit_lamports: String,
    valid_for_seconds: u64,
}
pub(super) async fn read(state: &IdentityState, org: Uuid) -> Result<Value> {
    // An expired/unavailable operator allocation cannot hide retained liabilities.
    let allocation = operator(state).ok().flatten().and_then(|signer| {
        let a=signer.approval();
        a.allowance(org).ok().map(|v|json!({"approval_id":a.approval_id,"fee_payer":a.fee_payer,"daily_limit_lamports":v.daily_limit_lamports,"per_transfer_limit_lamports":v.per_transfer_limit_lamports,"expires_at_epoch":a.expires_at_epoch}))
    });
    let policy:Option<String>=db::query_scalar("SELECT json_build_object('id',id,'revision',revision,'enabled',enabled,'daily_limit_lamports',daily_limit_lamports::text,'per_transfer_limit_lamports',per_transfer_limit_lamports::text,'expires_at',expires_at)::text FROM native_gas_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1").bind(org).fetch_optional(&state.pool).await?;
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('transfer_id',transfer_id,'fee_payer',fee_payer,'maximum_lamports',maximum_lamports::text,'actual_lamports',actual_lamports::text,'state',state,'created_at',created_at,'closed_at',closed_at)::text FROM native_company_fee_reservations WHERE organization_id=$1 ORDER BY created_at DESC,transfer_id LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"network":"solana_devnet","allocation":allocation,"policy":policy.map(|v|decode(&v)).transpose()?,"reservations":rows.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"limit":100,"customer_signature_required":true,"customer_collection_authorized":false,"dispatch_enabled":transfers::dispatch_enabled(),"real_money_enabled":false,"base_paymaster_connected":base_sponsorship::preparation_available(state,org)}),
    )
}
pub(super) async fn change(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let input: Policy = parse(body)?;
    let daily =
        azums_providers::native::sponsorship::lamports(&input.daily_limit_lamports).map_err(bad)?;
    let per = azums_providers::native::sponsorship::lamports(&input.per_transfer_limit_lamports)
        .map_err(bad)?;
    if daily == 0
        || daily > 1_000_000_000
        || per == 0
        || per > 1_000_000
        || per > daily
        || !(60..=86400).contains(&input.valid_for_seconds)
    {
        return Err(bad("finite explicit Devnet gas policy required"));
    }
    let sha = crypto::hash(&serde_json::to_string(&input).map_err(|_| internal())?);
    let k = key(h)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let authorized:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND m.role IN ('owner','admin') AND u.email_verified AND u.mfa_cipher IS NOT NULL)").bind(org).bind(user).fetch_one(&mut *tx).await?;
    if !authorized {
        return Err(denied("current owner or administrator approval required"));
    }
    let prior:Option<String>=db::query_scalar("SELECT request_sha256 FROM native_gas_policies WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(&k).fetch_optional(&mut *tx).await?;
    if let Some(prior) = prior {
        if prior != sha {
            return Err(conflict("original gas policy intent differs"));
        }
        tx.commit().await?;
        return read(state, org).await;
    }
    let expiry = now()
        .checked_add(input.valid_for_seconds)
        .ok_or_else(internal)?;
    if input.enabled {
        let signer = required_operator(state)?;
        let a = signer.approval();
        let allowed = a.allowance(org).map_err(bad)?;
        if daily
            > azums_providers::native::sponsorship::lamports(&allowed.daily_limit_lamports)
                .map_err(bad)?
            || per
                > azums_providers::native::sponsorship::lamports(
                    &allowed.per_transfer_limit_lamports,
                )
                .map_err(bad)?
            || expiry > a.expires_at_epoch
        {
            return Err(denied(
                "customer policy exceeds the current company allocation",
            ));
        }
    }
    let revision: i64 = db::query_scalar(
        "SELECT COALESCE(max(revision),0) FROM native_gas_policies WHERE organization_id=$1",
    )
    .bind(org)
    .fetch_one(&mut *tx)
    .await?;
    if input.expected_revision != revision {
        return Err(conflict("gas policy changed; review its current revision"));
    }
    let id = Uuid::new_v4();
    db::query("INSERT INTO native_gas_policies(id,organization_id,revision,enabled,daily_limit_lamports,per_transfer_limit_lamports,created_by,expires_at,idempotency_hash,request_sha256) VALUES($1,$2,$3,$4,$5::numeric,$6::numeric,$7,to_timestamp($8::bigint::double precision),$9,$10)").bind(id).bind(org).bind(revision+1).bind(input.enabled).bind(&input.daily_limit_lamports).bind(&input.per_transfer_limit_lamports).bind(user).bind(i64::try_from(expiry).map_err(|_|internal())?).bind(k).bind(sha).execute(&mut *tx).await?;
    audit(&mut tx,Some(org),user,"native.gas_policy_reviewed",id,request,json!({"revision":revision+1,"enabled":input.enabled,"customer_signing_authority_granted":false,"customer_collection_authorized":false})).await?;
    tx.commit().await?;
    read(state, org).await
}
fn customer_bytes(signature: &transfers::Signature) -> Result<Vec<u8>> {
    if signature.fee_payer_signature.is_some() {
        return Err(bad("customer cannot supply a company fee signature"));
    }
    let mut bytes = azums_providers::native::unhex(&signature.r).map_err(bad)?;
    bytes.extend(azums_providers::native::unhex(&signature.s).map_err(bad)?);
    Ok(bytes)
}
// Caller holds the organization and original transfer. No provider effect occurs.
pub(super) async fn retain_customer(
    tx: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    plan: &SolanaUsdcTransfer,
    signature: &transfers::Signature,
) -> Result<()> {
    let bytes = customer_bytes(signature)?;
    plan.verify_customer_signature(&bytes).map_err(bad)?;
    let sha = azums_providers::digest(&bytes);
    let prior:Option<String>=db::query_scalar("SELECT signature_sha256 FROM native_company_fee_customer_proofs WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_optional(&mut *tx).await?;
    if let Some(prior) = prior {
        if prior != sha {
            return Err(conflict("original customer signature cannot be replaced"));
        }
        return Ok(());
    }
    let current: String =
        db::query_scalar("SELECT state FROM native_transfers WHERE organization_id=$1 AND id=$2")
            .bind(org)
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    if !matches!(
        current.as_str(),
        "awaiting_signature" | "signing" | "signing_unknown"
    ) {
        return Err(conflict(
            "original customer signature cannot be attached in this state",
        ));
    }
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("native-company-customer-proof:{org}:{id}"),
        &bytes,
    )
    .map_err(|_| internal())?;
    db::query("INSERT INTO native_company_fee_customer_proofs(transfer_id,organization_id,signature_cipher,signature_sha256) VALUES($1,$2,$3,$4)").bind(id).bind(org).bind(cipher).bind(sha).execute(&mut *tx).await?;
    if current == "awaiting_signature" {
        db::query("UPDATE native_transfers SET state='signing',signing_attempts=1,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
    }
    db::query("UPDATE native_transfers SET state='signing_unknown',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='signing'").bind(org).bind(id).execute(&mut *tx).await?;
    event(tx,org,"gas",id,"gas.customer_signature_retained",json!({"transfer_id":id,"customer_signing_repeated":false,"executable_transaction_released":false})).await
}
/// Checks the unchanged original operator approval and finite tenant opt-in.
/// Caller holds the organization lock; this acquires the payer-wide lock next.
async fn current_original(
    tx: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) -> Result<CompanyFeeSigner> {
    let signer = required_operator(state)?;
    let payer = signer.approval().fee_payer.clone();
    let approval_sha256 = signer.approval().digest().map_err(bad)?;
    signer.approval().allowance(org).map_err(bad)?;
    lock_company(tx, &payer).await?;
    let signer = required_operator(state)?;
    let a = signer.approval();
    a.allowance(org).map_err(bad)?;
    if a.fee_payer != payer || a.digest().map_err(bad)? != approval_sha256 {
        return Err(denied("original company approval changed while waiting"));
    }
    let original=db::query("SELECT r.maximum_lamports::text AS maximum,a.document_sha256,t.company_fee_payer,t.company_fee_approval_id,t.gas_policy_id FROM native_transfers t JOIN native_company_fee_reservations r ON r.organization_id=t.organization_id AND r.transfer_id=t.id JOIN native_company_fee_approvals a ON a.id=r.approval_id JOIN native_gas_policies p ON p.organization_id=t.organization_id AND p.id=t.gas_policy_id WHERE t.organization_id=$1 AND t.id=$2 AND r.state='reserved' AND t.expires_at>clock_timestamp() AND p.enabled AND p.expires_at>clock_timestamp() AND p.revision=(SELECT max(revision) FROM native_gas_policies WHERE organization_id=$1) AND EXISTS(SELECT 1 FROM native_transfer_policies f WHERE f.id=t.policy_id AND f.organization_id=t.organization_id AND f.enabled AND f.expires_at>clock_timestamp() AND f.revision=(SELECT max(revision) FROM native_transfer_policies WHERE organization_id=$1))").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(||denied("original sponsorship is expired, paused or requires review"))?;
    if original.try_get::<String, _>("document_sha256")? != a.digest().map_err(bad)?
        || original.try_get::<Uuid, _>("company_fee_approval_id")? != a.approval_id
        || original.try_get::<String, _>("company_fee_payer")? != a.fee_payer
    {
        return Err(denied("original company approval is no longer current"));
    }
    let held:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_company_fee_reservations WHERE fee_payer=$1 AND state='review')").bind(&a.fee_payer).fetch_one(&mut *tx).await?;
    if held {
        return Err(denied("company fee evidence requires review"));
    }
    Ok(signer)
}
/// Complete only a durably retained customer signature. The full signature and
/// internal transaction identity commit atomically and are never returned here.
pub(super) async fn complete(state: &IdentityState, org: Uuid, id: Uuid) -> Result<()> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let r=db::query("SELECT state,plan_document,signature_cipher,max_fee_raw::text FROM native_transfers WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    if r.try_get::<Option<Vec<u8>>, _>("signature_cipher")?
        .is_some()
    {
        tx.commit().await?;
        return Ok(());
    }
    if !matches!(
        r.try_get::<String, _>("state")?.as_str(),
        "signing" | "signing_unknown"
    ) {
        return Err(conflict("original retained customer proof is not ready"));
    }
    new_work(&mut tx, state, org).await?;
    compliance::check_original(&mut tx, org, id).await?;
    let signer = current_original(&mut tx, state, org, id).await?;
    let plan: transfers::Plan =
        serde_json::from_str(&r.try_get::<String, _>("plan_document")?).map_err(|_| internal())?;
    let transfers::Plan::SolanaDevnet(plan) = &plan else {
        return Err(bad("native Solana sponsorship required"));
    };
    let proof=db::query("SELECT signature_cipher,signature_sha256 FROM native_company_fee_customer_proofs WHERE organization_id=$1 AND transfer_id=$2").bind(org).bind(id).fetch_optional(&mut *tx).await?.ok_or_else(missing)?;
    let customer = crypto::unseal(
        &state.config.identity_key,
        &format!("native-company-customer-proof:{org}:{id}"),
        &proof.try_get::<Vec<u8>, _>("signature_cipher")?,
    )
    .map_err(|_| internal())?;
    if customer.len() != 64
        || azums_providers::digest(&customer) != proof.try_get::<String, _>("signature_sha256")?
    {
        return Err(internal());
    }
    let fee = signer
        .sign_exact_after_admission(
            org,
            plan,
            &customer,
            &r.try_get::<String, _>("max_fee_raw")?,
            now(),
        )
        .map_err(bad)?;
    let signed = plan
        .verify_sponsored_signatures(&customer, &fee)
        .map_err(bad)?;
    let signature = transfers::Signature {
        r: azums_providers::native::hex(&customer[..32]),
        s: azums_providers::native::hex(&customer[32..]),
        v: "00".into(),
        fee_payer_signature: Some(azums_providers::native::hex(&fee)),
        event_account_signature: None,
    };
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("native-signature:{org}:{id}"),
        &serde_json::to_vec(&signature).map_err(|_| internal())?,
    )
    .map_err(|_| internal())?;
    db::query("UPDATE native_transfers SET state='signed',signature_cipher=$3,transaction_id=$4,updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(org).bind(id).bind(cipher).bind(signed.id()).execute(&mut *tx).await?;
    event(&mut tx,org,"gas",id,"gas.company_signature_retained",json!({"transfer_id":id,"customer_signing_repeated":false,"executable_transaction_released":false})).await?;
    tx.commit().await?;
    Ok(())
}
pub(super) async fn has_customer(state: &IdentityState, org: Uuid, id: Uuid) -> Result<bool> {
    db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_company_fee_customer_proofs WHERE organization_id=$1 AND transfer_id=$2)").bind(org).bind(id).fetch_one(&state.pool).await.map_err(Into::into)
}

// Read-only dispatch observation of the ORIGINAL message. No new blockhash.
pub(super) async fn refresh(
    state: &IdentityState,
    org: Uuid,
    plan: &SolanaUsdcTransfer,
    maximum: &str,
) -> Result<FeeQuote> {
    let signer = required_operator(state)?;
    let approval = signer.approval().clone();
    let observed_epoch = now();
    let (fee_lamports, balance_lamports, balance_slot, fee_slot) =
        observe_original(state, plan).await?;
    let quote = FeeQuote {
        approval_sha256: approval.digest().map_err(bad)?,
        approval,
        fee_lamports,
        balance_lamports,
        balance_slot,
        fee_slot,
        observed_epoch,
        unsigned_sha256: azums_providers::digest(&plan.message().map_err(bad)?),
    };
    quote.validate(org, plan, maximum)?;
    Ok(quote)
}
pub(super) async fn check_dispatch(
    tx: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    plan: &SolanaUsdcTransfer,
    quote: &FeeQuote,
    maximum: &str,
) -> Result<()> {
    quote.validate(org, plan, maximum)?;
    let signer = current_original(tx, state, org, id).await?;
    quote.validate(org, plan, maximum)?;
    if signer.approval().digest().map_err(bad)? != quote.approval_sha256 {
        return Err(conflict(
            "company dispatch observation no longer matches approval",
        ));
    }
    let a = signer.approval();
    let global:bool=db::query_scalar("SELECT COALESCE(sum(CASE WHEN state='reserved' THEN maximum_lamports WHEN state IN ('consumed','review') AND (closed_at AT TIME ZONE 'UTC')::date=(clock_timestamp() AT TIME ZONE 'UTC')::date THEN actual_lamports ELSE 0 END),0)<=$2::numeric FROM native_company_fee_reservations WHERE fee_payer=$1").bind(&a.fee_payer).bind(&a.global_daily_limit_lamports).fetch_one(&mut *tx).await?;
    let tenant:bool=db::query_scalar("SELECT COALESCE(sum(CASE WHEN r.state='reserved' THEN r.maximum_lamports WHEN r.state IN ('consumed','review') AND (r.closed_at AT TIME ZONE 'UTC')::date=(clock_timestamp() AT TIME ZONE 'UTC')::date THEN r.actual_lamports ELSE 0 END),0)<=(SELECT daily_limit_lamports FROM native_gas_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1) FROM native_company_fee_reservations r WHERE r.organization_id=$1").bind(org).fetch_one(&mut *tx).await?;
    let covered:bool=db::query_scalar("SELECT COALESCE(sum(CASE WHEN r.state='reserved' THEN r.maximum_lamports WHEN r.state IN ('consumed','review') AND COALESCE((t.finalized_evidence::jsonb->>'position')::numeric>$2::numeric,true) THEN r.actual_lamports ELSE 0 END),0)<=$3::numeric FROM native_company_fee_reservations r JOIN native_transfers t ON t.organization_id=r.organization_id AND t.id=r.transfer_id WHERE r.fee_payer=$1").bind(&a.fee_payer).bind(quote.balance_slot.to_string()).bind(quote.balance_lamports.to_string()).fetch_one(&mut *tx).await?;
    if !global || !tenant || !covered {
        return Err(denied(
            "current company balance and approved budgets must cover all retained liabilities",
        ));
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests;
