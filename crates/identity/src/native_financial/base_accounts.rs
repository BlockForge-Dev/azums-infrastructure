//! Existing customer-owned smart-account registration. No creation or execution.
use super::*;
use azums_providers::native::paymaster::{ApprovedAccountCode, OwnedLightAccount};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    wallet_id: Uuid,
    address: String,
    salt: String,
}
pub(super) fn code(state: &IdentityState) -> Result<ApprovedAccountCode> {
    let path = std::env::var_os("AZUMS_BASE_ACCOUNT_CODE_FILE").ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "Base account verification is unavailable",
    ))?;
    ApprovedAccountCode::load(&state.config.environment, std::path::Path::new(&path)).map_err(
        |_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Base account verification is unavailable",
            )
        },
    )
}
pub(super) async fn list(state: &IdentityState, org: Uuid) -> Result<Value> {
    let rows:Vec<String>=db::query_scalar("SELECT json_build_object('id',a.id,'wallet_id',a.wallet_id,'network','base_sepolia','address',a.address,'owner_address',a.owner_address,'salt',a.salt,'account_type','light_account_v2.0.0','created_at',a.created_at,'source_wallet_state',e.state,'observation_status',CASE WHEN e.state<>'connected' OR r.expires_at<=clock_timestamp() THEN 'review' WHEN p.document IS NULL THEN 'not_recorded' WHEN (p.document::jsonb->>'observed_at_epoch')::numeric<extract(epoch FROM clock_timestamp())-60 THEN 'stale' ELSE 'observed' END,'observed_at_epoch',(p.document::jsonb->>'observed_at_epoch')::bigint,'position',(p.document::jsonb->>'position')::bigint,'block_hash',p.document::jsonb->>'block_hash','nonce',p.document::jsonb->>'nonce','usdc_raw',p.document::jsonb->>'usdc_raw','native_wei_raw',p.document::jsonb->>'native_wei_raw','decimals',6,'ownership_verified_as_of',p.document::jsonb->'ownership_verified','provider_sponsorship_verified',false,'financial_admission_authorized',false)::text FROM native_base_smart_accounts a JOIN native_wallet_accounts w ON w.organization_id=a.organization_id AND w.id=a.wallet_id JOIN native_wallet_enrollments e ON e.organization_id=w.organization_id AND e.id=w.enrollment_id LEFT JOIN LATERAL(SELECT p.document,p.code_review_id FROM native_base_account_observations p WHERE p.organization_id=a.organization_id AND p.smart_account_id=a.id ORDER BY p.recorded_at DESC,p.id DESC LIMIT 1)p ON true LEFT JOIN native_base_code_reviews r ON r.id=p.code_review_id WHERE a.organization_id=$1 ORDER BY a.created_at DESC,a.id DESC LIMIT 100").bind(org).fetch_all(&state.pool).await?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"accounts":rows.iter().map(|v|decode(v)).collect::<Result<Vec<_>>>()?,"limit":100,"registration_available":code(state).is_ok()&&native_wallets::alchemy(&state.config).is_ok(),"execution_available":false,"real_money_enabled":false}),
    )
}
struct Registration {
    input: Create,
    owner: String,
    review: String,
    proof: Value,
}
impl Registration {
    fn verified(
        input: Create,
        review: &ApprovedAccountCode,
        proof: OwnedLightAccount,
    ) -> Result<Self> {
        proof
            .validate(review, proof.owner(), &input.address, now())
            .map_err(|_| conflict("Base account verification expired"))?;
        Ok(Self {
            input,
            owner: proof.owner().to_ascii_lowercase(),
            review: review.original_document().map_err(|_| internal())?,
            proof: proof.document(),
        })
    }
}
fn intent(input: &Create) -> String {
    crypto::hash(
        &json!({"wallet_id":input.wallet_id,"address":input.address,"salt":input.salt}).to_string(),
    )
}
async fn replay(state: &IdentityState, org: Uuid, k: &str, sha: &str) -> Result<Option<Value>> {
    let original:Option<String>=db::query_scalar("SELECT request_sha256 FROM native_base_smart_accounts WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(k).fetch_optional(&state.pool).await?;
    if let Some(old) = original {
        if old != sha {
            return Err(conflict("original smart account intent differs"));
        }
        return list(state, org).await.map(Some);
    }
    Ok(None)
}
async fn retain(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    k: &str,
    registration: Registration,
    request: Uuid,
) -> Result<Value> {
    let r = registration;
    let sha = intent(&r.input);
    let mut tx = state.pool.begin().await?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
    if !active {
        return Err(denied("workspace restrictions prevent registration"));
    }
    let actor = operations::authenticate_org(&mut tx, h, org, &state.config).await?;
    operations::require(&actor, "payouts:approve", true)?;
    operations::require(&actor, "wallets:read", false)?;
    if actor.workflow_owner() != Some(user) {
        return Err(denied_human());
    }
    if let Some(old)=db::query_scalar::<_,String>("SELECT request_sha256 FROM native_base_smart_accounts WHERE organization_id=$1 AND idempotency_hash=$2").bind(org).bind(k).fetch_optional(&mut *tx).await?{
        if old!=sha{return Err(conflict("original smart account intent differs"));}
        tx.commit().await?;return list(state,org).await;
    }
    let review = decode(&r.review)?;
    let review_id = uid(review["approval_id"].as_str().ok_or_else(internal)?)?;
    let review_sha = crypto::hash(&r.review);
    if r.proof["code_approval_sha256"] != review_sha {
        return Err(conflict("original code review differs"));
    }
    db::query("INSERT INTO native_base_code_reviews(id,environment,document,document_sha256,issued_at,expires_at) VALUES($1,'staging',$2,$3,to_timestamp($4::bigint::double precision),to_timestamp($5::bigint::double precision)) ON CONFLICT(id) DO NOTHING").bind(review_id).bind(&r.review).bind(&review_sha).bind(review["issued_at_epoch"].as_i64().ok_or_else(internal)?).bind(review["expires_at_epoch"].as_i64().ok_or_else(internal)?).execute(&mut *tx).await?;
    let retained: String =
        db::query_scalar("SELECT document_sha256 FROM native_base_code_reviews WHERE id=$1")
            .bind(review_id)
            .fetch_one(&mut *tx)
            .await?;
    if retained != review_sha {
        return Err(conflict("review identity cannot be replaced"));
    }
    let existing:Option<(Uuid,String)>=db::query_as("SELECT id,address FROM native_base_smart_accounts WHERE organization_id=$1 AND wallet_id=$2 AND salt=$3").bind(org).bind(r.input.wallet_id).bind(&r.input.salt).fetch_optional(&mut *tx).await?;
    let id = if let Some((id, address)) = existing {
        if address != r.input.address {
            return Err(conflict("original customer account address differs"));
        }
        id
    } else {
        let id = Uuid::new_v4();
        let taken: bool = db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM native_base_smart_accounts WHERE address=$1)",
        )
        .bind(&r.input.address)
        .fetch_one(&mut *tx)
        .await?;
        if taken {
            return Err(conflict("account registration requires review"));
        }
        db::query("INSERT INTO native_base_smart_accounts(id,organization_id,wallet_id,environment,address,owner_address,salt,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,'staging',$4,$5,$6,$7,$8,$9)").bind(id).bind(org).bind(r.input.wallet_id).bind(&r.input.address).bind(&r.owner).bind(&r.input.salt).bind(user).bind(k).bind(&sha).execute(&mut *tx).await?;
        id
    };
    let doc = r.proof.to_string();
    db::query("INSERT INTO native_base_account_observations(id,organization_id,smart_account_id,code_review_id,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(smart_account_id,document_sha256) DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(id).bind(review_id).bind(&doc).bind(crypto::hash(&doc)).execute(&mut *tx).await?;
    audit(&mut tx,Some(org),user,"native.base_account_observed",id,request,json!({"code_review_id":review_id,"financial_admission_authorized":false,"signing_authority_granted":false})).await?;
    tx.commit().await?;
    list(state, org).await
}
pub(super) async fn register(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let mut input: Create = parse(body)?;
    azums_providers::native::evm_address(&input.address)
        .map_err(|_| bad("valid existing smart account address required"))?;
    input.address = input.address.to_ascii_lowercase();
    let salt = input
        .salt
        .parse::<u64>()
        .map_err(|_| bad("canonical account salt required"))?;
    if salt.to_string() != input.salt {
        return Err(bad("canonical account salt required"));
    }
    let k = key(h)?;
    let sha = intent(&input);
    if let Some(original) = replay(state, org, &k, &sha).await? {
        return Ok(original);
    }
    let review = code(state)?;
    let mut conn = state.pool.acquire().await?;
    rate(&mut conn, &format!("native-base-account-observe:{org}"), 2).await?;
    rate(&mut conn, "native-base-account-observe-global", 20).await?;
    drop(conn);
    let wallet = wallet_control(state, org, input.wallet_id).await?;
    if wallet["network"] != "base_sepolia" {
        return Err(bad("a customer Base wallet is required"));
    }
    let owner = wallet["address"].as_str().ok_or_else(internal)?;
    let proof = native_wallets::alchemy(&state.config)?
        .observe_light_account(&review, owner, &input.address, &input.salt)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "the existing smart account could not be verified",
            )
        })?;
    // Revoked or changed operator files cannot be cached through a slow RPC read.
    let current = code(state)?;
    retain(
        state,
        org,
        user,
        h,
        &k,
        Registration::verified(input, &current, proof)?,
        request,
    )
    .await
}

#[cfg(test)]
pub(super) mod tests;
