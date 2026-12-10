//! Tenant-scoped read projection over canonical genuine records. This module
//! cannot provision, sign, broadcast, settle, retry, bill or modify an operation.
use super::*;
use data_encoding::BASE64URL_NOPAD;
use serde::{Deserialize, Serialize};

const LIMIT: usize = 50;
// Mirrors attention_required in the normalized projection. Unknown future
// source states remain reviewable rather than silently disappearing in counts.
const ATTENTION: &str = r#"CASE
 WHEN kind='wallet_enrollment' AND state IN ('awaiting_credential','awaiting_manual_approval') THEN guard_closed
 WHEN kind='wallet_enrollment' AND state='connected' THEN NOT proof_exists
 WHEN kind IN ('native_collection','native_checkout') AND state='recorded' THEN false
 WHEN kind='native_deposit' AND state='finalized_observation' THEN false
 WHEN kind IN ('native_transfer','native_sweep') AND state='finalized' THEN NOT proof_exists
 WHEN kind='native_cross_chain' AND state='completed' THEN NOT proof_exists
 WHEN kind='native_cross_chain' AND state IN ('awaiting_source','awaiting_destination','closed_before_burn') THEN false
 WHEN state='awaiting_signature' THEN false
 WHEN state IN ('cancelled_unsigned','expired_unsigned') THEN false
 WHEN state IN ('expired','cancelled_authorization','cancelled_before_dispatch','cancelled_unaccepted') THEN false
 WHEN state IN ('failed','finalized_failed','rejected','reversed') THEN true
 WHEN kind IN ('subscription_payment','subscription_invoice') AND state='paid' THEN NOT proof_exists
 WHEN kind='subscription_payment' AND state='ready' THEN false
 WHEN kind IN ('subscription_payment','subscription_invoice') AND state='pending' THEN false
 WHEN kind='subscription_setup' AND state='connected' THEN false
 WHEN state IN ('initializing','dispatching') THEN false
 ELSE true END"#;
const SOURCES: &str = r#"
WITH items AS (
 SELECT n.id,'wallet_enrollment'::text AS kind,n.state,n.created_at,NULL::text AS amount_raw,NULL::text AS currency,
   NULL::uuid AS receipt_id,NULL::uuid AS parent_id,(g.closed_at IS NOT NULL) AS guard_closed,
   n.expires_at>clock_timestamp() AS unexpired,
   (n.provider_activity IS NOT NULL AND n.provider_suborganization IS NOT NULL AND n.provider_customer_root IS NOT NULL
    AND EXISTS(SELECT 1 FROM native_wallet_accounts a WHERE a.organization_id=n.organization_id AND a.enrollment_id=n.id AND a.network='solana_devnet')
    AND EXISTS(SELECT 1 FROM native_wallet_accounts a WHERE a.organization_id=n.organization_id AND a.enrollment_id=n.id AND a.network='base_sepolia')
    AND EXISTS(SELECT 1 FROM native_wallet_ownership_proofs p JOIN native_wallet_ownership_requests r ON r.id=p.request_id AND r.organization_id=p.organization_id WHERE p.organization_id=n.organization_id AND p.enrollment_id=n.id AND r.registration_sha256=n.attestation_sha256)) AS proof_exists
 FROM native_wallet_enrollments n LEFT JOIN turnkey_oneoff_creations g ON g.id=n.manual_attempt_id AND g.organization_id=n.organization_id
 WHERE n.organization_id=$1 AND n.environment=$2 AND ($3::text::jsonb->>'wallets')::boolean AND n.created_by=$5
 UNION ALL
 SELECT c.id,'subscription_payment',c.state,c.created_at,c.amount_minor::text,c.currency,r.id,NULL::uuid,false,true,r.id IS NOT NULL
 FROM commercial_checkouts c LEFT JOIN commercial_payment_receipts r ON r.organization_id=c.organization_id AND r.checkout_id=c.id AND r.amount_minor=c.amount_minor AND r.currency=c.currency
 WHERE c.organization_id=$1 AND c.environment=$2 AND $4
 UNION ALL
 SELECT d.checkout_id,'subscription_setup',d.state,d.dispatch_at,NULL::text,NULL::text,NULL::uuid,d.checkout_id,false,true,false
 FROM commercial_subscription_dispatches d JOIN commercial_checkouts c ON c.id=d.checkout_id AND c.organization_id=d.organization_id
 WHERE d.organization_id=$1 AND c.environment=$2 AND $4
 UNION ALL
 SELECT i.id,'subscription_invoice',i.outcome,s.created_at,i.amount_minor::text,i.currency,r.id,s.checkout_id,false,true,r.id IS NOT NULL
 FROM commercial_subscription_invoices i JOIN commercial_subscriptions s ON s.id=i.subscription_id AND s.organization_id=i.organization_id
 JOIN commercial_checkouts c ON c.id=s.checkout_id AND c.organization_id=i.organization_id
 LEFT JOIN commercial_payment_receipts r ON r.id=i.receipt_id AND r.organization_id=i.organization_id AND r.amount_minor=i.amount_minor AND r.currency=i.currency
 WHERE i.organization_id=$1 AND c.environment=$2 AND $4
 UNION ALL
 SELECT r.id,'native_collection','recorded',r.created_at,NULL::text,NULL::text,NULL::uuid,NULL::uuid,false,true,false
 FROM native_receiving_accounts r WHERE r.organization_id=$1 AND r.environment=$2 AND ($3::text::jsonb->>'collections')::boolean
 UNION ALL
 SELECT d.id,'native_deposit','finalized_observation',d.observed_at,d.amount_raw::text,'USDC',NULL::uuid,NULL::uuid,false,true,true
 FROM native_deposits d JOIN native_receiving_accounts r ON r.id=d.receiving_id AND r.organization_id=d.organization_id
 WHERE d.organization_id=$1 AND r.environment=$2 AND ($3::text::jsonb->>'collections')::boolean
 UNION ALL
 SELECT o.id,'native_checkout','recorded',o.created_at,o.amount_raw::text,'USDC',NULL::uuid,NULL::uuid,false,true,false
 FROM native_payment_orders o WHERE o.organization_id=$1 AND o.environment=$2 AND ($3::text::jsonb->>'orders')::boolean
 UNION ALL
 SELECT t.id,CASE WHEN t.kind='treasury' THEN 'native_sweep' ELSE 'native_transfer' END,t.state,t.created_at,t.amount_raw::text,'USDC',NULL::uuid,NULL::uuid,false,t.expires_at>clock_timestamp(),t.finalized_evidence IS NOT NULL
 FROM native_transfers t WHERE t.organization_id=$1 AND t.environment=$2 AND t.cctp_workflow_id IS NULL AND ($3::text::jsonb->>'payouts')::boolean
 UNION ALL
 SELECT w.id,'native_cross_chain',CASE WHEN w.completed THEN CASE WHEN w.fee_budget_exceeded THEN 'completed_fee_review' ELSE 'completed' END WHEN w.closed_before_burn THEN 'closed_before_burn' WHEN w.source_failed THEN 'finalized_failed' WHEN EXISTS(SELECT 1 FROM native_transfers t WHERE t.organization_id=w.organization_id AND t.cctp_workflow_id=w.id AND t.state IN ('signing_unknown','unknown_outcome')) THEN 'unknown_outcome' WHEN w.fee_budget_exceeded OR EXISTS(SELECT 1 FROM native_cctp_attestation_polling ap WHERE ap.organization_id=w.organization_id AND ap.workflow_id=w.id AND ap.state='review') THEN 'needs_review' WHEN w.source_burned THEN 'awaiting_destination' ELSE 'awaiting_source' END,w.created_at,w.amount_raw::text,'USDC',NULL::uuid,NULL::uuid,false,w.source_authorization_expires_at>clock_timestamp(),w.completed AND EXISTS(SELECT 1 FROM native_cctp_source_archives a WHERE a.organization_id=w.organization_id AND a.workflow_id=w.id)
 FROM native_cctp_reservations w WHERE w.organization_id=$1 AND w.environment=$2 AND ($3::text::jsonb->>'payouts')::boolean
), projected AS (
 SELECT *,floor(extract(epoch FROM created_at)*1000000)::bigint AS created_us FROM items
)
"#;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    organization_id: Uuid,
    environment: String,
    through_us: i64,
    before_us: i64,
    before_kind: String,
    before_id: Uuid,
}
impl Cursor {
    fn decode(raw: &str, org: Uuid, environment: &str, clock: i64) -> Result<Self> {
        if raw.len() > 1024 {
            return Err(bad("invalid workflow page"));
        }
        let bytes = BASE64URL_NOPAD
            .decode(raw.as_bytes())
            .map_err(|_| bad("invalid workflow page"))?;
        if BASE64URL_NOPAD.encode(&bytes) != raw {
            return Err(bad("invalid workflow page"));
        }
        let value: Self =
            serde_json::from_slice(&bytes).map_err(|_| bad("invalid workflow page"))?;
        if value.organization_id != org
            || value.environment != environment
            || value.through_us <= 0
            || value.through_us > clock
            || value.before_us <= 0
            || value.before_us > value.through_us
            || !KINDS.contains(&value.before_kind.as_str())
        {
            return Err(bad("workflow page does not match this workspace"));
        }
        Ok(value)
    }
    fn encode(&self) -> Result<String> {
        Ok(BASE64URL_NOPAD.encode(&serde_json::to_vec(self).map_err(|_| internal())?))
    }
}
const KINDS: &[&str] = &[
    "wallet_enrollment",
    "subscription_payment",
    "subscription_setup",
    "subscription_invoice",
    "native_collection",
    "native_deposit",
    "native_checkout",
    "native_transfer",
    "native_sweep",
    "native_cross_chain",
];
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::assert_storage_boundaries;
#[derive(Deserialize)]
struct Source {
    id: Uuid,
    kind: String,
    state: String,
    created_at: String,
    created_us: i64,
    amount_raw: Option<String>,
    currency: Option<String>,
    receipt_id: Option<Uuid>,
    parent_id: Option<Uuid>,
    guard_closed: bool,
    unexpired: bool,
    proof_exists: bool,
}
fn phase(source: &Source) -> &'static str {
    match (source.kind.as_str(), source.state.as_str()) {
        ("native_collection" | "native_checkout", "recorded")
        | ("native_deposit", "finalized_observation") => "recorded",
        ("native_transfer" | "native_sweep", "finalized") if source.proof_exists => "recorded",
        ("native_transfer" | "native_sweep", "awaiting_signature") => "awaiting_authorization",
        ("native_cross_chain", "completed") if source.proof_exists => "recorded",
        ("native_cross_chain", "awaiting_source" | "awaiting_destination") => "in_progress",
        ("native_cross_chain", "closed_before_burn") => "cancelled",
        (_, "cancelled_unsigned") => "cancelled",
        (_, "expired_unsigned") => "expired",
        (_, "finalized_failed") => "failed",
        ("wallet_enrollment", "awaiting_credential" | "awaiting_manual_approval")
            if source.guard_closed =>
        {
            "needs_review"
        }
        ("wallet_enrollment", "awaiting_credential" | "awaiting_manual_approval")
            if !source.unexpired =>
        {
            "expired"
        }
        ("wallet_enrollment", "awaiting_credential" | "awaiting_manual_approval") => {
            "awaiting_authorization"
        }
        ("wallet_enrollment", "connected") if source.proof_exists => "verified",
        (_, "unknown" | "unknown_outcome" | "quarantined" | "initialization_unknown") => {
            "needs_review"
        }
        (_, "expired") => "expired",
        (_, "cancelled_authorization" | "cancelled_before_dispatch" | "cancelled_unaccepted") => {
            "cancelled"
        }
        (_, "failed" | "rejected") => "failed",
        (_, "reversed") => "reversed",
        ("subscription_payment" | "subscription_invoice", "paid") if source.proof_exists => {
            "verified"
        }
        ("subscription_payment" | "subscription_invoice", "paid") => "needs_review",
        ("subscription_payment", "ready") => "awaiting_payment",
        ("subscription_payment" | "subscription_invoice", "pending") => "awaiting_verification",
        ("subscription_setup", "connected") => "recorded",
        (_, "initializing" | "dispatching") => "in_progress",
        _ => "needs_review",
    }
}
fn document(source: &Source) -> Result<Value> {
    let service = match source.kind.as_str() {
        "wallet_enrollment" => "wallets",
        "native_collection" | "native_deposit" => "collections",
        "native_checkout" => "checkout",
        "native_transfer" => "payouts",
        "native_sweep" => "treasury",
        "native_cross_chain" => "cross-chain",
        _ => "billing",
    };
    let phase = phase(source);
    let amount = match (&source.amount_raw, &source.currency) {
        (Some(raw), Some(currency)) => {
            let native = source.kind.starts_with("native_");
            let decimals = if native { 6 } else { 2 };
            if !native {
                raw.parse::<u64>().map_err(|_| internal())?;
            }
            azums_providers::balances::decimal(raw, decimals).map_err(|_| internal())?;
            if native && currency != "USDC" {
                return Err(internal());
            }
            json!({"raw":raw,"unit":currency,"decimals":decimals,"kind":if native {"token_raw"}else{"provider_minor"}})
        }
        (None, None) => Value::Null,
        _ => return Err(internal()),
    };
    Ok(
        json!({"id":source.id,"kind":source.kind,"service":service,"phase":phase,
        "source_status":source.state,"recorded_at":source.created_at,"time_basis":if source.kind=="subscription_invoice"{"subscription_registered_at"}else{"original_record"},"amount":amount,
        "receipt_id":source.receipt_id,"parent_payment_id":source.parent_id,
        "attention_required":matches!(phase,"needs_review"|"failed"|"reversed"),
        "source_href":format!("/app/{service}"),"stablecoin_settlement_asserted":false,
        "customer_ledger_credit_asserted":false,"read_only":true}),
    )
}
pub(super) fn path(path: &str) -> bool {
    let p: Vec<_> = path.trim_matches('/').split('/').collect();
    if p.len() < 4 || p[0] != "v1" || p[1] != "organizations" || uid(p[2]).is_err() {
        return false;
    }
    matches!(
        &p[3..],
        ["services"]
            | ["workflows"]
            | ["reliability"]
            | ["workflows", "page", _]
            | ["workflows", _, _]
    )
}
pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
) -> Result<Value> {
    if method != Method::GET {
        return Err(missing());
    }
    let p: Vec<_> = path.trim_matches('/').split('/').collect();
    let org = uid(p[2])?;
    let mut conn = state.pool.acquire().await?;
    let principal = operations::authenticate_org(&mut conn, headers, org, &state.config).await?;
    operations::require(&principal, "organization:read", false)?;
    rate(&mut conn, &format!("workflow-read:{org}"), 120).await?;
    if p[3] == "services" {
        return Ok(services::catalog(&state.config, &principal, org));
    }
    let wallets = operations::require(&principal, "wallets:read", false).is_ok()
        && principal.workflow_owner().is_some();
    let billing = operations::require(&principal, "billing:read", false).is_ok();
    let visibility=json!({"wallets":wallets,"collections":operations::require(&principal,"collections:read",false).is_ok(),"orders":operations::require(&principal,"orders:read",false).is_ok(),"payouts":operations::require(&principal,"payouts:read",false).is_ok()}).to_string();
    let clock: i64 =
        db::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp())*1000000)::bigint")
            .fetch_one(&mut *conn)
            .await?;
    let cursor = if matches!(&p[3..], ["workflows", "page", _]) {
        Some(Cursor::decode(p[5], org, &state.config.environment, clock)?)
    } else {
        None
    };
    let through = cursor.as_ref().map_or(clock, |c| c.through_us);
    if p[3] == "reliability" {
        let query = format!(
            "{SOURCES} SELECT json_build_object('visible_operations',count(*),'unresolved_operations',count(*) FILTER(WHERE {ATTENTION}),'verified_subscription_payments',count(*) FILTER(WHERE kind='subscription_payment' AND state='paid' AND proof_exists))::text FROM projected WHERE created_us<=$6"
        );
        let raw: String = db::query_scalar(&query)
            .bind(org)
            .bind(&state.config.environment)
            .bind(&visibility)
            .bind(billing)
            .bind(principal.workflow_owner())
            .bind(through)
            .fetch_one(&mut *conn)
            .await?;
        let counts: Value = serde_json::from_str(&raw).map_err(|_| internal())?;
        return Ok(
            json!({"organization_id":org,"environment":state.config.environment,"observed_at_epoch":clock/1000000,
            "visibility":"current_actor_and_scopes","counts":counts,"wallet_records_visible":wallets,"billing_records_visible":billing,
            "metrics":[{"id":"api_availability","value":null,"unit":"percent","status":"not_measured"},
                {"id":"deposit_attribution_accuracy","value":null,"unit":"percent","status":"not_measured"},
                {"id":"deposit_detection_lag","value":null,"unit":"milliseconds","status":"not_measured"},
                {"id":"duplicate_economic_actions","value":null,"unit":"count","status":"not_measured"},
                {"id":"payout_outcome_accuracy","value":null,"unit":"percent","status":"not_measured"},
                {"id":"webhook_delivery_rate","value":null,"unit":"percent","status":"not_measured"},
                {"id":"recovery_resolution_time","value":null,"unit":"milliseconds","status":"not_measured"},
                {"id":"reconciliation_accuracy","value":null,"unit":"percent","status":"not_measured"},
                {"id":"signing_policy_violations","value":null,"unit":"count","status":"not_measured"},
                {"id":"billing_correctness","value":null,"unit":"percent","status":"not_measured"}],
            "production_sla_proven":false,"read_only":true}),
        );
    }
    let detail = match &p[3..] {
        ["workflows", kind, id] if *kind != "page" => {
            if !KINDS.contains(kind) {
                return Err(missing());
            }
            Some((*kind, uid(id)?))
        }
        _ => None,
    };
    let query = format!(
        "{SOURCES} SELECT json_build_object('id',id,'kind',kind,'state',state,'created_at',to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"'),'created_us',created_us,'amount_raw',amount_raw,'currency',currency,'receipt_id',receipt_id,'parent_id',parent_id,'guard_closed',guard_closed,'unexpired',unexpired,'proof_exists',proof_exists)::text FROM projected WHERE created_us<=$6 AND ($7::bigint IS NULL OR (created_us,kind COLLATE \"C\",id)<($7,$8 COLLATE \"C\",$9)) AND ($10::text IS NULL OR (kind=$10 AND id=$11)) ORDER BY created_us DESC,kind COLLATE \"C\" DESC,id DESC LIMIT 51"
    );
    let rows: Vec<String> = db::query_scalar(&query)
        .bind(org)
        .bind(&state.config.environment)
        .bind(&visibility)
        .bind(billing)
        .bind(principal.workflow_owner())
        .bind(through)
        .bind(cursor.as_ref().map(|c| c.before_us))
        .bind(cursor.as_ref().map(|c| c.before_kind.as_str()))
        .bind(cursor.as_ref().map(|c| c.before_id))
        .bind(detail.map(|d| d.0))
        .bind(detail.map(|d| d.1))
        .fetch_all(&mut *conn)
        .await?;
    let mut rows: Vec<Source> = rows
        .iter()
        .map(|r| serde_json::from_str(r).map_err(|_| internal()))
        .collect::<Result<_>>()?;
    if detail.is_some() {
        return document(rows.first().ok_or_else(missing)?);
    }
    let more = rows.len() > LIMIT;
    rows.truncate(LIMIT);
    let next = if more {
        let last = rows.last().ok_or_else(internal)?;
        Some(
            Cursor {
                organization_id: org,
                environment: state.config.environment.clone(),
                through_us: through,
                before_us: last.created_us,
                before_kind: last.kind.clone(),
                before_id: last.id,
            }
            .encode()?,
        )
    } else {
        None
    };
    let records = rows.iter().map(document).collect::<Result<Vec<_>>>()?;
    Ok(
        json!({"organization_id":org,"environment":state.config.environment,"operations":records,"next_cursor":next,
        "visibility":"current_actor_and_scopes","source_time_boundary_epoch":through/1000000,
        "states_are_current_not_a_historical_snapshot":true,"financial_mutations_performed":false,"read_only":true}),
    )
}
