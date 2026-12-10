//! Durable, leased, read-only Circle polling. This never signs or submits a mint.
use super::*;
use azums_providers::native::{
    self,
    cctp::{self, AttestationState, RecoveredSource, VerifiedAttestation},
};

struct Lease {
    org: Uuid,
    parent: Uuid,
    id: Uuid,
    attempt: i64,
    round: i32,
}
struct Original {
    recovered: RecoveredSource,
    source_id: Uuid,
    source_sha: String,
}
struct Retained {
    source_id: Uuid,
    source_sha: String,
    message_hex: String,
    message_sha: String,
    nonce: String,
    net: String,
    fee: String,
    attestation_hex: String,
    attestation_sha: String,
    document: String,
    observed_at: u64,
}
enum Observed {
    Pending,
    Verified(Box<Retained>),
    Unavailable,
}
async fn original(state: &IdentityState, org: Uuid, parent: Uuid) -> Result<Original> {
    let r=db::query("SELECT w.id,w.source_network,t.id AS original_source_id,t.transaction_id AS original_transaction_id,a.archive_document,a.source_document,a.source_document_sha256 FROM native_cctp_reservations w JOIN native_cctp_source_archives a ON a.organization_id=w.organization_id AND a.workflow_id=w.id JOIN native_transfers t ON t.organization_id=a.organization_id AND t.id=a.source_transfer_id WHERE w.organization_id=$1 AND w.id=$2 AND w.source_burned AND NOT w.source_failed AND w.source_network='solana_devnet' AND w.destination_network='base_sepolia'").bind(org).bind(parent).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    Ok(Original {
        recovered: super::recovered_source(state, org, &r)?,
        source_id: r.try_get("original_source_id")?,
        source_sha: r.try_get("source_document_sha256")?,
    })
}
fn retained(original: &Original, proof: &VerifiedAttestation) -> Result<Retained> {
    let message = cctp::MessageBytes::parse(proof.message()).map_err(bad)?;
    message
        .bind_source(original.recovered.original().message())
        .map_err(bad)?;
    let gross = message
        .amount_raw()
        .map_err(bad)?
        .parse::<u64>()
        .map_err(|_| internal())?;
    let net = message.net_amount_raw().map_err(bad)?;
    let fee = gross
        .checked_sub(net.parse().map_err(|_| internal())?)
        .ok_or_else(internal)?;
    let document = proof.document();
    let observed_at = document["destination_attesters"]["observed_at_epoch"]
        .as_u64()
        .ok_or_else(internal)?;
    Ok(Retained {
        source_id: original.source_id,
        source_sha: original.source_sha.clone(),
        message_hex: native::hex(proof.message()),
        message_sha: azums_providers::digest(proof.message()),
        nonce: native::hex(&proof.message()[12..44]),
        net,
        fee: fee.to_string(),
        attestation_hex: native::hex(proof.attestation()),
        attestation_sha: azums_providers::digest(proof.attestation()),
        document: document.to_string(),
        observed_at,
    })
}
async fn observe(state: &IdentityState, lease: &Lease) -> Result<Observed> {
    let original = original(state, lease.org, lease.parent).await?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let attesters = rpc.base_cctp_attesters().await.map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "destination attesters unavailable",
        )
    })?;
    let iris = cctp::Iris::staging(&state.config.environment).map_err(bad)?;
    match iris
        .poll(original.recovered.original(), &attesters)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "original attestation is not available",
            )
        })? {
        AttestationState::Pending => Ok(Observed::Pending),
        AttestationState::Verified(proof) => {
            Ok(Observed::Verified(Box::new(retained(&original, &proof)?)))
        }
    }
}
async fn attempt(tx: &mut PgConnection, lease: &Lease, phase: &str, document: Value) -> Result<()> {
    let document = document.to_string();
    db::query("INSERT INTO native_cctp_attestation_attempts(organization_id,workflow_id,attempt,lease_id,phase,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING").bind(lease.org).bind(lease.parent).bind(lease.attempt).bind(lease.id).bind(phase).bind(&document).bind(crypto::hash(&document)).execute(tx).await?;
    Ok(())
}
async fn claim(
    state: &IdentityState,
    scope: Option<(Uuid, Uuid)>,
    seconds: i64,
) -> Result<Option<Lease>> {
    let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT p.organization_id,p.workflow_id FROM native_cctp_attestation_polling p JOIN native_cctp_reservations w ON w.organization_id=p.organization_id AND w.id=p.workflow_id WHERE p.state='pending' AND p.round_attempts<120 AND p.attempts<1000000 AND p.next_poll_at<=clock_timestamp() AND (p.lease_until IS NULL OR p.lease_until<=clock_timestamp()) AND w.source_burned AND NOT w.completed AND NOT w.source_failed AND ($1::uuid IS NULL OR p.organization_id=$1) AND ($2::uuid IS NULL OR p.workflow_id=$2) ORDER BY p.next_poll_at,p.workflow_id LIMIT 1").bind(scope.map(|v|v.0)).bind(scope.map(|v|v.1)).fetch_optional(&state.pool).await?;
    let Some((org, parent)) = candidate else {
        return Ok(None);
    };
    if !(1..=90).contains(&seconds) {
        return Err(internal());
    }
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let row=db::query("SELECT attempts,round_attempts,lease_id FROM native_cctp_attestation_polling WHERE organization_id=$1 AND workflow_id=$2 AND state='pending' AND round_attempts<120 AND attempts<1000000 AND next_poll_at<=clock_timestamp() AND (lease_until IS NULL OR lease_until<=clock_timestamp()) FOR UPDATE").bind(org).bind(parent).fetch_optional(&mut *tx).await?;
    let Some(row) = row else {
        tx.commit().await?;
        return Ok(None);
    };
    let count: i64 = row.try_get("attempts")?;
    let round: i32 = row.try_get("round_attempts")?;
    if let Some(previous) = row.try_get::<Option<Uuid>, _>("lease_id")? {
        attempt(
            &mut tx,
            &Lease {
                org,
                parent,
                id: previous,
                attempt: count,
                round,
            },
            "lease_expired",
            json!({"lease_id":previous,"financial_execution_repeated":false}),
        )
        .await?;
    }
    let lease = Lease {
        org,
        parent,
        id: Uuid::new_v4(),
        attempt: count + 1,
        round: round + 1,
    };
    db::query("UPDATE native_cctp_attestation_polling SET lease_id=$3,lease_until=clock_timestamp()+($4*interval '1 second'),attempts=attempts+1,round_attempts=round_attempts+1,updated_at=clock_timestamp() WHERE organization_id=$1 AND workflow_id=$2").bind(org).bind(parent).bind(lease.id).bind(seconds).execute(&mut *tx).await?;
    attempt(
        &mut tx,
        &lease,
        "claimed",
        json!({"lease_id":lease.id,"read_only":true,"financial_execution_authorized":false}),
    )
    .await?;
    tx.commit().await?;
    Ok(Some(lease))
}
async fn store(tx: &mut PgConnection, org: Uuid, parent: Uuid, p: &Retained) -> Result<()> {
    if p.observed_at > now() || now() - p.observed_at > 60 {
        return Err(conflict("destination attester observation expired"));
    }
    db::query("INSERT INTO native_cctp_attestation_messages(organization_id,workflow_id,source_transfer_id,source_document_sha256,message_hex,message_sha256,nonce,net_amount_raw,protocol_fee_raw) VALUES($1,$2,$3,$4,$5,$6,$7,$8::numeric,$9::numeric) ON CONFLICT(workflow_id) DO NOTHING").bind(org).bind(parent).bind(p.source_id).bind(&p.source_sha).bind(&p.message_hex).bind(&p.message_sha).bind(&p.nonce).bind(&p.net).bind(&p.fee).execute(&mut *tx).await?;
    let original:String=db::query_scalar("SELECT message_sha256 FROM native_cctp_attestation_messages WHERE organization_id=$1 AND workflow_id=$2").bind(org).bind(parent).fetch_one(&mut *tx).await?;
    if original != p.message_sha {
        return Err(conflict("original attested message cannot be replaced"));
    }
    let inserted=db::query("INSERT INTO native_cctp_attestations(id,organization_id,workflow_id,attestation_hex,attestation_sha256,document,document_sha256,observed_at) VALUES($1,$2,$3,$4,$5,$6,$7,to_timestamp($8::bigint::double precision)) ON CONFLICT(organization_id,workflow_id,attestation_sha256) DO NOTHING").bind(Uuid::new_v4()).bind(org).bind(parent).bind(&p.attestation_hex).bind(&p.attestation_sha).bind(&p.document).bind(crypto::hash(&p.document)).bind(p.observed_at as i64).execute(&mut *tx).await?.rows_affected();
    if inserted == 1 {
        event(tx,org,"cross_chain",parent,"cross_chain.attestation_verified",json!({"id":parent,"message_sha256":p.message_sha,"attestation_sha256":p.attestation_sha,"destination_settlement_verified":false,"ledger_credit_created":false})).await?;
    }
    Ok(())
}
async fn finish(state: &IdentityState, lease: &Lease, outcome: Observed) -> Result<bool> {
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(lease.org)
        .fetch_one(&mut *tx)
        .await?;
    let active:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_cctp_attestation_polling WHERE organization_id=$1 AND workflow_id=$2 AND lease_id=$3 AND attempts=$4 AND state='pending' AND lease_until>clock_timestamp() FOR UPDATE)").bind(lease.org).bind(lease.parent).bind(lease.id).bind(lease.attempt).fetch_one(&mut *tx).await?;
    if !active {
        tx.commit().await?;
        return Ok(false);
    }
    let result = match &outcome {
        Observed::Pending => "pending",
        Observed::Unavailable => "unavailable",
        Observed::Verified(proof) => {
            store(&mut tx, lease.org, lease.parent, proof).await?;

            "verified"
        }
    };
    let status = if result == "verified" {
        "verified"
    } else if lease.round >= 120 || lease.attempt >= 1_000_000 {
        "review"
    } else {
        "pending"
    };
    attempt(&mut tx,lease,if status=="review"{"review"}else{result},json!({"provider_result":result,"requires_review":status=="review","financial_execution_authorized":false})).await?;
    let delay = 5i64
        .saturating_mul(1i64 << lease.round.clamp(0, 6))
        .min(300);
    db::query("UPDATE native_cctp_attestation_polling SET state=$4,last_result=$5,lease_id=NULL,lease_until=NULL,next_poll_at=clock_timestamp()+($6*interval '1 second'),updated_at=clock_timestamp() WHERE organization_id=$1 AND workflow_id=$2 AND lease_id=$3").bind(lease.org).bind(lease.parent).bind(lease.id).bind(status).bind(result).bind(delay).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(true)
}
async fn execute(state: &IdentityState, lease: &Lease) -> Result<()> {
    let result =
        tokio::time::timeout(std::time::Duration::from_secs(45), observe(state, lease)).await;
    let (outcome, unavailable) = match result {
        Ok(Ok(value)) => (value, false),
        _ => (Observed::Unavailable, true),
    };
    finish(state, lease, outcome).await?;
    if unavailable {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "original attestation observation deferred",
        ));
    }
    Ok(())
}
pub(in crate::native_financial) async fn poll(
    state: &IdentityState,
    org: Uuid,
    parent: Uuid,
    body: Value,
) -> Result<Value> {
    let _: Empty = parse(body)?;
    list(state, org, Some(parent)).await?;
    native_wallets::alchemy(&state.config)?;
    if let Some(lease) = claim(state, Some((org, parent)), 90).await? {
        execute(state, &lease).await?;
    }
    list(state, org, Some(parent)).await
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
pub(in crate::native_financial) async fn retry(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    parent: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let _: Empty = parse(body)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let changed=db::query("UPDATE native_cctp_attestation_polling SET state='pending',round_attempts=0,next_poll_at=clock_timestamp(),last_result='requeued',updated_at=clock_timestamp() WHERE organization_id=$1 AND workflow_id=$2 AND state='review' AND lease_id IS NULL AND attempts<1000000 AND EXISTS(SELECT 1 FROM native_cctp_reservations w WHERE w.organization_id=$1 AND w.id=$2 AND w.source_burned AND NOT w.completed AND NOT w.source_failed)").bind(org).bind(parent).execute(&mut *tx).await?.rows_affected();
    if changed != 1 {
        return Err(conflict("only exhausted read-only polling can be resumed"));
    }
    audit(
        &mut tx,
        Some(org),
        user,
        "native.cctp_attestation_polling_resumed",
        parent,
        request,
        json!({"financial_execution_authorized":false,"original_burn_repeated":false}),
    )
    .await?;
    tx.commit().await?;
    list(state, org, Some(parent)).await
}
pub(in crate::native_financial) async fn tick(state: &IdentityState) -> Result<usize> {
    if !enabled(&state.config) || native_wallets::alchemy(&state.config).is_err() {
        return Ok(0);
    }
    let Some(lease) = claim(state, None, 90).await? else {
        return Ok(0);
    };
    execute(state, &lease).await?;
    Ok(1)
}

#[cfg(test)]
pub(super) mod tests;

/// Refresh verification for a NEW unsigned destination request. This never
/// replaces the bytes of an already signed destination transaction.
pub(super) async fn fresh_verified(
    state: &IdentityState,
    org: Uuid,
    parent: Uuid,
) -> Result<VerifiedAttestation> {
    let accepted = original(state, org, parent).await?;
    let rpc = native_wallets::alchemy(&state.config)?;
    let destination = rpc.base_cctp_attesters().await.map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "current destination attesters unavailable",
        )
    })?;
    let saved:Option<(String,String)>=db::query_as("SELECT m.message_hex,a.attestation_hex FROM native_cctp_attestation_messages m JOIN native_cctp_attestations a ON a.organization_id=m.organization_id AND a.workflow_id=m.workflow_id WHERE m.organization_id=$1 AND m.workflow_id=$2 ORDER BY a.recorded_at DESC,a.id DESC LIMIT 1").bind(org).bind(parent).fetch_optional(&state.pool).await?;
    let saved = saved.and_then(|(message, signature)| {
        let raw = native::unhex(&message).ok()?;
        let bound = cctp::MessageBytes::parse(&raw)
            .ok()?
            .bind_source(accepted.recovered.original().message())
            .ok()?;
        destination
            .verify(&bound, &native::unhex(&signature).ok()?, now())
            .ok()
    });
    let proof = if let Some(proof) = saved {
        proof
    } else {
        match cctp::Iris::staging(&state.config.environment)
            .map_err(bad)?
            .poll(accepted.recovered.original(), &destination)
            .await
            .map_err(|_| {
                Error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "current attestation unavailable",
                )
            })? {
            AttestationState::Verified(proof) => proof,
            AttestationState::Pending => {
                return Err(conflict("the accepted burn is awaiting attestation"));
            }
        }
    };
    let facts = retained(&accepted, &proof)?;
    let mut tx = state.pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    store(&mut tx, org, parent, &facts).await?;
    if let Some(row)=db::query("SELECT attempts,round_attempts,lease_id,lease_until>clock_timestamp() AS active FROM native_cctp_attestation_polling WHERE organization_id=$1 AND workflow_id=$2 AND lease_id IS NOT NULL FOR UPDATE").bind(org).bind(parent).fetch_optional(&mut *tx).await? {
        let old=Lease{org,parent,id:row.try_get("lease_id")?,attempt:row.try_get("attempts")?,round:row.try_get("round_attempts")?};
        attempt(&mut tx,&old,if row.try_get::<bool,_>("active")?{"verified"}else{"lease_expired"},json!({"passive_refresh":true,"financial_execution_authorized":false})).await?;
    }

    // A verified passive refresh does not renew spending authority or change
    // the original signing/dispatch state. Unfinished worker leases are fenced.
    db::query("UPDATE native_cctp_attestation_polling SET state='verified',lease_id=NULL,lease_until=NULL,last_result='verified',updated_at=clock_timestamp() WHERE organization_id=$1 AND workflow_id=$2").bind(org).bind(parent).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(proof)
}
pub(super) async fn source_recovered(
    state: &IdentityState,
    org: Uuid,
    parent: Uuid,
) -> Result<RecoveredSource> {
    Ok(original(state, org, parent).await?.recovered)
}
