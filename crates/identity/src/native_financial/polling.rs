//! Durable receiving scan cursors and original-transaction lookups. A timeout
//! advances neither an unrecorded page nor a financial execution attempt.
use super::*;
struct Claim {
    org: Uuid,
    id: Uuid,
    wallet: Uuid,
    lease: Uuid,
    proof: ReceivingAccount,
    last_position: i64,
    last_signature: Option<String>,
    before: Option<String>,
    head: Option<String>,
}
async fn claim(state: &IdentityState) -> Result<Option<Claim>> {
    let lease = Uuid::new_v4();
    let r=db::query("WITH due AS(SELECT p.receiving_id FROM native_receiving_polling p JOIN native_receiving_accounts r ON r.id=p.receiving_id JOIN native_wallet_accounts a ON a.id=r.wallet_id JOIN native_wallet_enrollments e ON e.id=a.enrollment_id WHERE r.environment='staging' AND e.state='connected' AND p.next_poll_at<=clock_timestamp() AND (p.lease_until IS NULL OR p.lease_until<clock_timestamp()) ORDER BY p.next_poll_at,p.receiving_id FOR UPDATE OF p SKIP LOCKED LIMIT 1),claimed AS(UPDATE native_receiving_polling p SET lease_id=$1,lease_until=clock_timestamp()+interval '90 seconds' FROM due WHERE p.receiving_id=due.receiving_id RETURNING p.*) SELECT r.organization_id,r.id,r.wallet_id,r.proof_document,c.last_position,c.last_signature,c.scan_before,c.pending_head FROM claimed c JOIN native_receiving_accounts r ON r.id=c.receiving_id")
 .bind(lease).fetch_optional(&state.pool).await?;
    r.map(|r| {
        Ok(Claim {
            org: r.try_get("organization_id")?,
            id: r.try_get("id")?,
            wallet: r.try_get("wallet_id")?,
            lease,
            proof: serde_json::from_str(&r.try_get::<String, _>("proof_document")?)
                .map_err(|_| internal())?,
            last_position: r.try_get::<Option<i64>, _>("last_position")?.unwrap_or(0),
            last_signature: r.try_get("last_signature")?,
            before: r.try_get("scan_before")?,
            head: r.try_get("pending_head")?,
        })
    })
    .transpose()
}
fn quantity(v: &Value) -> Result<i64> {
    let s = v
        .as_str()
        .and_then(|v| v.strip_prefix("0x"))
        .filter(|v| !v.is_empty() && v.len() <= 16)
        .ok_or_else(internal)?;
    i64::from_str_radix(s, 16).map_err(|_| internal())
}
async fn scan(state: &IdentityState, c: &Claim) -> Result<()> {
    wallet_control(state, c.org, c.wallet).await?;
    let rpc = native_wallets::alchemy(&state.config)?;
    rpc.verify_network(c.proof.network)
        .await
        .map_err(|_| internal())?;
    let (mut position, mut last, mut before, mut head) = (
        c.last_position,
        c.last_signature.clone(),
        c.before.clone(),
        c.head.clone(),
    );
    let mut ids = std::collections::BTreeSet::new();
    match c.proof.network {
        Network::BaseSepolia => {
            let tip = rpc
                .read(
                    c.proof.network,
                    "eth_getBlockByNumber",
                    json!(["finalized", false]),
                )
                .await
                .map_err(|_| internal())?;
            let tip = quantity(&tip["number"])?;
            if tip < position {
                return Err(conflict("finalized provider head regressed"));
            }
            if tip > position {
                let end = tip.min(position.saturating_add(100));
                let topic = format!(
                    "0x{}{}",
                    "0".repeat(24),
                    c.proof
                        .address
                        .trim_start_matches("0x")
                        .to_ascii_lowercase()
                );
                let logs=rpc.read(c.proof.network,"eth_getLogs",json!([{"fromBlock":format!("0x{:x}",position+1),"toBlock":format!("0x{end:x}"),"address":c.proof.token_identifier,"topics":["0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef",null,topic]}])).await.map_err(|_|internal())?;
                let logs = logs
                    .as_array()
                    .filter(|v| v.len() < 5000)
                    .ok_or_else(internal)?;
                for log in logs {
                    let n = quantity(&log["blockNumber"])?;
                    if n <= position || n > end || log["removed"] != false {
                        return Err(conflict("receiving scan contains inconsistent positions"));
                    };
                    let id = log["transactionHash"].as_str().ok_or_else(internal)?;
                    azums_base::hex(id, 32).map_err(bad)?;
                    ids.insert(id.to_ascii_lowercase());
                }
                position = end;
            }
        }
        Network::SolanaDevnet => {
            let mut params = json!({"limit":25,"commitment":"finalized"});
            if let Some(v) = &before {
                params["before"] = json!(v)
            };
            if let Some(v) = &last {
                params["until"] = json!(v)
            };
            let rows = rpc
                .read(
                    c.proof.network,
                    "getSignaturesForAddress",
                    json!([c.proof.address, params]),
                )
                .await
                .map_err(|_| internal())?;
            let rows = rows
                .as_array()
                .filter(|v| v.len() <= 25)
                .ok_or_else(internal)?;
            if head.is_none() {
                head = rows
                    .first()
                    .and_then(|v| v["signature"].as_str())
                    .map(str::to_owned)
            }
            let mut done = rows.len() < 25;
            let mut seen = std::collections::BTreeSet::new();
            for row in rows {
                let id = row["signature"].as_str().ok_or_else(internal)?;
                azums_solana::base58(id, 64).map_err(bad)?;
                if !seen.insert(id) {
                    return Err(conflict("duplicate receiving scan signature"));
                };
                let slot = row["slot"].as_u64().ok_or_else(internal)?;
                if slot <= c.proof.position {
                    done = true;
                    continue;
                }
                if row.get("err") == Some(&Value::Null) {
                    ids.insert(id.to_owned());
                }
            }
            if done {
                last = head.take().or(last);
                before = None
            } else {
                before = rows
                    .last()
                    .and_then(|v| v["signature"].as_str())
                    .map(str::to_owned)
            }
        }
    }
    let mut tx = state.pool.begin().await?;
    let held:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_receiving_polling WHERE receiving_id=$1 AND lease_id=$2 AND lease_until>clock_timestamp() FOR UPDATE)").bind(c.id).bind(c.lease).fetch_one(&mut *tx).await?;
    if !held {
        return Err(conflict("receiving scan lease expired"));
    }
    for id in ids {
        db::query("INSERT INTO native_deposit_lookups(organization_id,receiving_id,transaction_id) VALUES($1,$2,$3) ON CONFLICT DO NOTHING").bind(c.org).bind(c.id).bind(id).execute(&mut *tx).await?;
    }
    db::query("UPDATE native_receiving_polling SET last_position=$3,last_signature=$4,scan_before=$5,pending_head=$6 WHERE receiving_id=$1 AND lease_id=$2").bind(c.id).bind(c.lease).bind(position).bind(last).bind(before).bind(head).execute(&mut *tx).await?;
    tx.commit().await?;
    let jobs:Vec<String>=db::query_scalar("SELECT transaction_id FROM native_deposit_lookups WHERE receiving_id=$1 AND state='pending' AND next_lookup_at<=clock_timestamp() ORDER BY created_at,transaction_id LIMIT 2").bind(c.id).fetch_all(&state.pool).await?;
    for id in jobs {
        // Retry read-only lookup of the original identity; never submit a transfer.
        let success = match rpc.deposit(&c.proof, &id).await {
            Ok(deposits) => {
                receiving::retain(state, c.org, c.id, deposits).await?;
                true
            }
            Err(_) => false,
        };
        db::query("UPDATE native_deposit_lookups SET attempts=LEAST(attempts,2147483646)+1,next_lookup_at=clock_timestamp()+interval '1 minute',state=CASE WHEN $3 THEN 'verified' ELSE state END WHERE receiving_id=$1 AND transaction_id=$2")
  .bind(c.id).bind(id).bind(success).execute(&state.pool).await?;
    }
    orders::assess_destination(state, c.org, c.id).await?;
    let pending:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_deposit_lookups WHERE receiving_id=$1 AND state='pending')").bind(c.id).fetch_one(&state.pool).await?;
    if pending {
        Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "original receiving lookup remains pending",
        ))
    } else {
        Ok(())
    }
}
pub(crate) async fn tick(state: &IdentityState) -> Result<usize> {
    if !enabled(&state.config) {
        return Ok(0);
    }
    let Some(c) = claim(state).await? else {
        return Ok(0);
    };
    let result = tokio::time::timeout(std::time::Duration::from_secs(25), scan(state, &c)).await;
    let success = matches!(result, Ok(Ok(())));
    db::query("UPDATE native_receiving_polling SET lease_id=NULL,lease_until=NULL,next_poll_at=clock_timestamp()+interval '1 minute',last_result=CASE WHEN last_result='evidence_conflict' THEN last_result WHEN $3 THEN 'observed' ELSE 'provider_deferred' END,last_success_at=CASE WHEN $3 THEN clock_timestamp() ELSE last_success_at END,failures=CASE WHEN $3 THEN 0 ELSE LEAST(failures,2147483646)+1 END WHERE receiving_id=$1 AND lease_id=$2")
 .bind(c.id).bind(c.lease).bind(success).execute(&state.pool).await?;
    if success {
        Ok(1)
    } else {
        Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "receiving provider observation deferred",
        ))
    }
}
