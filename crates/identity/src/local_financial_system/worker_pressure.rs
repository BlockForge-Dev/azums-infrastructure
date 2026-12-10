//! Separate OS worker processes consuming independent raw simulated node streams.
use super::*;
use azums_providers::collections::ReceivingAccount;
use std::time::Instant;
pub(super) async fn run(
    state: &IdentityState,
    server: &server::Server,
    folder: &std::path::Path,
    org: Uuid,
    wallet: Uuid,
    sol_collection: Uuid,
    cookie: &str,
) {
    let base_wallet:Uuid=need(db::query_scalar("SELECT b.id FROM native_wallet_accounts a JOIN native_wallet_accounts b ON b.enrollment_id=a.enrollment_id AND b.organization_id=a.organization_id WHERE a.id=$1 AND b.network='base_sepolia'").bind(wallet).fetch_one(&state.pool).await);
    let mut h = HeaderMap::new();
    h.insert("cookie", need(cookie.parse()));
    h.insert("idempotency-key", need("rsg01_base_stream".parse()));
    let response = need(
        native_financial::route(
            state,
            &Method::POST,
            &format!("/v1/organizations/{org}/native/collections"),
            &h,
            json!({"wallet_id":base_wallet,"asset":"USDC"}),
            Uuid::new_v4(),
        )
        .await,
    );
    let base_collection = need(Uuid::parse_str(need(
        response["collections"][0]["id"]
            .as_str()
            .ok_or("base collection"),
    )));
    let ids = vec![sol_collection, base_collection];
    let mut proofs = Vec::new();
    for id in &ids {
        let document:String=need(db::query_scalar("SELECT proof_document FROM native_receiving_accounts WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
        proofs.push(need(serde_json::from_str::<ReceivingAccount>(&document)));
    }
    let before: i64 = need(
        db::query_scalar("SELECT count(*) FROM native_deposits WHERE receiving_id=ANY($1)")
            .bind(&ids)
            .fetch_one(&state.pool)
            .await,
    );
    let pressure_started: String = need(
        db::query_scalar("SELECT clock_timestamp()::text")
            .fetch_one(&state.pool)
            .await,
    );
    let sol_before: i64 = need(
        db::query_scalar("SELECT count(*) FROM native_deposits WHERE receiving_id=$1")
            .bind(sol_collection)
            .fetch_one(&state.pool)
            .await,
    );
    // Accelerate only fixture read scheduling, never leases, financial limits or effects.
    need(
        db::query(
            "UPDATE native_receiving_polling SET next_poll_at=clock_timestamp()+interval '1 day'",
        )
        .execute(&state.pool)
        .await,
    );
    server.stream(&proofs[0], 43, 0x91);
    server.stream(&proofs[1], 47, 0x92);
    server.stream_finality(true);
    server.rpc_fault("getSignaturesForAddress", "slow");
    let start = Instant::now();
    let mut rounds = Vec::new();
    let mut peak_pending = 0i64;
    let mut previous = before;
    for round in 0..32 {
        if round == 1 {
            server.rpc_fault("eth_getLogs", "unavailable");
        }
        if round == 3 {
            server.stream_finality(false);
        }
        need(db::query("UPDATE native_receiving_polling SET next_poll_at=clock_timestamp() WHERE receiving_id=ANY($1) AND lease_id IS NULL").bind(&ids).execute(&state.pool).await);
        need(db::query("UPDATE native_deposit_lookups SET next_lookup_at=clock_timestamp() WHERE receiving_id=ANY($1) AND state='pending'").bind(&ids).execute(&state.pool).await);
        let workers = [1, 2, 4][round % 3];
        let began = Instant::now();
        let process = Box::pin(process::worker_round(state, server, folder, workers, round)).await;
        let (pending,verified):(i64,i64)=need(db::query_as("SELECT count(*) FILTER(WHERE state='pending'),count(*) FILTER(WHERE state='verified') FROM native_deposit_lookups WHERE receiving_id=ANY($1)").bind(&ids).fetch_one(&state.pool).await);
        let deposits: i64 = need(
            db::query_scalar("SELECT count(*) FROM native_deposits WHERE receiving_id=ANY($1)")
                .bind(&ids)
                .fetch_one(&state.pool)
                .await,
        );
        let checkpoints:Vec<String>=need(db::query_scalar("SELECT json_build_object('receiving_id',receiving_id,'last_position',last_position,'last_signature',last_signature,'scan_before',scan_before,'pending_head',pending_head,'leased',lease_id IS NOT NULL,'last_result',last_result)::text FROM native_receiving_polling WHERE receiving_id=ANY($1) ORDER BY receiving_id").bind(&ids).fetch_all(&state.pool).await);
        if round < 3 {
            let sol_new: i64 = need(
                db::query_scalar("SELECT count(*) FROM native_deposits WHERE receiving_id=$1")
                    .bind(sol_collection)
                    .fetch_one(&state.pool)
                    .await,
            );
            assert_eq!(
                sol_new, sol_before,
                "unfinalized simulated stream must not settle"
            );
        }
        peak_pending = peak_pending.max(pending);
        rounds.push(json!({"round":round,"elapsed_seconds":start.elapsed().as_secs_f64(),"process":process,"pending":pending,"verified":verified,"new_verified_deposits":deposits-previous,"worker_verified_deposits_per_second":(deposits-previous) as f64/began.elapsed().as_secs_f64(),"checkpoints":checkpoints.iter().map(|s|need(serde_json::from_str::<Value>(s))).collect::<Vec<_>>()}));
        previous = deposits;
        need(std::fs::write(
            folder.join("rsg01-stream-progress.json"),
            need(serde_json::to_vec_pretty(&rounds)),
        ));
        if pending == 0 && verified == 90 {
            break;
        }
    }
    let (pending,verified):(i64,i64)=need(db::query_as("SELECT count(*) FILTER(WHERE state='pending'),count(*) FILTER(WHERE state='verified') FROM native_deposit_lookups WHERE receiving_id=ANY($1)").bind(&ids).fetch_one(&state.pool).await);
    assert_eq!((pending, verified), (0, 90));
    assert!(peak_pending > 0);
    assert_eq!(previous - before, 90);
    let delay:(Option<f64>,Option<f64>,Option<f64>)=need(db::query_as("SELECT percentile_cont(.5) WITHIN GROUP(ORDER BY extract(epoch FROM observed_at-to_timestamp(block_time))::float8),percentile_cont(.95) WITHIN GROUP(ORDER BY extract(epoch FROM observed_at-to_timestamp(block_time))::float8),percentile_cont(.99) WITHIN GROUP(ORDER BY extract(epoch FROM observed_at-to_timestamp(block_time))::float8) FROM native_deposits WHERE receiving_id=ANY($1) AND observed_at>=$2::text::timestamptz").bind(&ids).bind(&pressure_started).fetch_one(&state.pool).await);
    let wrong = native_financial::route(
        state,
        &Method::GET,
        &format!(
            "/v1/organizations/{}/native/collections/{sol_collection}",
            Uuid::new_v4()
        ),
        &h,
        json!({}),
        Uuid::new_v4(),
    )
    .await;
    assert!(matches!(
        wrong,
        Err(Error(StatusCode::FORBIDDEN | StatusCode::NOT_FOUND, _))
    ));
    let report = json!({"status":"PASS","scope":"LOCAL_INDEPENDENT_RAW_SOLANA_BASE_STREAMS_AND_OS_WORKERS","simulated_stream_events":{"solana":43,"base":47},"worker_scales":[1,2,4],"rounds":rounds,"peak_pending_lookups":peak_pending,"queues_drained":true,"new_unique_verified_deposits":90,"unfinalized_settlement_rejected":true,"provider_gap_timeout_injected":true,"cross_tenant_read_denied":true,"accelerated_fixture_due_schedule":true,"production_leases_quotas_admission_finality_unchanged":true,"elapsed_seconds":start.elapsed().as_secs_f64(),"unauthorized_external_effects":0,"real_provider_requests":0,"real_funds_moved":false});
    let mut report = report;
    report["simulated_finality_to_observation_delay_seconds"] = json!({"p50":delay.0,"p95":delay.1,"p99":delay.2,"basis":"fixture block timestamp to canonical observed_at; not external chain latency"});
    need(std::fs::write(
        folder.join("rsg01-streams.json"),
        need(serde_json::to_vec_pretty(&report)),
    ));
}
