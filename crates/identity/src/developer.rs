//! Read-only cross-product navigation. No authority to execute or declare settlement.
use super::*;

pub(super) async fn snapshot(
    c: &mut PgConnection,
    org: Uuid,
    kind: &str,
    id: Uuid,
) -> Result<Value> {
    let sql = match kind {
        "wallet" => {
            "SELECT jsonb_build_object('id',id,'state',state,'network_id',network_id)::text FROM customer_wallets WHERE organization_id=$1 AND id=$2"
        }
        "order" => {
            "SELECT jsonb_build_object('id',id,'state',state,'asset_id',asset_id,'amount_raw',amount_raw)::text FROM payment_orders WHERE organization_id=$1 AND id=$2"
        }
        "payout" => {
            "SELECT jsonb_build_object('id',id,'state',state,'asset_id',asset_id,'amount_raw',amount_raw,'wallet_id',wallet_id,'dispatch_attempts',dispatch_attempts,'reservation_held',reservation_held)::text FROM payouts WHERE organization_id=$1 AND id=$2"
        }
        "sweep" => {
            "SELECT jsonb_build_object('id',id,'state',state,'payout_id',payout_id,'asset_id',asset_id,'amount_raw',amount_raw::text)::text FROM fixture_sweep_proposals WHERE organization_id=$1 AND id=$2"
        }
        "invoice" => {
            "SELECT jsonb_build_object('id',id,'state',state,'currency',currency,'total_minor',total_minor::text,'document_sha256',document_sha256)::text FROM billing_invoices WHERE organization_id=$1 AND id=$2"
        }
        "recovery" => {
            "SELECT jsonb_build_object('id',id,'state',state,'subject_kind',subject_kind,'subject_id',subject_id,'revision',revision)::text FROM recovery_cases WHERE organization_id=$1 AND id=$2"
        }
        _ => return Err(bad("supported support subject kind required")),
    };
    let raw: Option<String> = db::query_scalar(sql)
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?;
    serde_json::from_str(&raw.ok_or_else(missing)?).map_err(|_| internal())
}
pub(super) async fn route(
    c: &mut PgConnection,
    a: signers::Actor<'_>,
    rest: &[&str],
) -> Result<Reply> {
    match rest {
        ["developer", "overview"] => {
            let raw:String=db::query_scalar("SELECT jsonb_build_object('wallets',(SELECT count(*) FROM customer_wallets WHERE organization_id=$1),'orders',(SELECT count(*) FROM payment_orders WHERE organization_id=$1),'deposits',(SELECT count(*) FROM collection_movements WHERE organization_id=$1),'payouts',(SELECT count(*) FROM payouts WHERE organization_id=$1),'sweeps',(SELECT count(*) FROM fixture_sweep_proposals WHERE organization_id=$1),'invoices',(SELECT count(*) FROM billing_invoices WHERE organization_id=$1),'unknown_payouts',(SELECT count(*) FROM payouts WHERE organization_id=$1 AND state='unknown_outcome'))::text").bind(a.org).fetch_one(c).await?;
            let counts: Value = serde_json::from_str(&raw).map_err(|_| internal())?;
            Ok(ok(
                json!({"organization_id":a.org,"environment":a.environment,"counts":counts,"docs_url":"/developers","openapi_url":"/openapi.json","sdk_url":"/sdk/index.js","capability_status":"LOCAL_FIXTURE_ONLY","production_enabled":false,"independent_developer_study_complete":false}),
            ))
        }
        ["developer", "transactions", id] => {
            let id = uid(id)?;
            let payout = snapshot(c, a.org, "payout", id).await?;
            let costs:Vec<String>=db::query_scalar("SELECT document FROM billing_cost_events WHERE organization_id=$1 AND (document::jsonb->>'payout_id')=$2 ORDER BY created_at LIMIT 101").bind(a.org).bind(id.to_string()).fetch_all(&mut *c).await?;
            let sweeps:Vec<Uuid>=db::query_scalar("SELECT id FROM fixture_sweep_proposals WHERE organization_id=$1 AND payout_id=$2 ORDER BY id LIMIT 101").bind(a.org).bind(id).fetch_all(&mut *c).await?;
            let recovery:Vec<Uuid>=db::query_scalar("SELECT id FROM recovery_cases WHERE organization_id=$1 AND subject_kind='payout' AND subject_id=$2 ORDER BY created_at LIMIT 101").bind(a.org).bind(id).fetch_all(&mut *c).await?;
            if costs.len() > 100 || sweeps.len() > 100 || recovery.len() > 100 {
                return Err(conflict(
                    "complete transaction view exceeds local export bound",
                ));
            }
            let costs: Vec<Value> = costs
                .iter()
                .map(|s| serde_json::from_str(s).map_err(|_| internal()))
                .collect::<Result<_>>()?;
            Ok(ok(
                json!({"organization_id":a.org,"environment":a.environment,"payout":payout,"native_costs":costs,"treasury_proposal_ids":sweeps,"recovery_case_ids":recovery,"cost_source":"M29_RETAINED_MODELED_COST_EVENTS","costs_may_await_reconciliation":true,"actual_native_cost_verified":false,"actual_treasury_movement_verified":false,"read_only":true,"complete":true}),
            ))
        }
        _ => Err(missing()),
    }
}
