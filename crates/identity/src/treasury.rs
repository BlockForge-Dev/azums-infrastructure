//! Reviewed, customer-funded sweeps of retained RPC fixtures. Never auto-sign.
use super::*;
use azums_signer::treasury::Challenge;
use db::postgres::PgRow;
use serde::{Deserialize, Serialize};

// Queue local hot-tenant evaluations before taking a scarce SQL connection.
// Fixed stripes bound memory; the SQL organization lock remains authoritative
// across API processes and workers. Cancellation drops the guard normally.
pub(super) async fn evaluation_gate(org: Uuid) -> tokio::sync::MutexGuard<'static, ()> {
    static GATES: OnceLock<[tokio::sync::Mutex<()>; 256]> = OnceLock::new();
    let gates = GATES.get_or_init(|| std::array::from_fn(|_| tokio::sync::Mutex::new(())));
    gates[usize::from(org.as_bytes()[0])].lock().await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Register {
    wallet_id: Uuid,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirm {
    expected_revision: i64,
    customer_signature: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    expected_revision: i64,
    enabled: bool,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    collection_id: Uuid,
    treasury_id: Uuid,
    min_confirmed_raw: String,
    token_residual_raw: String,
    max_sweep_raw: String,
    daily_cap_raw: String,
    max_fee_raw: String,
    modeled_native_balance_raw: String,
    native_residual_raw: String,
    interval_seconds: i64,
    proposal_ttl_seconds: i64,
    mode: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attach {
    scenario: String,
}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn manage(a: &signers::Actor<'_>) -> Result<()> {
    if a.key.is_some() || !matches!(a.role, "owner" | "admin") {
        return Err(denied(
            "owner/admin MFA session required for treasury management",
        ));
    }
    Ok(())
}
fn parse_doc<T: serde::de::DeserializeOwned>(r: &PgRow, name: &str) -> Result<T> {
    serde_json::from_str(&r.try_get::<String, _>(name)?).map_err(|_| internal())
}
async fn treasury_row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT * FROM fixture_treasuries WHERE organization_id=$1 AND id=$2")
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(missing)
}
async fn rule_row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT * FROM fixture_sweep_rules WHERE organization_id=$1 AND id=$2")
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(missing)
}
async fn proposal_row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT *,amount_raw::text AS amount FROM fixture_sweep_proposals WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_optional(c).await?.ok_or_else(missing)
}
fn treasury_view(r: &PgRow) -> Result<Value> {
    Ok(
        json!({"id":r.try_get::<Uuid,_>("id")?,"wallet_id":r.try_get::<Uuid,_>("wallet_id")?,"network_id":r.try_get::<String,_>("network_id")?,"recipient_reference":r.try_get::<String,_>("recipient_reference")?,"challenge":parse_doc::<Value>(r,"challenge")?,"challenge_sha256":r.try_get::<String,_>("challenge_sha256")?,"status":r.try_get::<String,_>("status")?,"revision":r.try_get::<i64,_>("revision")?,"customer_signature":r.try_get::<Option<String>,_>("customer_signature")?,"chain_ownership_verified":false,"payout_compatible":r.try_get::<String,_>("recipient_reference")?==format!("fixture_wallet_tr_{}",r.try_get::<Uuid,_>("wallet_id")?.simple())}),
    )
}
fn rule_view(r: &PgRow) -> Result<Value> {
    Ok(
        json!({"id":r.try_get::<Uuid,_>("id")?,"wallet_id":r.try_get::<Uuid,_>("wallet_id")?,"asset_id":r.try_get::<String,_>("asset_id")?,"asset_version":r.try_get::<String,_>("asset_version")?,"document":r.try_get::<String,_>("document")?,"document_sha256":r.try_get::<String,_>("document_sha256")?,"monitoring":r.try_get::<bool,_>("monitoring")?,"revision":r.try_get::<i64,_>("revision")?,"auto_execution_enabled":false}),
    )
}
fn proposal_view(r: &PgRow) -> Result<Value> {
    Ok(
        json!({"id":r.try_get::<Uuid,_>("id")?,"rule_id":r.try_get::<Uuid,_>("rule_id")?,"amount_raw":r.try_get::<String,_>("amount")?,"state":r.try_get::<String,_>("state")?,"payout_id":r.try_get::<Option<Uuid>,_>("payout_id")?,"expires_at":r.try_get::<i64,_>("expires_at")?,"plan":r.try_get::<String,_>("plan")?,"plan_sha256":r.try_get::<String,_>("plan_sha256")?,"mode":"MANUAL_SWEEP_ONLY","actual_sweep_verified":false}),
    )
}
async fn record(
    c: &mut PgConnection,
    org: Uuid,
    rule: Uuid,
    proposal: Option<Uuid>,
    payload: Value,
) -> Result<()> {
    let raw = encode(&payload)?;
    db::query("INSERT INTO fixture_sweep_events(id,organization_id,rule_id,proposal_id,payload,payload_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(Uuid::new_v4()).bind(org).bind(rule).bind(proposal).bind(&raw).bind(crypto::hash(&raw)).execute(c).await?;
    Ok(())
}
async fn treasury_current(
    c: &mut PgConnection,
    org: Uuid,
    t: &PgRow,
    revision: i64,
) -> Result<bool> {
    let current:bool=db::query_scalar("SELECT w.state='provisioned_fixture' AND b.status='connected' AND b.mode='fixture_protocol_signing' AND b.revision=w.binding_revision AND b.revision=$3 FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND w.id=$2").bind(org).bind(t.try_get::<Uuid,_>("wallet_id")?).bind(t.try_get::<i64,_>("binding_revision")?).fetch_one(c).await?;
    let compatible = t.try_get::<String, _>("recipient_reference")?
        == format!(
            "fixture_wallet_tr_{}",
            t.try_get::<Uuid, _>("wallet_id")?.simple()
        );
    Ok(current
        && compatible
        && t.try_get::<String, _>("status")? == "verified_fixture"
        && t.try_get::<i64, _>("revision")? == revision)
}
async fn rule_authorized(c: &mut PgConnection, org: Uuid, r: &PgRow) -> Result<bool> {
    let allowed:bool=db::query_scalar("SELECT o.status='active' AND EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=o.id AND m.user_id=$2 AND m.active AND m.role IN ('owner','admin') AND u.email_verified AND u.mfa_cipher IS NOT NULL) FROM organizations o WHERE o.id=$1").bind(org).bind(r.try_get::<Uuid,_>("created_by")?).fetch_one(&mut *c).await?;
    let t = treasury_row(c, org, r.try_get("treasury_id")?).await?;
    let source:bool=db::query_scalar("SELECT w.state='provisioned_fixture' AND b.status='connected' AND b.mode='fixture_protocol_signing' AND b.revision=w.binding_revision FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND w.id=$2").bind(org).bind(r.try_get::<Uuid,_>("wallet_id")?).fetch_one(&mut *c).await?;
    Ok(allowed && source && treasury_current(c, org, &t, r.try_get("treasury_revision")?).await?)
}
async fn numeric(c: &mut PgConnection, sql: &str, left: &str, right: &str) -> Result<String> {
    Ok(db::query_scalar(sql)
        .bind(left)
        .bind(right)
        .fetch_one(c)
        .await?)
}
async fn minimum(c: &mut PgConnection, a: &str, b: &str) -> Result<String> {
    numeric(c, "SELECT least($1::numeric,$2::numeric)::text", a, b).await
}
async fn remainder(c: &mut PgConnection, a: &str, b: &str) -> Result<String> {
    numeric(c, "SELECT greatest($1::numeric-$2::numeric,0)::text", a, b).await
}

// Every caller holds the organization lock. Refresh canonical index evidence in
// this same transaction; the asynchronous collection matcher may be behind.
async fn evaluate(c: &mut PgConnection, org: Uuid, id: Uuid, environment: &str) -> Result<Value> {
    let r = rule_row(c, org, id).await?;
    let rule: Rule = parse_doc(&r, "document")?;
    let wallet: Uuid = r.try_get("wallet_id")?;
    let expired=db::query("UPDATE fixture_sweep_proposals SET state='released' WHERE organization_id=$1 AND state='held' AND payout_id IS NULL AND expires_at<=extract(epoch FROM clock_timestamp()) RETURNING id,rule_id").bind(org).fetch_all(&mut *c).await?;
    for p in expired {
        record(
            c,
            org,
            p.try_get("rule_id")?,
            Some(p.try_get("id")?),
            json!({"action":"unattached_proposal_expired","allocation_state":"released"}),
        )
        .await?;
    }
    let reason=if !rule_authorized(c,org,&r).await? {Some("authority_changed")}
    else if db::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM fixture_sweep_proposals WHERE organization_id=$1 AND wallet_id=$2 AND state IN ('held','unknown')) OR EXISTS(SELECT 1 FROM payouts WHERE organization_id=$1 AND wallet_id=$2 AND reservation_held)").bind(org).bind(wallet).fetch_one(&mut *c).await? {Some("source_reserved_or_unknown")}
    else {None};
    if let Some(reason) = reason {
        return evaluation_reason(c, org, id, reason).await;
    }
    collections::ensure_current(c, org, environment).await?;
    let conflict:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM collection_movements WHERE organization_id=$1 AND registration_id=$2 AND state IN ('evidence_conflict','orphaned_fixture'))").bind(org).bind(rule.collection_id).fetch_one(&mut *c).await?;
    if conflict {
        return evaluation_reason(c, org, id, "deposit_evidence_requires_review").await;
    }
    let asset: String = r.try_get("asset_id")?;
    let rows=db::query("SELECT e.id,e.payload_sha256,((m.data->>'amount_raw')::numeric-coalesce((SELECT sum(a.amount_raw) FROM fixture_sweep_allocations a JOIN fixture_sweep_proposals p ON p.organization_id=a.organization_id AND p.id=a.proposal_id WHERE a.organization_id=e.organization_id AND a.event_id=e.id AND p.state IN ('held','settled','unknown')),0))::text AS unused FROM collection_events e JOIN collection_movements m ON m.organization_id=e.organization_id AND m.id=e.movement_id WHERE e.organization_id=$1 AND m.registration_id=$2 AND m.state='attributed_fixture' ORDER BY e.created_at,e.id LIMIT 1001").bind(org).bind(rule.collection_id).fetch_all(&mut *c).await?;
    if rows.len() > 1000 {
        return Err(bad("sweep deposit evidence exceeds bounded fixture limit"));
    }
    let mut funds = "0".to_owned();
    let mut available = vec![];
    for e in rows {
        // SQL numeric stays an exact decimal string at the wire boundary.
        let amount: String = e.try_get("unused")?;
        if amount.starts_with('-') {
            return evaluation_reason(c, org, id, "deposit_allocation_requires_review").await;
        }
        funds = checkout_model::add(&funds, &amount).map_err(bad)?;
        if amount != "0" {
            available.push((
                e.try_get::<Uuid, _>("id")?,
                e.try_get::<String, _>("payload_sha256")?,
                amount,
            ));
        }
    }
    // Ordinary payouts have no deposit allocation ledger. Subtract every
    // unresolved/finalized debit conservatively before making a sweep plan.
    let debit:String=db::query_scalar("SELECT coalesce(sum(p.amount_raw::numeric),0)::text FROM payouts p WHERE p.organization_id=$1 AND p.wallet_id=$2 AND p.asset_id=$3 AND (p.reservation_held OR p.state='chain_finalized_fixture' OR p.dispatch_attempts>0 AND p.state<>'failed_confirmed_fixture') AND NOT EXISTS(SELECT 1 FROM fixture_sweep_proposals s WHERE s.organization_id=p.organization_id AND s.payout_id=p.id)").bind(org).bind(wallet).bind(&asset).fetch_one(&mut *c).await?;
    funds = remainder(c, &funds, &debit).await?;
    let below = minimum(c, &funds, &rule.min_confirmed_raw).await? != rule.min_confirmed_raw;
    if below {
        return evaluation_reason(
            c,
            org,
            id,
            "confirmed_balance_below_threshold_or_pending_finality",
        )
        .await;
    }
    let fee = azums_signer::payout::fee(
        &azums_registry::asset(&asset, &r.try_get::<String, _>("asset_version")?)
            .map_err(bad)?
            .network_id,
    )
    .map_err(bad)?
    .1;
    if rule.max_fee_raw.parse::<u64>().map_err(|_| internal())? < fee {
        return evaluation_reason(c, org, id, "fee_threshold_exceeded").await;
    }
    let spent:String=db::query_scalar("SELECT (coalesce(sum(CASE WHEN dispatch_attempts>0 THEN (template::jsonb->>'estimated_fee_raw')::numeric ELSE 0 END),0))::text FROM payouts WHERE organization_id=$1 AND wallet_id=$2").bind(org).bind(wallet).fetch_one(&mut *c).await?;
    let needed = checkout_model::add(
        &checkout_model::add(&spent, &fee.to_string()).map_err(bad)?,
        &rule.native_residual_raw,
    )
    .map_err(bad)?;
    if minimum(c, &rule.modeled_native_balance_raw, &needed).await? != needed {
        return evaluation_reason(c, org, id, "insufficient_modeled_native_gas_or_residual").await;
    }
    let day = azums_signer::now() / 86400;
    let used:String=db::query_scalar("SELECT coalesce(sum(amount_raw),0)::text FROM fixture_sweep_proposals WHERE organization_id=$1 AND asset_id=$2 AND budget_day=$3 AND state<>'released'").bind(org).bind(&asset).bind(day).fetch_one(&mut *c).await?;
    let after_residual = remainder(c, &funds, &rule.token_residual_raw).await?;
    let bounded = minimum(c, &after_residual, &rule.max_sweep_raw).await?;
    let remaining_cap = remainder(c, &rule.daily_cap_raw, &used).await?;
    let amount = minimum(c, &bounded, &remaining_cap).await?;
    if amount == "0" {
        return evaluation_reason(c, org, id, "daily_cap_or_token_residual_exhausted").await;
    }
    let mut left = amount.clone();
    let mut allocations = vec![];
    for (event, sha, unused) in available {
        if left == "0" {
            break;
        }
        let part = minimum(c, &left, &unused).await?;
        left = remainder(c, &left, &part).await?;
        allocations.push(json!({"event_id":event,"payload_sha256":sha,"amount_raw":part}));
    }
    if left != "0" {
        return Err(internal());
    }
    let t = treasury_row(c, org, rule.treasury_id).await?;
    let proposal = Uuid::new_v4();
    let expiry = azums_signer::now() + rule.proposal_ttl_seconds;
    let plan = json!({"proposal_id":proposal,"rule_id":id,"rule_sha256":r.try_get::<String,_>("document_sha256")?,"rule_revision":r.try_get::<i64,_>("revision")?,"treasury_id":rule.treasury_id,"treasury_revision":r.try_get::<i64,_>("treasury_revision")?,"recipient_reference":t.try_get::<String,_>("recipient_reference")?,"wallet_id":wallet,"asset_id":asset,"asset_version":r.try_get::<String,_>("asset_version")?,"amount_raw":amount,"max_fee_raw":rule.max_fee_raw,"quoted_fee_raw":fee.to_string(),"allocations":allocations,"source_available_raw":funds,"token_residual_raw":rule.token_residual_raw,"partial_sweep":amount!=after_residual,"expires_at":expiry,"mode":"MANUAL_SWEEP_ONLY","native_balance_verified":false,"actual_sweep_verified":false});
    let raw = encode(&plan)?;
    billing_meter::new_parent(c, org, environment).await?;
    db::query("INSERT INTO fixture_sweep_proposals(id,organization_id,rule_id,rule_revision,wallet_id,asset_id,asset_version,amount_raw,budget_day,plan,plan_sha256,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8::numeric,$9,$10,$11,$12)").bind(proposal).bind(org).bind(id).bind(r.try_get::<i64,_>("revision")?).bind(wallet).bind(&asset).bind(r.try_get::<String,_>("asset_version")?).bind(&amount).bind(day).bind(&raw).bind(crypto::hash(&raw)).bind(expiry).execute(&mut *c).await?;
    for a in &allocations {
        db::query("INSERT INTO fixture_sweep_allocations(organization_id,proposal_id,event_id,amount_raw) VALUES($1,$2,$3,$4::numeric)").bind(org).bind(proposal).bind(uid(a["event_id"].as_str().ok_or_else(internal)?)?).bind(a["amount_raw"].as_str().ok_or_else(internal)?).execute(&mut *c).await?;
    }
    record(c,org,id,Some(proposal),json!({"action":"proposal_created","plan_sha256":crypto::hash(&raw),"manual_review_required":true})).await?;
    Ok(
        json!({"proposal":proposal_view(&proposal_row(c,org,proposal).await?)?,"reason":"manual_review_required"}),
    )
}
async fn evaluation_reason(
    c: &mut PgConnection,
    org: Uuid,
    rule: Uuid,
    reason: &str,
) -> Result<Value> {
    let value =
        json!({"reason":reason,"action_required":true,"mode":"MANUAL_SWEEP_ONLY","proposal":null});
    record(c, org, rule, None, value.clone()).await?;
    Ok(value)
}

pub(super) async fn permitted(c: &mut PgConnection, org: Uuid, payout: Uuid) -> Result<bool> {
    let Some(p)=db::query("SELECT *,amount_raw::text AS amount FROM fixture_sweep_proposals WHERE organization_id=$1 AND payout_id=$2").bind(org).bind(payout).fetch_optional(&mut *c).await? else{
        let available:bool=db::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM fixture_sweep_proposals s JOIN payouts p ON p.organization_id=s.organization_id AND p.wallet_id=s.wallet_id WHERE p.organization_id=$1 AND p.id=$2 AND s.state IN ('held','unknown') AND (s.payout_id IS NULL OR s.payout_id<>p.id) AND (s.payout_id IS NOT NULL OR s.expires_at>extract(epoch FROM clock_timestamp())))").bind(org).bind(payout).fetch_one(c).await?;
        return Ok(available)
    };
    let r = rule_row(c, org, p.try_get("rule_id")?).await?;
    let plan: Value = parse_doc(&p, "plan")?;
    collections::ensure_current(c, org, &r.try_get::<String, _>("environment")?).await?;
    let valid:bool=db::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM fixture_sweep_allocations a JOIN collection_events e ON e.organization_id=a.organization_id AND e.id=a.event_id JOIN collection_movements m ON m.organization_id=e.organization_id AND m.id=e.movement_id WHERE a.organization_id=$1 AND a.proposal_id=$2 AND m.state<>'attributed_fixture') AND EXISTS(SELECT 1 FROM payouts WHERE organization_id=$1 AND id=$3 AND recipient_reference=$4 AND amount_raw=$5 AND wallet_id=$6 AND asset_id=$7 AND asset_version=$8 AND max_fee_raw=$9)").bind(org).bind(p.try_get::<Uuid,_>("id")?).bind(payout).bind(plan["recipient_reference"].as_str().ok_or_else(internal)?).bind(p.try_get::<String,_>("amount")?).bind(p.try_get::<Uuid,_>("wallet_id")?).bind(p.try_get::<String,_>("asset_id")?).bind(p.try_get::<String,_>("asset_version")?).bind(plan["max_fee_raw"].as_str().ok_or_else(internal)?).fetch_one(&mut *c).await?;
    let source_clear:bool=db::query_scalar("SELECT NOT EXISTS(SELECT 1 FROM collection_movements WHERE organization_id=$1 AND registration_id=$2 AND state IN ('evidence_conflict','orphaned_fixture'))").bind(org).bind(r.try_get::<Uuid,_>("collection_id")?).fetch_one(&mut *c).await?;
    Ok(valid
        && source_clear
        && p.try_get::<String, _>("state")? == "held"
        && p.try_get::<i64, _>("expires_at")? > azums_signer::now()
        && p.try_get::<i64, _>("budget_day")? == azums_signer::now() / 86400
        && r.try_get::<i64, _>("revision")? == p.try_get::<i64, _>("rule_revision")?
        && rule_authorized(c, org, &r).await?)
}
pub(super) async fn settle(c: &mut PgConnection, org: Uuid, payout: Uuid) -> Result<()> {
    let row=db::query("SELECT s.id,s.rule_id,s.state AS sweep_state,p.state,p.reservation_held,p.signed_envelope IS NOT NULL AS signed,p.dispatch_attempts FROM fixture_sweep_proposals s JOIN payouts p ON p.organization_id=s.organization_id AND p.id=s.payout_id WHERE s.organization_id=$1 AND p.id=$2").bind(org).bind(payout).fetch_optional(&mut *c).await?;
    if let Some(r) = row {
        let state: String = r.try_get("state")?;
        let next = if state == "chain_finalized_fixture" {
            "settled"
        } else if state == "failed_confirmed_fixture"
            || !r.try_get::<bool, _>("signed")?
                && r.try_get::<i32, _>("dispatch_attempts")? == 0
                && !r.try_get::<bool, _>("reservation_held")?
                && state == "expired_fixture"
        {
            "released"
        } else if state == "unknown_outcome" || r.try_get::<String, _>("sweep_state")? == "settled"
        {
            "unknown"
        } else {
            "held"
        };
        if next != r.try_get::<String, _>("sweep_state")? {
            db::query(
                "UPDATE fixture_sweep_proposals SET state=$1 WHERE organization_id=$2 AND id=$3",
            )
            .bind(next)
            .bind(org)
            .bind(r.try_get::<Uuid, _>("id")?)
            .execute(&mut *c)
            .await?;
            record(c,org,r.try_get("rule_id")?,Some(r.try_get("id")?),json!({"action":"payout_reconciled","payout_id":payout,"payout_state":state,"allocation_state":next,"actual_sweep_verified":false})).await?;
        }
    }
    Ok(())
}

pub(super) async fn route(
    c: &mut PgConnection,
    config: &Config,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("treasury fixtures restricted to development"));
    }
    if rest == ["treasury", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"MANUAL_SWEEP_ONLY","automatic_signing":false,"automatic_execution":false,"proposal_monitoring":true,"chain_ownership_verified":false,"native_balance_verified":false,"actual_sweep_verified":false,"delegation_enforced":false,"fee_route":"customer_funded_fixture","assets":["USDC_SOL","USDT_SOL","USDC_BASE"]}),
        ));
    }
    if rest == ["treasury"] && method == Method::GET {
        let rows=db::query("SELECT * FROM fixture_treasuries WHERE organization_id=$1 ORDER BY created_at DESC LIMIT 200").bind(a.org).fetch_all(c).await?;
        return Ok(ok(
            json!({"treasuries":rows.iter().map(treasury_view).collect::<Result<Vec<_>>>()?,"limit":200}),
        ));
    }
    if rest == ["treasury"] && method == Method::POST {
        manage(&a)?;
        let v: Register = parse(body)?;
        let w=db::query("SELECT w.binding_id,w.binding_revision,w.network_id,b.customer_public_key FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND w.id=$2 AND w.environment=$3 AND w.state='provisioned_fixture' AND b.status='connected' AND b.mode='fixture_protocol_signing' AND b.revision=w.binding_revision").bind(a.org).bind(v.wallet_id).bind(a.environment).fetch_optional(&mut *c).await?.ok_or_else(missing)?;
        let id = Uuid::new_v4();
        let challenge = Challenge {
            protocol: "azums-treasury-fixture-v1".into(),
            environment: a.environment.into(),
            organization_id: a.org,
            treasury_id: id,
            wallet_id: v.wallet_id,
            binding_id: w.try_get("binding_id")?,
            binding_revision: w.try_get("binding_revision")?,
            network_id: w.try_get("network_id")?,
            customer_public_key: w.try_get("customer_public_key")?,
            recipient_reference: format!("fixture_wallet_tr_{}", v.wallet_id.simple()),
            nonce: azums_signer::nonce().map_err(bad)?,
            expires_at: azums_signer::now() + 900,
        };
        challenge
            .validate(a.environment, azums_signer::now())
            .map_err(bad)?;
        let raw = encode(&challenge)?;
        db::query("INSERT INTO fixture_treasuries(id,organization_id,environment,wallet_id,binding_id,binding_revision,network_id,recipient_reference,challenge,challenge_sha256,created_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)").bind(id).bind(a.org).bind(a.environment).bind(v.wallet_id).bind(challenge.binding_id).bind(challenge.binding_revision).bind(&challenge.network_id).bind(&challenge.recipient_reference).bind(&raw).bind(crypto::hash(&raw)).bind(a.user).bind(a.request).execute(&mut *c).await?;
        audit(
            c,
            Some(a.org),
            a.user,
            "treasury.fixture_challenge_created",
            id,
            a.request,
            json!({"chain_ownership_verified":false}),
        )
        .await?;
        return Ok(created(
            json!({"treasury":treasury_view(&treasury_row(c,a.org,id).await?)?}),
        ));
    }
    if rest.len() == 4 && rest[1] == "accounts" && method == Method::POST {
        manage(&a)?;
        let id = uid(rest[2])?;
        let t = treasury_row(c, a.org, id).await?;
        match rest[3] {
            "confirm" => {
                let v: Confirm = parse(body)?;
                if v.expected_revision != t.try_get::<i64, _>("revision")?
                    || t.try_get::<String, _>("status")? != "challenge_pending"
                {
                    return Err(conflict("treasury proof state/revision changed"));
                }
                let challenge: Challenge = parse_doc(&t, "challenge")?;
                challenge
                    .verify(&v.customer_signature, a.environment, azums_signer::now())
                    .map_err(bad)?;
                db::query("UPDATE fixture_treasuries SET status='verified_fixture',customer_signature=$1,revision=revision+1 WHERE organization_id=$2 AND id=$3").bind(v.customer_signature).bind(a.org).bind(id).execute(&mut *c).await?;
                let current = treasury_row(c, a.org, id).await?;
                if !treasury_current(c, a.org, &current, v.expected_revision + 1).await? {
                    return Err(denied("treasury signer changed"));
                }
            }
            "disable" => {
                let v: Change = parse(body)?;
                if v.enabled || v.expected_revision != t.try_get::<i64, _>("revision")? {
                    return Err(conflict(
                        "disable requires current revision and enabled false",
                    ));
                }
                db::query("UPDATE fixture_treasuries SET status='disabled',revision=revision+1 WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(&mut *c).await?;
            }
            _ => return Err(missing()),
        }
        audit(
            c,
            Some(a.org),
            a.user,
            "treasury.fixture_authority_updated",
            id,
            a.request,
            json!({"action":rest[3]}),
        )
        .await?;
        return Ok(ok(
            json!({"treasury":treasury_view(&treasury_row(c,a.org,id).await?)?}),
        ));
    }
    if rest == ["treasury", "rules"] && method == Method::POST {
        manage(&a)?;
        let v: Rule = parse(body)?;
        if v.mode != "MANUAL_SWEEP_ONLY"
            || !(10..=86400).contains(&v.interval_seconds)
            || !(10..=3600).contains(&v.proposal_ttl_seconds)
        {
            return Err(bad(
                "manual-only mode and bounded monitoring/expiry intervals required",
            ));
        }
        let source=db::query("SELECT d.wallet_id,d.asset_id,d.asset_version,d.network_id FROM collection_registrations r JOIN fixture_deposit_destinations d ON d.organization_id=r.organization_id AND d.id=r.destination_id WHERE r.organization_id=$1 AND r.id=$2 AND r.environment=$3").bind(a.org).bind(v.collection_id).bind(a.environment).fetch_optional(&mut *c).await?.ok_or_else(missing)?;
        let wallet: Uuid = source.try_get("wallet_id")?;
        let t = treasury_row(c, a.org, v.treasury_id).await?;
        if wallet == t.try_get::<Uuid, _>("wallet_id")?
            || source.try_get::<String, _>("network_id")? != t.try_get::<String, _>("network_id")?
            || !treasury_current(c, a.org, &t, t.try_get("revision")?).await?
        {
            return Err(denied("distinct verified same-network treasury required"));
        }
        let asset = azums_registry::asset(
            &source.try_get::<String, _>("asset_id")?,
            &source.try_get::<String, _>("asset_version")?,
        )
        .map_err(bad)?;
        for raw in [
            &v.min_confirmed_raw,
            &v.token_residual_raw,
            &v.max_sweep_raw,
            &v.daily_cap_raw,
        ] {
            azums_registry::to_decimal(raw, &asset).map_err(bad)?;
        }
        if [&v.min_confirmed_raw, &v.max_sweep_raw, &v.daily_cap_raw].contains(&&"0".to_owned()) {
            return Err(bad("positive threshold and spend caps required"));
        }
        for raw in [
            &v.max_fee_raw,
            &v.modeled_native_balance_raw,
            &v.native_residual_raw,
        ] {
            let n = raw
                .parse::<u64>()
                .map_err(|_| bad("canonical bounded native units required"))?;
            if n.to_string() != *raw || n > 1_000_000_000_000_000_000 {
                return Err(bad("canonical bounded native units required"));
            }
        }
        let id = Uuid::new_v4();
        let raw = encode(&v)?;
        db::query("INSERT INTO fixture_sweep_rules(id,organization_id,environment,collection_id,wallet_id,treasury_id,treasury_revision,asset_id,asset_version,document,document_sha256,created_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)").bind(id).bind(a.org).bind(a.environment).bind(v.collection_id).bind(wallet).bind(v.treasury_id).bind(t.try_get::<i64,_>("revision")?).bind(&asset.asset_id).bind(&asset.asset_version).bind(&raw).bind(crypto::hash(&raw)).bind(a.user).bind(a.request).execute(&mut *c).await?;
        let current = rule_row(c, a.org, id).await?;
        if !rule_authorized(c, a.org, &current).await? {
            return Err(denied("source or treasury authority unavailable"));
        }
        record(c,a.org,id,None,json!({"action":"rule_created","created_by":a.user,"document_sha256":crypto::hash(&raw)})).await?;
        return Ok(created(
            json!({"rule":rule_view(&rule_row(c,a.org,id).await?)?}),
        ));
    }
    if rest == ["treasury", "rules"] && method == Method::GET {
        let rows=db::query("SELECT * FROM fixture_sweep_rules WHERE organization_id=$1 ORDER BY created_at DESC LIMIT 200").bind(a.org).fetch_all(c).await?;
        return Ok(ok(
            json!({"rules":rows.iter().map(rule_view).collect::<Result<Vec<_>>>()?,"limit":200}),
        ));
    }
    if rest.len() == 4 && rest[1] == "rules" && method == Method::POST {
        manage(&a)?;
        let id = uid(rest[2])?;
        let r = rule_row(c, a.org, id).await?;
        match rest[3] {
            "evaluate" => {
                let _: Empty = parse(body)?;
                return Ok(ok(evaluate(c, a.org, id, a.environment).await?));
            }
            "control" => {
                let v: Change = parse(body)?;
                if v.expected_revision != r.try_get::<i64, _>("revision")? {
                    return Err(conflict("sweep rule revision changed"));
                }
                db::query("UPDATE fixture_sweep_rules SET monitoring=$1,revision=revision+1,next_due_at=now() WHERE organization_id=$2 AND id=$3").bind(v.enabled).bind(a.org).bind(id).execute(&mut *c).await?;
                record(c,a.org,id,None,json!({"action":"monitoring_changed","enabled":v.enabled,"actor":a.user,"revision":v.expected_revision+1})).await?;
                return Ok(ok(json!({"rule":rule_view(&rule_row(c,a.org,id).await?)?})));
            }
            _ => return Err(missing()),
        }
    }
    if rest == ["treasury", "proposals"] && method == Method::GET {
        let rows=db::query("SELECT *,amount_raw::text AS amount FROM fixture_sweep_proposals WHERE organization_id=$1 ORDER BY created_at DESC LIMIT 200").bind(a.org).fetch_all(c).await?;
        return Ok(ok(
            json!({"proposals":rows.iter().map(proposal_view).collect::<Result<Vec<_>>>()?,"limit":200}),
        ));
    }
    if rest.len() == 4 && rest[1] == "proposals" && method == Method::POST {
        manage(&a)?;
        let id = uid(rest[2])?;
        let p = proposal_row(c, a.org, id).await?;
        let rule = rule_row(c, a.org, p.try_get("rule_id")?).await?;
        if rest[3] == "release" {
            let _: Empty = parse(body)?;
            let unsafe_attached = if let Some(payout) = p.try_get::<Option<Uuid>, _>("payout_id")? {
                db::query_scalar::<_,bool>("SELECT signed_envelope IS NOT NULL OR dispatch_attempts>0 OR reservation_held FROM payouts WHERE organization_id=$1 AND id=$2").bind(a.org).bind(payout).fetch_one(&mut *c).await?
            } else {
                false
            };
            if unsafe_attached || p.try_get::<String, _>("state")? != "held" {
                return Err(conflict(
                    "signed, reserved or resolved sweep cannot be released manually",
                ));
            }
            db::query("UPDATE fixture_sweep_proposals SET state='released' WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(&mut *c).await?;
            record(
                c,
                a.org,
                p.try_get("rule_id")?,
                Some(id),
                json!({"action":"safe_unsigned_proposal_released","actor":a.user}),
            )
            .await?;
            return Ok(ok(
                json!({"proposal":proposal_view(&proposal_row(c,a.org,id).await?)?}),
            ));
        }
        if rest[3] == "attach" {
            let v: Attach = parse(body)?;
            if let Some(payout) = p.try_get::<Option<Uuid>, _>("payout_id")? {
                let scenario: String = db::query_scalar(
                    "SELECT scenario FROM payouts WHERE organization_id=$1 AND id=$2",
                )
                .bind(a.org)
                .bind(payout)
                .fetch_one(&mut *c)
                .await?;
                if scenario != v.scenario {
                    return Err(conflict("attached sweep scenario is immutable"));
                }
                return Ok(ok(json!({"payout_id":payout,"replayed":true})));
            }
            if p.try_get::<String, _>("state")? != "held"
                || p.try_get::<i64, _>("expires_at")? <= azums_signer::now()
                || p.try_get::<i64, _>("rule_revision")? != rule.try_get::<i64, _>("revision")?
                || !rule_authorized(c, a.org, &rule).await?
            {
                return Err(denied("sweep proposal or authority expired/changed"));
            }
            let plan: Value = parse_doc(&p, "plan")?;
            let mut h = HeaderMap::new();
            h.insert(
                "idempotency-key",
                HeaderValue::from_str(&format!("sweep_{}", id.simple())).map_err(|_| internal())?,
            );
            let response=payouts::route(c,config,signers::Actor{org:a.org,user:a.user,key:a.key,role:a.role,request:a.request,environment:a.environment},&Method::POST,&["payouts"],&h,json!({"wallet_id":p.try_get::<Uuid,_>("wallet_id")?,"merchant_reference":format!("sweep_{}",id.simple()),"asset_id":p.try_get::<String,_>("asset_id")?,"asset_version":p.try_get::<String,_>("asset_version")?,"recipient_reference":plan["recipient_reference"],"amount_raw":p.try_get::<String,_>("amount")?,"max_fee_raw":plan["max_fee_raw"],"scenario":v.scenario})).await?;
            let payout = uid(response.body["payout"]["id"]
                .as_str()
                .ok_or_else(internal)?)?;
            db::query("UPDATE fixture_sweep_proposals SET payout_id=$1 WHERE organization_id=$2 AND id=$3").bind(payout).bind(a.org).bind(id).execute(&mut *c).await?;
            if !permitted(c, a.org, payout).await? {
                return Err(denied("deposit finality or sweep authority changed"));
            }
            record(
                c,
                a.org,
                p.try_get("rule_id")?,
                Some(id),
                json!({"action":"manual_payout_attached","payout_id":payout,"actor":a.user}),
            )
            .await?;
            return Ok(created(json!({"payout_id":payout,"replayed":false})));
        }
    }
    if rest == ["treasury", "events"] && method == Method::GET {
        let rows=db::query("SELECT id,rule_id,proposal_id,payload,payload_sha256 FROM fixture_sweep_events WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 200").bind(a.org).fetch_all(c).await?;
        let mut events = vec![];
        for r in rows {
            events.push(json!({"id":r.try_get::<Uuid,_>("id")?,"rule_id":r.try_get::<Uuid,_>("rule_id")?,"proposal_id":r.try_get::<Option<Uuid>,_>("proposal_id")?,"payload":r.try_get::<String,_>("payload")?,"payload_sha256":r.try_get::<String,_>("payload_sha256")?}));
        }
        return Ok(ok(json!({"events":events,"limit":200})));
    }
    Err(missing())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

pub async fn tick(pool: &PgPool, config: &Config) -> std::result::Result<(), &'static str> {
    async fn run(pool: &PgPool, config: &Config) -> Result<()> {
        let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT organization_id,id FROM fixture_sweep_rules WHERE environment=$1 AND monitoring AND next_due_at<=now() ORDER BY next_due_at LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
        let Some((org, id)) = candidate else {
            return Ok(());
        };
        let mut tx = pool.begin().await?;
        db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
        let due:bool=db::query_scalar("SELECT monitoring AND next_due_at<=clock_timestamp() FROM fixture_sweep_rules WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
        if due {
            let r = rule_row(&mut tx, org, id).await?;
            let rule: Rule = parse_doc(&r, "document")?;
            let _ = evaluate(&mut tx, org, id, &config.environment).await?;
            db::query("UPDATE fixture_sweep_rules SET next_due_at=clock_timestamp()+make_interval(secs=>$1) WHERE organization_id=$2 AND id=$3").bind(rule.interval_seconds as f64).bind(org).bind(id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }
    run(pool, config)
        .await
        .map_err(|_| "treasury_fixture_tick_failed")
}
