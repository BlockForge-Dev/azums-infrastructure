//! Canonical source eligibility and admission share the organization's transaction lock.
use super::{billing as b, billing_model as model, *};

pub(super) async fn admission(
    c: &mut PgConnection,
    org: Uuid,
    env: &str,
    kind: &str,
    id: Uuid,
) -> Result<()> {
    b::ensure(c, org, env).await?;
    let exists:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM billing_admissions WHERE organization_id=$1 AND source_kind=$2 AND source_id=$3)").bind(org).bind(kind).bind(id).fetch_one(&mut *c).await?;
    if exists {
        return Ok(());
    }
    if b::dunning(c, org).await? == "OVERDUE" {
        return Err(Error(
            StatusCode::PAYMENT_REQUIRED,
            "billing overdue; new intents paused, existing recovery and exports remain available",
        ));
    }
    let (now, start, _) = b::clock(c).await?;
    let (s, p) = b::subscription(c, org, now).await?;
    let used: i64 = db::query_scalar(
        "SELECT count(*) FROM billing_admissions WHERE organization_id=$1 AND month_start=$2",
    )
    .bind(org)
    .bind(start)
    .fetch_one(&mut *c)
    .await?;
    if used >= p.quota {
        return Err(conflict(
            "canonical monthly new-intent quota exhausted; plan changes do not reset usage",
        ));
    }
    db::query("INSERT INTO billing_admissions(organization_id,month_start,source_kind,source_id,subscription_id) VALUES($1,$2,$3,$4,$5)").bind(org).bind(start).bind(kind).bind(id).bind(s).execute(c).await?;
    Ok(())
}
pub(super) async fn new_parent(c: &mut PgConnection, org: Uuid, env: &str) -> Result<()> {
    b::ensure(c, org, env).await?;
    if b::dunning(c, org).await? == "OVERDUE" {
        return Err(Error(
            StatusCode::PAYMENT_REQUIRED,
            "billing overdue; new parent intents paused",
        ));
    }
    let (now, start, _) = b::clock(c).await?;
    let (_, p) = b::subscription(c, org, now).await?;
    let used: i64 = db::query_scalar(
        "SELECT count(*) FROM billing_admissions WHERE organization_id=$1 AND month_start=$2",
    )
    .bind(org)
    .bind(start)
    .fetch_one(c)
    .await?;
    if used >= p.quota {
        return Err(conflict(
            "new parent intent denied by canonical monthly quota",
        ));
    }
    Ok(())
}
// Eligibility is derived from retained product state, not caller-supplied billable counts.
const SOURCES:&str="WITH candidates AS (
 SELECT 'wallet'::text AS meter,'wallet'::text AS kind,w.id,w.updated_at AS at,jsonb_build_object('id',w.id,'state',w.state,'network_id',w.network_id,'provider_receipt_sha256',encode(sha256(convert_to(w.receipt::text,'UTF8')),'hex')) AS source FROM customer_wallets w WHERE w.organization_id=$1 AND w.state='provisioned_fixture'
 UNION ALL SELECT 'destination','destination',d.id,d.created_at,jsonb_build_object('id',d.id,'wallet_id',d.wallet_id,'asset_id',d.asset_id,'network_id',d.network_id) FROM fixture_deposit_destinations d WHERE d.organization_id=$1
 UNION ALL SELECT 'deposit','collection_event',e.id,e.created_at,jsonb_build_object('id',e.id,'movement_id',e.movement_id,'payload_sha256',e.payload_sha256) FROM collection_events e WHERE e.organization_id=$1
 UNION ALL SELECT 'checkout','payment_order',p.id,p.updated_at,jsonb_build_object('id',p.id,'state',p.state,'revision',p.revision,'asset_id',p.asset_id) FROM payment_orders p WHERE p.organization_id=$1 AND p.state IN ('paid_fixture','overpaid_fixture')
 UNION ALL SELECT 'payout','payout',p.id,(SELECT min(e.created_at) FROM payout_events e WHERE e.organization_id=p.organization_id AND e.payout_id=p.id AND e.state='chain_finalized_fixture'),jsonb_build_object('id',p.id,'state',p.state,'signed_sha256',p.signed_sha256,'fixture_tx_id',p.fixture_tx_id,'dispatches',p.dispatch_attempts) FROM payouts p WHERE p.organization_id=$1 AND p.state='chain_finalized_fixture' AND p.dispatch_attempts=1 AND NOT p.reservation_held AND NOT EXISTS(SELECT 1 FROM fixture_sweep_proposals s WHERE s.organization_id=p.organization_id AND s.payout_id=p.id) AND NOT EXISTS(SELECT 1 FROM fixture_cctp_transfers t WHERE t.organization_id=p.organization_id AND t.source_payout_id=p.id)
 UNION ALL SELECT 'sweep','sweep',s.id,(SELECT max(e.created_at) FROM fixture_sweep_events e WHERE e.organization_id=s.organization_id AND e.proposal_id=s.id),jsonb_build_object('id',s.id,'state',s.state,'payout_id',s.payout_id,'plan_sha256',s.plan_sha256) FROM fixture_sweep_proposals s JOIN payouts p ON p.organization_id=s.organization_id AND p.id=s.payout_id WHERE s.organization_id=$1 AND s.state='settled' AND p.state='chain_finalized_fixture' AND p.dispatch_attempts=1 AND NOT p.reservation_held
 UNION ALL SELECT 'crosschain','cctp',t.id,(SELECT max(e.created_at) FROM fixture_cctp_events e WHERE e.organization_id=t.organization_id AND e.transfer_id=t.id),jsonb_build_object('id',t.id,'phase',t.phase,'source_payout_id',t.source_payout_id,'mint_identity',t.mint_identity,'mint_evidence_sha256',t.mint_evidence_sha256) FROM fixture_cctp_transfers t JOIN payouts p ON p.organization_id=t.organization_id AND p.id=t.source_payout_id WHERE t.organization_id=$1 AND t.phase='DESTINATION_VERIFIED' AND t.mint_dispatches=1 AND p.state='chain_finalized_fixture'
 UNION ALL SELECT 'sponsorship','solana_sponsor',s.id,s.updated_at,jsonb_build_object('id',s.id,'payout_id',s.payout_id,'state',s.state,'native_unit','lamports','modeled_cost_raw',s.modeled_fee_spent_lamports::text,'grant_sha256',s.grant_sha256) FROM sponsor_reservations s WHERE s.organization_id=$1 AND s.state='spent_fixture'
 UNION ALL SELECT 'sponsorship','base_sponsor',s.id,s.updated_at,jsonb_build_object('id',s.id,'payout_id',s.payout_id,'state',s.state,'native_unit','wei','modeled_cost_raw',s.modeled_fee_spent_wei::text,'grant_sha256',s.grant_sha256) FROM base_sponsor_reservations s WHERE s.organization_id=$1 AND s.state='spent_fixture'
 UNION ALL SELECT 'evidence','receipt',r.id,(SELECT max(e.created_at) FROM proof_receipt_events e WHERE e.organization_id=r.organization_id AND e.receipt_id=r.id),jsonb_build_object('id',r.id,'state',r.state,'bundle_sha256',r.bundle_sha256,'statement_sha256',encode(sha256(convert_to(r.statement,'UTF8')),'hex')) FROM proof_receipts r WHERE r.organization_id=$1 AND r.state='ISSUED'
 ) SELECT x.meter,x.kind,x.id,x.at::text AS at_text,(extract(epoch FROM x.at)*1000)::bigint AS at_ms,(extract(epoch FROM date_trunc('month',x.at AT TIME ZONE 'UTC') AT TIME ZONE 'UTC')*1000)::bigint AS month_start,x.source::text FROM candidates x JOIN billing_accounts a ON a.organization_id=$1 WHERE x.at>=a.started_at AND NOT EXISTS(SELECT 1 FROM billing_usage_events u WHERE u.organization_id=$1 AND u.meter=x.meter AND u.source_kind=x.kind AND u.source_id=x.id) ORDER BY x.at,x.kind,x.id LIMIT 2001";
pub(super) async fn sync(c: &mut PgConnection, org: Uuid, env: &str) -> Result<usize> {
    let sources = db::query(SOURCES).bind(org).fetch_all(&mut *c).await?;
    if sources.len() > 2000 {
        return Err(bad(
            "canonical source reconciliation exceeds 2000 new events; no partial invoice close",
        ));
    }
    let count = sources.len();
    for r in sources {
        let meter: String = r.try_get("meter")?;
        let kind: String = r.try_get("kind")?;
        let id: Uuid = r.try_get("id")?;
        let at: String = r.try_get("at_text")?;
        let month: i64 = r.try_get("month_start")?;
        let s=db::query("SELECT id,document FROM billing_subscriptions WHERE organization_id=$1 AND effective_at<=$2::text::timestamptz ORDER BY revision DESC LIMIT 1").bind(org).bind(&at).fetch_one(&mut *c).await?;
        let sub: Uuid = s.try_get("id")?;
        let policy: model::Policy =
            serde_json::from_str(&s.try_get::<String, _>("document")?).map_err(|_| internal())?;
        let rate = policy.rates.get(&meter).ok_or_else(internal)?;
        let (used,locked):(i64,Option<String>)=db::query_as("SELECT count(*),(SELECT document::jsonb->'policy'->>'allowance' FROM billing_usage_events WHERE organization_id=$1 AND month_start=$2 AND meter=$3 AND document::jsonb->>'unit_minor'<>'0' ORDER BY ordinal LIMIT 1) FROM billing_usage_events WHERE organization_id=$1 AND month_start=$2 AND meter=$3 AND document::jsonb->>'unit_minor'<>'0'").bind(org).bind(month).bind(&meter).fetch_one(&mut *c).await?;
        let allowance = locked
            .map(|s| s.parse::<i64>())
            .transpose()
            .map_err(|_| internal())?
            .unwrap_or(policy.allowance);
        let included = i64::from(rate == "0" || used < allowance);
        let source: Value =
            serde_json::from_str(&r.try_get::<String, _>("source")?).map_err(|_| internal())?;
        let doc = json!({"meter":meter,"source_kind":kind,"source_id":id,"source_at_ms":r.try_get::<i64,_>("at_ms")?,"month_start_ms":month,"subscription_id":sub,"quantity":1,"included_quantity":included,"unit_minor":rate,"policy":policy,"source":source,"source_provenance":"INTERNAL_SIMULATION","actual_operation_verified":false,"customer_principal_used":false});
        let raw = b::encoded(&doc)?;
        db::query("INSERT INTO billing_usage_events(id,organization_id,environment,meter,source_kind,source_id,source_at,month_start,subscription_id,quantity,included_quantity,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6,$7::text::timestamptz,$8,$9,1,$10,$11,$12) ON CONFLICT DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(env).bind(&meter).bind(&kind).bind(id).bind(&at).bind(month).bind(sub).bind(included).bind(&raw).bind(crypto::hash(&raw)).execute(&mut *c).await?;
        if meter == "sponsorship" {
            let cost = b::encoded(
                &json!({"source_kind":kind,"source_id":id,"payout_id":source["payout_id"],"unit":source["native_unit"],"modeled_cost_raw":source["modeled_cost_raw"],"actual_native_cost_verified":false,"invoice_pass_through_minor":"0","conversion_approved":false}),
            )?;
            db::query("INSERT INTO billing_cost_events(id,organization_id,source_kind,source_id,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(kind).bind(id).bind(&cost).bind(crypto::hash(&cost)).execute(&mut *c).await?;
        }
    }
    Ok(count)
}
pub async fn tick(pool: &PgPool, config: &Config) -> std::result::Result<(), &'static str> {
    tick_inner(pool, config)
        .await
        .map_err(|_| "billing reconciliation unavailable")
}
async fn tick_inner(pool: &PgPool, config: &Config) -> Result<()> {
    let org:Option<Uuid>=db::query_scalar("SELECT organization_id FROM billing_accounts WHERE next_due_at<clock_timestamp() ORDER BY next_due_at LIMIT 1").fetch_optional(pool).await?;
    let Some(org) = org else {
        return Ok(());
    };
    let _gate = treasury::evaluation_gate(org).await;
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let due: bool = db::query_scalar(
        "SELECT next_due_at<clock_timestamp() FROM billing_accounts WHERE organization_id=$1",
    )
    .bind(org)
    .fetch_one(&mut *tx)
    .await?;
    if due {
        sync(&mut tx, org, &config.environment).await?;
        b::dunning(&mut tx, org).await?;
        db::query("UPDATE billing_accounts SET next_due_at=clock_timestamp()+interval '5 seconds' WHERE organization_id=$1").bind(org).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}
