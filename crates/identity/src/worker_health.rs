//! Bounded service metadata only. No payload, credential or financial authority.
use super::*;
pub(super) async fn record(
    pool: &PgPool,
    config: &Config,
    service: &str,
    instance: Uuid,
    success: bool,
    code: &str,
) -> Result<()> {
    if !config.real_service() {
        return Ok(());
    }
    db::query("INSERT INTO service_heartbeats(environment,service,instance_id,last_check_success,detail_code,consecutive_failures) VALUES($1,$2,$3,$4,$5,CASE WHEN $4 THEN 0 ELSE 1 END) ON CONFLICT(environment,service) DO UPDATE SET instance_id=excluded.instance_id,observed_at=clock_timestamp(),last_check_success=excluded.last_check_success,detail_code=excluded.detail_code,consecutive_failures=CASE WHEN excluded.last_check_success THEN 0 WHEN service_heartbeats.instance_id=excluded.instance_id THEN service_heartbeats.consecutive_failures+1 ELSE 1 END")
        .bind(&config.environment).bind(service).bind(instance).bind(success).bind(code).execute(pool).await?;
    Ok(())
}
pub async fn run_native_observer(
    pool: &PgPool,
    config: &Config,
) -> std::result::Result<(), &'static str> {
    if config.environment != "staging" || !super::native_wallets::enabled(config) {
        return Err("native observer requires the staging native-wallet configuration");
    }
    let state = IdentityState {
        pool: pool.clone(),
        config: Arc::new(config.clone()),
    };
    let instance = Uuid::new_v4();
    loop {
        let observed = super::native_observer::tick(&state).await;
        let (success, code) = match observed {
            Ok(poll) if poll.attempted == 0 => (true, "no_wallets_due"),
            Ok(poll) if poll.observed == poll.attempted => (true, "observations_complete"),
            Ok(_) => (false, "provider_deferred"),
            Err(_) => (false, "provider_deferred"),
        };
        if record(pool, config, "native-observer", instance, success, code)
            .await
            .is_err()
        {
            tracing::warn!(event = "native_observer_heartbeat_unavailable");
        }
        let financial = super::native_financial::polling::tick(&state).await;
        let (healthy, detail) = match financial {
            Ok(0) => (success, code),
            Ok(_) => (success, "receiving_observations_complete"),
            Err(_) => (false, "receiving_provider_deferred"),
        };
        if record(pool, config, "native-observer", instance, healthy, detail)
            .await
            .is_err()
        {
            tracing::warn!(event = "native_observer_heartbeat_unavailable");
        }
        let transfers = super::native_financial::transfers::tick(&state).await;
        if super::native_financial::fees::tick(&state).await.is_err() {
            let _ = record(
                pool,
                config,
                "native-observer",
                instance,
                false,
                "native_fee_evidence_deferred",
            )
            .await;
        }
        if super::native_financial::automated_sweeps::tick(&state)
            .await
            .is_err()
        {
            let _ = record(
                pool,
                config,
                "native-observer",
                instance,
                false,
                "sweep_proposal_review_required",
            )
            .await;
        }
        if transfers.is_err() {
            let _ = record(
                pool,
                config,
                "native-observer",
                instance,
                false,
                "native_reconciliation_deferred",
            )
            .await;
        }
        if super::native_financial::webhooks::tick(&state)
            .await
            .is_err()
        {
            let _ = record(
                pool,
                config,
                "native-observer",
                instance,
                false,
                "webhook_delivery_deferred",
            )
            .await;
        }
        if super::native_financial::signing::tick(&state)
            .await
            .is_err()
        {
            let _ = record(
                pool,
                config,
                "native-observer",
                instance,
                false,
                "signing_observation_deferred",
            )
            .await;
        }
        if super::native_financial::tick_cctp_attestations(&state)
            .await
            .is_err()
        {
            let _ = record(
                pool,
                config,
                "native-observer",
                instance,
                false,
                "cctp_attestation_observation_deferred",
            )
            .await;
        }
        tokio::select! {_=azums_platform::shutdown()=>return Ok(()),_=tokio::time::sleep(std::time::Duration::from_secs(30))=>{}}
    }
}
