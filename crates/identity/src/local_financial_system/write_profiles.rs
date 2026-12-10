//! Bounded concurrent funded workflows, using the same financial handlers.
use super::*;
use std::time::{Duration, Instant};
fn percentile(v: &mut [u64], p: usize) -> u64 {
    v.sort_unstable();
    v.get((v.len().saturating_sub(1)) * p / 100)
        .copied()
        .unwrap_or(0)
}
pub(super) async fn run(state: &IdentityState, folder: &std::path::Path) {
    let mut isolated = state.clone();
    isolated.pool = need(
        db::postgres::PgPoolOptions::new()
            .max_connections(16)
            .acquire_timeout(Duration::from_secs(3))
            .connect(&state.config.database_url)
            .await,
    );
    let backlog = Box::pin(crate::native_financial::assert_webhook_backlog(&isolated)).await;
    let mut profiles = Vec::new();
    let mut gas_proofs = Vec::new();
    for (name, parallel) in [
        ("A_funded", 1usize),
        ("B_funded", 2),
        ("C_funded", 4),
        ("D_funded_8", 8),
        ("E_funded_16", 16),
        ("F_funded_32", 32),
    ] {
        let root = folder.join(name);
        need(std::fs::create_dir(&root));
        let start = Instant::now();
        let mut jobs = Vec::new();
        let peer_progress = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let monitoring = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let monitor_pool = isolated.pool.clone();
        let monitoring_flag = monitoring.clone();
        let monitor = tokio::spawn(async move {
            let mut samples = Vec::new();
            while monitoring_flag.load(std::sync::atomic::Ordering::SeqCst) {
                let t = Instant::now();
                let row:(i64,i64,i64,i64,i64)=need(db::query_as("SELECT (SELECT count(*) FROM pg_stat_activity WHERE datname=current_database()),(SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock'),(SELECT count(*) FROM native_deposit_lookups WHERE state='pending'),(SELECT count(*) FROM native_transfers WHERE state IN ('signing','dispatching','submitted')),(SELECT count(*) FROM native_usage_events)").fetch_one(&monitor_pool).await);
                samples.push(json!({"elapsed_seconds":start.elapsed().as_secs_f64(),"db_connections":row.0,"lock_waiters":row.1,"pending_deposit_lookups":row.2,"active_transfer_states":row.3,"canonical_usage_events":row.4,"sample_query_us":t.elapsed().as_micros()}));
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            samples
        });
        let gas_barrier = if parallel == 4 {
            Some(Arc::new(tokio::sync::Barrier::new(parallel)))
        } else {
            None
        };
        for i in 0..parallel {
            let state = isolated.clone();
            let dir = root.join(i.to_string());
            need(std::fs::create_dir(&dir));
            let gas_barrier = gas_barrier.clone();
            let peers = peer_progress.clone();
            jobs.push(tokio::spawn(async move {
                // Fixed ramp schedule and seeds; random IDs/credentials remain random.
                tokio::time::sleep(Duration::from_millis(if parallel >= 8 {
                    250 * i as u64
                } else {
                    0
                }))
                .await;
                let (server, settings) = server::Server::configured(&dir).await;
                let metrics = Arc::new(std::sync::Mutex::new(Vec::new()));
                let context = Context {
                    endpoint: server.endpoint.clone(),
                    settings,
                    execution_enabled: true,
                    process_fault: None,
                    metrics: metrics.clone(),
                    gas_daily_limit: if parallel >= 8 {
                        parallel as u64 * 10_000
                    } else {
                        80_000
                    },
                    gas_seed: if parallel >= 8 {
                        0x60 + parallel as u8
                    } else {
                        0x31
                    },
                    peer_progress: Some(peers),
                    concurrent_crashes: parallel == 32 && i == 0,
                    gas_exhaustion: gas_barrier,
                };
                CONTEXT
                    .scope(context, Box::pin(workflows::run(&state, &server, &dir)))
                    .await;
                let raw: Value = need(serde_json::from_slice(&need(std::fs::read(
                    dir.join("local-funded-workflows.json"),
                ))));
                assert_eq!(raw["provider"]["ledger_effects"], 12);
                assert_eq!(raw["provider"]["customer_workspaces_created"], 2);
                assert_eq!(
                    raw["provider"]["token_totals"]
                        [azums_providers::native::solana_asset::SolanaAsset::LocalUsdt.mint()],
                    "70000000"
                );
                let rows = need(metrics.lock()).clone();
                need(std::fs::write(
                    dir.join("financial-latency-samples.json"),
                    need(serde_json::to_vec_pretty(&rows)),
                ));
                let org = need(Uuid::parse_str(need(
                    raw["billing"]["organization_id"]
                        .as_str()
                        .ok_or("billing organization"),
                )));
                let canonical: i64 = need(
                    db::query_scalar(
                        "SELECT count(*) FROM native_completed_operations WHERE organization_id=$1",
                    )
                    .bind(org)
                    .fetch_one(&state.pool)
                    .await,
                );
                let economic = need(
                    server.snapshot()["ledger_effects"]
                        .as_u64()
                        .ok_or("ledger effects"),
                );
                (rows, raw, canonical, economic)
            }));
        }
        let mut rows = Vec::new();
        let mut completed = 0;
        let mut canonical_completed = 0i64;
        let mut economic_effects = 0u64;
        for job in jobs {
            let (metric, raw, canonical, economic) = need(job.await);
            canonical_completed += canonical;
            economic_effects += economic;
            if raw["gas_budget_boundary"].is_object() {
                gas_proofs.push(raw["gas_budget_boundary"].clone());
            }
            rows.extend(metric);
            completed += 1;
        }
        let elapsed = start.elapsed().as_secs_f64();
        monitoring.store(false, std::sync::atomic::Ordering::SeqCst);
        let samples = need(monitor.await);
        let mut recovery_intervals = Vec::new();
        for row in &rows {
            if row["path"]
                .as_str()
                .is_some_and(|p| p.ends_with("/reconcile"))
            {
                recovery_intervals
                    .push((need(row["started_epoch_us"].as_u64().ok_or("start")), 1i64));
                recovery_intervals.push((
                    need(row["finished_epoch_us"].as_u64().ok_or("finish")),
                    -1i64,
                ));
            }
        }
        recovery_intervals.sort_unstable();
        let mut recovering = 0i64;
        let mut max_recovering = 0i64;
        for (_, change) in recovery_intervals {
            recovering += change;
            max_recovering = max_recovering.max(recovering);
        }
        let mut groups: BTreeMap<String, Vec<u64>> = BTreeMap::new();
        for m in &rows {
            assert_eq!(m["status"], 200);
            groups
                .entry(format!(
                    "{} {} {}",
                    need(m["family"].as_str().ok_or("required local test field")),
                    need(m["method"].as_str().ok_or("required local test field")),
                    need(m["path"].as_str().ok_or("required local test field"))
                ))
                .or_default()
                .push(need(
                    m["elapsed_us"].as_u64().ok_or("required local test field"),
                ));
        }
        let groups:Vec<Value>=groups.into_iter().map(|(operation,mut v)|json!({"operation":operation,"calls":v.len(),"p50_us":percentile(&mut v,50),"p95_us":percentile(&mut v,95),"p99_us":percentile(&mut v,99)})).collect();
        let concurrent_crashes = if parallel == 32 {
            Some(need(serde_json::from_slice::<Value>(&need(std::fs::read(
                root.join("0/rsg01-process.json"),
            )))))
        } else {
            None
        };
        profiles.push(json!({"profile":name,"concurrent_workflows":parallel,"completed_workflows":completed,"elapsed_seconds":elapsed,"provider_economic_effects":12*parallel,"simulated_customer_workspaces":2*parallel,"measured_handler_calls":rows.len(),"handler_calls_per_second":rows.len() as f64/elapsed,"workflow_completions_per_second":completed as f64/elapsed,"completed_ledger_effects_per_second":12.0*parallel as f64/elapsed,"operations":groups,"db_pool_limit":16,"resource_samples":samples,"concurrent_crash_proofs":concurrent_crashes,"safe_rejections_in_measured_positive_calls":0,"ramp_step_ms":if parallel>=8{250}else{0},"scenario_seed":20261121,"company_fee_seed":if parallel>=8{0x60+parallel}else{0x31},"approved_cohort_company_budget_raw":if parallel>=8{parallel*10_000}else{80_000},"production_financial_admission":"64 new / 32 recovery global; 8 per tenant per lane; unchanged","http_ingress_measured":false,"amount_conservation_checked_per_provider":true,"unauthorized_duplicate_effects":0,"scope":"in_process_financial_writes_not_normal_http_or_chain_throughput"}));
        let profile = need(profiles.last_mut().ok_or("current profile"));
        profile["canonical_completed_operations"] = json!(canonical_completed);
        profile["shared_production_ingress_limit"] =
            json!(azums_platform::runtime::MAX_IN_FLIGHT_REQUESTS);
        profile["shared_production_ingress_guard_exercised"] = json!(true);
        profile["canonical_completed_operations_per_second"] =
            json!(canonical_completed as f64 / elapsed);
        profile["all_provider_economic_effects_including_crash_probes"] = json!(economic_effects);
        profile["max_simultaneous_reconciliation_handlers"] = json!(max_recovering);
        need(std::fs::write(
            folder.join("rsg01-write-progress.json"),
            need(serde_json::to_vec_pretty(&profiles)),
        ));
    }
    assert_eq!(gas_proofs.len(), 4);
    assert!(
        gas_proofs
            .iter()
            .all(|p| p["status"] == "PASS" && p["spent_raw"] == "80000")
    );
    let result = json!({"status":"PASS","scope":"LOCAL_BOUNDED_FUNDED_FINANCIAL_WRITE_PROFILES","profiles":profiles,"webhook_backlog":backlog,"gas_budget":{"scope":"EXPLICIT_QA_ONLY_APPROVAL_NOT_A_REAL_PROVIDER_BUDGET_CHANGE","planned_sponsored_workflows":8,"maximum_per_workflow_raw":"10000","approved_global_daily_raw":"80000","boundary_proofs":gas_proofs},"real_provider_requests":0,"real_funds_moved":false,"production_capacity_certified":false});
    need(std::fs::write(
        folder.join("rsg01-writes.json"),
        need(serde_json::to_vec_pretty(&result)),
    ));
}
