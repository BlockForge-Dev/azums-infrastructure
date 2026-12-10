//! Tenant-bound actions on the parent's retained original source leg.
use super::*;
pub(in crate::native_financial) async fn source_id(
    state: &IdentityState,
    org: Uuid,
    parent: Uuid,
) -> Result<Uuid> {
    db::query_scalar("SELECT t.id FROM native_transfers t JOIN native_cctp_workflows w ON w.organization_id=t.organization_id AND w.id=t.cctp_workflow_id WHERE w.organization_id=$1 AND w.id=$2 AND t.kind='cctp_burn' ORDER BY t.created_at DESC,t.id DESC LIMIT 1").bind(org).bind(parent).fetch_optional(&state.pool).await?.ok_or_else(missing)
}
pub(in crate::native_financial) async fn cancel(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    parent: Uuid,
) -> Result<Value> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let exists: bool = db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM native_cctp_workflows WHERE organization_id=$1 AND id=$2)",
    )
    .bind(org)
    .bind(parent)
    .fetch_one(&mut *tx)
    .await?;
    if !exists {
        return Err(missing());
    }
    let closed:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_cctp_closures WHERE organization_id=$1 AND workflow_id=$2)").bind(org).bind(parent).fetch_one(&mut *tx).await?;
    if !closed {
        let unsafe_original:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_transfers WHERE organization_id=$1 AND cctp_workflow_id=$2 AND (state NOT IN ('awaiting_signature','cancelled_unsigned','expired_unsigned') OR signing_attempts<>0 OR dispatch_attempts<>0 OR signature_cipher IS NOT NULL))").bind(org).bind(parent).fetch_one(&mut *tx).await?;
        if unsafe_original {
            return Err(conflict(
                "a signed or uncertain original cannot be cancelled",
            ));
        }
        db::query("UPDATE native_transfers SET state='cancelled_unsigned',updated_at=clock_timestamp() WHERE organization_id=$1 AND cctp_workflow_id=$2 AND state='awaiting_signature'").bind(org).bind(parent).execute(&mut *tx).await?;
        db::query("INSERT INTO native_cctp_closures(organization_id,workflow_id,reason,created_by) VALUES($1,$2,'closed_before_burn',$3)").bind(org).bind(parent).bind(user).execute(&mut *tx).await?;
        event(
            &mut tx,
            org,
            "cross_chain",
            parent,
            "cross_chain.closed_before_burn",
            json!({"id":parent,"financial_execution_repeated":false,"testnet":true}),
        )
        .await?;
    }
    tx.commit().await?;
    list(state, org, Some(parent)).await
}

pub(in crate::native_financial) async fn destination_id(
    state: &IdentityState,
    org: Uuid,
    parent: Uuid,
) -> Result<Uuid> {
    db::query_scalar("SELECT t.id FROM native_transfers t JOIN native_cctp_workflows w ON w.organization_id=t.organization_id AND w.id=t.cctp_workflow_id WHERE w.organization_id=$1 AND w.id=$2 AND t.kind='cctp_mint' ORDER BY t.created_at DESC,t.id DESC LIMIT 1").bind(org).bind(parent).fetch_optional(&state.pool).await?.ok_or_else(missing)
}
