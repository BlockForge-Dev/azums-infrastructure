use azums_platform::db as sqlx;
use azums_platform::{Config, Job};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

async fn tick(pool: &PgPool, config: &Config, owner: Uuid) -> Result<(), &'static str> {
    sqlx::query("INSERT INTO worker_heartbeats (worker_id,environment) VALUES ($1,$2) ON CONFLICT (worker_id) DO UPDATE SET last_seen=now()")
        .bind(owner).bind(&config.environment).execute(pool).await.map_err(|_| "heartbeat failed")?;
    let mut tx = pool.begin().await.map_err(|_| "claim transaction failed")?;
    let claimed = sqlx::query_as::<_,Job>("WITH candidate AS (SELECT id FROM diagnostic_jobs WHERE environment=$1 AND (state='queued' OR (state='running' AND lease_until < now())) ORDER BY created_at FOR UPDATE SKIP LOCKED LIMIT 1) UPDATE diagnostic_jobs j SET state='running',attempts=attempts+1,lease_owner=$2,lease_until=now()+interval '5 seconds',updated_at=now() FROM candidate WHERE j.id=candidate.id RETURNING j.id,j.organization_id,j.request_id,j.network,j.asset,j.scenario,j.state,j.attempts,j.result_code")
        .bind(&config.environment).bind(owner).fetch_optional(&mut *tx).await.map_err(|_| "claim failed")?;
    if let Some(job) = &claimed {
        sqlx::query(
            "INSERT INTO diagnostic_events (job_id,request_id,event_type) VALUES ($1,$2,'claimed')",
        )
        .bind(job.id)
        .bind(job.request_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| "claim event failed")?;
    }
    tx.commit().await.map_err(|_| "claim commit failed")?;
    let Some(job) = claimed else { return Ok(()) };
    tracing::info!(event="job_claimed",job_id=%job.id,request_id=%job.request_id,attempt=job.attempts);
    if job.scenario == "crash_once" && config.faults_enabled && job.attempts == 1 {
        // Fault injection only after durable claim. Supervisor restart must recover the lease.
        tracing::error!(event="simulated_worker_crash",job_id=%job.id,request_id=%job.request_id,alert=true);
        std::process::exit(75);
    }
    let (state, code) = match job.scenario.as_str() {
        "success" | "crash_once" => ("completed", "simulated_success"),
        "provider_timeout" => ("unknown", "simulated_provider_timeout"),
        "worker_error" => ("failed", "simulated_worker_error"),
        _ => return Err("unknown persisted diagnostic scenario"),
    };
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "completion transaction failed")?;
    let changed = sqlx::query("UPDATE diagnostic_jobs SET state=$1,result_code=$2,lease_owner=NULL,lease_until=NULL,updated_at=now() WHERE id=$3 AND lease_owner=$4 AND state='running' AND lease_until > now()")
        .bind(state).bind(code).bind(job.id).bind(owner).execute(&mut *tx).await.map_err(|_| "completion update failed")?;
    if changed.rows_affected() == 1 {
        sqlx::query(
            "INSERT INTO diagnostic_events (job_id,request_id,event_type) VALUES ($1,$2,$3)",
        )
        .bind(job.id)
        .bind(job.request_id)
        .bind(state)
        .execute(&mut *tx)
        .await
        .map_err(|_| "completion event failed")?;
    }
    tx.commit().await.map_err(|_| "completion commit failed")?;
    if changed.rows_affected() == 0 {
        tracing::warn!(event="stale_worker_fenced",job_id=%job.id,request_id=%job.request_id);
    } else if state == "completed" {
        tracing::info!(event="job_completed",job_id=%job.id,request_id=%job.request_id,evidence_mode="simulated");
    } else {
        tracing::error!(event="diagnostic_attention_required",job_id=%job.id,request_id=%job.request_id,result_code=code,alert=true);
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    azums_platform::telemetry("azums_worker");
    let config = Config::load()
        .inspect_err(|_| tracing::error!(event = "invalid_configuration", alert = true))?;
    if config.real_service() {
        return Err("the fixture financial worker is unavailable in staging and production");
    }
    let pool = azums_platform::connect(&config)
        .await
        .inspect_err(|_| tracing::error!(event = "startup_database_error", alert = true))?;
    let owner = Uuid::new_v4();
    tracing::info!(event="worker_started",worker_id=%owner,environment=%config.environment,mainnet_enabled=false);
    let mut interval = tokio::time::interval(Duration::from_millis(250));
    let signal = azums_platform::shutdown();
    tokio::pin!(signal);
    loop {
        tokio::select! {
            _ = &mut signal => break,
            _ = interval.tick() => {
                if azums_identity::billing_collection_tick(&pool,&config,owner).await.is_err(){tracing::warn!(event="billing_fixture_collection_degraded",alert=true);}
                if azums_identity::billing_meter_tick(&pool,&config).await.is_err(){tracing::warn!(event="billing_fixture_meter_degraded",alert=true);}
                if azums_identity::evidence_tick(&pool,&config,owner).await.is_err(){tracing::warn!(event="receipt_fixture_worker_degraded",alert=true);}
                if azums_identity::outcome_tick(&pool,&config).await.is_err(){tracing::warn!(event="outcome_fixture_projection_degraded",alert=true);}
                if azums_identity::crosschain_tick(&pool,&config,owner).await.is_err(){tracing::warn!(event="cctp_fixture_worker_degraded",alert=true);}
                if azums_identity::payout_tick(&pool,&config,owner).await.is_err(){tracing::warn!(event="payout_fixture_worker_degraded",alert=true);}
                if azums_identity::treasury_tick(&pool,&config).await.is_err(){tracing::warn!(event="treasury_fixture_worker_degraded",alert=true);}
                if azums_identity::batch_tick(&pool,&config).await.is_err(){tracing::warn!(event="batch_fixture_worker_degraded",alert=true);}
                if azums_identity::checkout_tick(&pool,&config).await.is_err(){tracing::warn!(event="checkout_fixture_worker_degraded",alert=true);}
                if azums_identity::collection_tick(&pool,&config,owner).await.is_err(){tracing::warn!(event="collection_fixture_worker_degraded",alert=true);}
                if azums_identity::wallet_tick(&pool,&config.environment,owner).await.is_err() {
                    tracing::error!(event="wallet_fixture_worker_failure",worker_id=%owner,alert=true);
                }
                if tick(&pool,&config,owner).await.is_err() {
                    tracing::error!(event="worker_database_failure",worker_id=%owner,alert=true);
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    }
    tracing::info!(event="worker_stopped",worker_id=%owner);
    pool.close().await;
    Ok(())
}
