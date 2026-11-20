//! Genuine provider facts in the existing Rust backend. Customer ledgers and
//! signing authority remain outside this module. Historical fixtures stay closed.
use super::*;
use azums_providers::{
    Network,
    collections::{Deposit, ReceivingAccount},
};
use serde::Deserialize;
mod batches;
mod orders;
mod policy;
pub(super) mod polling;
mod receiving;
mod records;
pub(super) mod signing;
#[cfg(test)]
pub(crate) mod tests;
pub(super) mod transfers;
mod treasury;
pub(super) mod webhooks;

pub(super) fn enabled(config: &Config) -> bool {
    native_wallets::enabled(config)
}
pub(super) fn path(path: &str) -> bool {
    let p: Vec<_> = path.trim_matches('/').split('/').collect();
    matches!(p.as_slice(), ["v1", "native-checkout", _])
        || (p.len() >= 5
            && p[0] == "v1"
            && p[1] == "organizations"
            && uid(p[2]).is_ok()
            && p[3] == "native"
            && matches!(
                p[4],
                "collections"
                    | "orders"
                    | "payouts"
                    | "policy"
                    | "treasury"
                    | "batches"
                    | "records"
                    | "webhooks"
            ))
}
pub(super) fn key(h: &HeaderMap) -> Result<String> {
    h.get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            (8..=80).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .map(crypto::hash)
        .ok_or_else(|| bad("original Idempotency-Key required"))
}
pub(super) fn text(v: &str, max: usize) -> Result<String> {
    let v = v.trim();
    if v.is_empty() || v.chars().count() > max || v.chars().any(char::is_control) {
        return Err(bad("bounded plain text required"));
    };
    Ok(v.into())
}
pub(super) fn canonical_amount(v: &str) -> Result<()> {
    let n = v
        .parse::<u64>()
        .map_err(|_| bad("exact positive USDC raw units required"))?;
    if n == 0 || n > 100_000_000 || n.to_string() != v {
        return Err(bad("USDC amount exceeds staging limit"));
    };
    Ok(())
}
pub(super) async fn new_work(
    conn: &mut PgConnection,
    state: &IdentityState,
    org: Uuid,
) -> Result<()> {
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or_else(missing)?;
    if !active {
        return Err(denied("workspace restrictions prevent new financial work"));
    }
    super::subscriptions::require_new_chargeable(conn, &state.config, org).await
}
pub(super) fn decode(v: &str) -> Result<Value> {
    serde_json::from_str(v).map_err(|_| internal())
}
pub(super) async fn event(
    conn: &mut PgConnection,
    org: Uuid,
    kind: &str,
    id: Uuid,
    name: &str,
    value: Value,
) -> Result<()> {
    let document = serde_json::to_string(&value).map_err(|_| internal())?;
    db::query("INSERT INTO native_financial_events(id,organization_id,source_kind,source_id,event_type,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING")
 .bind(Uuid::new_v4()).bind(org).bind(kind).bind(id).bind(name).bind(&document).bind(crypto::hash(&document)).execute(conn).await?;
    Ok(())
}
pub(super) async fn wallet_control(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let r=db::query("SELECT a.network,a.address,a.provider_account_id,e.id AS enrollment_id,e.provider_suborganization,e.provider_wallet,e.provider_customer_root,e.credential_id,e.state FROM native_wallet_accounts a JOIN native_wallet_enrollments e ON e.organization_id=a.organization_id AND e.id=a.enrollment_id WHERE a.organization_id=$1 AND a.id=$2 AND a.environment=$3")
 .bind(org).bind(id).bind(&state.config.environment).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    if r.try_get::<String, _>("state")? != "connected" {
        return Err(denied("customer wallet control requires review"));
    }
    let child: Uuid = r.try_get("provider_suborganization")?;
    let wallet: Uuid = r.try_get("provider_wallet")?;
    let credential: String = r.try_get("credential_id")?;
    let proof = match native_wallets::provider(&state.config)?
        .inspect_passkey_customer(child, &credential, Some(wallet))
        .await
    {
        Ok(v) => v,
        Err(reason) => {
            if super::native_observer::control_changed(reason) {
                db::query("UPDATE native_wallet_enrollments SET state='quarantined',last_code='customer_control_changed',updated_at=clock_timestamp() WHERE id=$1 AND organization_id=$2 AND state='connected'").bind(r.try_get::<Uuid,_>("enrollment_id")?).bind(org).execute(&state.pool).await?;
                return Err(denied("customer wallet control changed"));
            }
            return Err(Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "wallet control could not be verified",
            ));
        }
    };
    let network: String = r.try_get("network")?;
    let address: String = r.try_get("address")?;
    let provider_account: Uuid = r.try_get("provider_account_id")?;
    let root: Uuid = r.try_get("provider_customer_root")?;
    if proof["customer_root"] != root.to_string()
        || !proof["accounts"].as_array().is_some_and(|rows| {
            rows.iter().any(|a| {
                a["network"] == network
                    && a["provider_account_id"] == provider_account.to_string()
                    && a["address"].as_str().is_some_and(|v| {
                        if network == "base_sepolia" {
                            v.eq_ignore_ascii_case(&address)
                        } else {
                            v == address
                        }
                    })
            })
        })
    {
        return Err(denied("provider account binding changed"));
    }
    Ok(
        json!({"network":network,"address":address,"child":child,"provider_wallet":wallet,"credential_id":credential}),
    )
}
pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    path: &str,
    h: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    if !enabled(&state.config) {
        return Err(missing());
    }
    let p: Vec<_> = path.trim_matches('/').split('/').collect();
    if matches!(p.as_slice(), ["v1", "native-checkout", _]) {
        if method != Method::GET {
            return Err(missing());
        };
        return orders::public(state, p[2]).await;
    }
    let org = uid(p[2])?;
    let mut conn = state.pool.acquire().await?;
    let actor = operations::authenticate_org(&mut conn, h, org, &state.config).await?;
    operations::require(&actor, "organization:read", false)?;
    let collection = p[4] == "collections";
    let transfer = matches!(
        p[4],
        "payouts" | "policy" | "treasury" | "batches" | "records"
    );
    operations::require(
        &actor,
        if p[4] == "webhooks" {
            "webhooks:read"
        } else if p[4] == "records" {
            "outcomes:read"
        } else if transfer {
            "payouts:read"
        } else if collection {
            "collections:read"
        } else {
            "orders:read"
        },
        false,
    )?;
    if method != Method::GET {
        operations::require(
            &actor,
            if p[4] == "webhooks" {
                "webhooks:write"
            } else if transfer {
                "payouts:write"
            } else if collection {
                "collections:write"
            } else {
                "orders:write"
            },
            true,
        )?;
    }
    rate(&mut conn, &format!("native-financial:{org}"), 120).await?;
    if method != Method::GET
        && (matches!(p[4], "policy" | "treasury")
            || p.last()
                .is_some_and(|v| matches!(*v, "sign" | "signature" | "dispatch")))
    {
        operations::require(&actor, "payouts:approve", true)?;
    }
    drop(conn);
    match &p[4..] {
        ["payouts", id, "signing-reconcile"] if method == Method::POST => {
            signing::reconcile(state, org, uid(id)?).await
        }
        ["webhooks", id, "replay"] if method == Method::POST => {
            webhooks::replay(
                state,
                org,
                uid(id)?,
                h,
                actor.workflow_owner().ok_or_else(denied_human)?,
                request,
            )
            .await
        }
        ["webhooks"] if method == Method::GET => webhooks::list(state, org).await,
        ["webhooks"] if method == Method::POST => {
            webhooks::create(
                state,
                org,
                actor.workflow_owner().ok_or_else(denied_human)?,
                body,
                request,
            )
            .await
        }
        ["webhooks", id, "disable"] if method == Method::POST => {
            webhooks::disable(
                state,
                org,
                uid(id)?,
                actor.workflow_owner().ok_or_else(denied_human)?,
                request,
            )
            .await
        }
        ["records"] if method == Method::GET => records::list(state, org).await,
        ["batches"] if method == Method::GET => batches::list(state, org, None).await,
        ["batches", id] if method == Method::GET => batches::list(state, org, Some(uid(id)?)).await,
        ["batches"] if method == Method::POST => {
            batches::create(
                state,
                org,
                actor.workflow_owner().ok_or_else(denied_human)?,
                h,
                body,
            )
            .await
        }
        ["batches", id, "items", index, "prepare"] if method == Method::POST => {
            batches::prepare(
                state,
                org,
                actor.workflow_owner().ok_or_else(denied_human)?,
                uid(id)?,
                index,
            )
            .await
        }
        ["treasury"] if method == Method::GET => treasury::list(state, org).await,
        ["treasury"] if method == Method::POST => {
            treasury::create(
                state,
                org,
                actor.workflow_owner().ok_or_else(denied_human)?,
                body,
                request,
            )
            .await
        }
        ["treasury", id, "sweep"] if method == Method::POST => {
            treasury::sweep(
                state,
                org,
                actor.workflow_owner().ok_or_else(denied_human)?,
                uid(id)?,
                h,
                body,
            )
            .await
        }
        ["policy"] if method == Method::GET => policy::read(state, org).await,
        ["policy"] if method == Method::POST => {
            policy::change(
                state,
                org,
                actor.workflow_owner().ok_or_else(denied_human)?,
                body,
                request,
            )
            .await
        }
        ["payouts"] if method == Method::GET => transfers::list(state, org, None).await,
        ["payouts", id] if method == Method::GET => {
            transfers::list(state, org, Some(uid(id)?)).await
        }
        ["payouts"] if method == Method::POST => {
            transfers::create(
                state,
                org,
                actor.workflow_owner().ok_or_else(denied_human)?,
                h,
                body,
                "payout",
            )
            .await
        }
        ["payouts", id, "signing-request"] if method == Method::GET => {
            transfers::signing_request(state, org, uid(id)?).await
        }
        ["payouts", id, "sign"] if method == Method::POST => {
            transfers::sign(state, org, uid(id)?, body).await
        }
        ["payouts", id, "signature"] if method == Method::POST => {
            transfers::accept_signature(state, org, uid(id)?, parse(body)?).await
        }
        ["payouts", id, "dispatch"] if method == Method::POST => {
            transfers::dispatch(state, org, uid(id)?).await
        }
        ["payouts", id, "reconcile"] if method == Method::POST => {
            transfers::reconcile(state, org, uid(id)?).await
        }
        ["payouts", id, "cancel"] if method == Method::POST => {
            transfers::cancel_unsigned(state, org, uid(id)?).await
        }
        ["collections"] if method == Method::GET => receiving::list(state, org, None).await,
        ["collections", id] if method == Method::GET => {
            receiving::list(state, org, Some(uid(id)?)).await
        }
        ["collections"] if method == Method::POST => {
            receiving::create(
                state,
                org,
                actor.workflow_owner().ok_or_else(denied_human)?,
                h,
                body,
                request,
            )
            .await
        }
        ["collections", id, "observe"] if method == Method::POST => {
            receiving::observe(state, org, uid(id)?, body, request).await
        }
        ["orders"] if method == Method::GET => orders::list(state, org, None).await,
        ["orders", id] if method == Method::GET => orders::list(state, org, Some(uid(id)?)).await,
        ["orders"] if method == Method::POST => orders::create(state, org, h, body, request).await,
        _ => Err(missing()),
    }
}
fn denied_human() -> Error {
    denied("customer MFA session required")
}
