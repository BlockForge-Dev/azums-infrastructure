//! OS-process crash proofs. The parent keeps the independent fake provider alive.
use super::*;
use azums_providers::native::solana_asset::SolanaAsset;
use std::{
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn launch(folder: &std::path::Path, input: Value, label: &str) -> Guard {
    let path = folder.join(format!("process-{label}.private.json"));
    need(std::fs::write(&path, need(serde_json::to_vec(&input))));
    let log = need(std::fs::File::create(
        folder.join(format!("process-{label}.log")),
    ));
    let mut cmd = Command::new(need(std::env::current_exe()));
    cmd.env_clear();
    for k in ["SystemRoot", "WINDIR", "PATH", "TEMP", "TMP"] {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    cmd.env("RUST_MIN_STACK", "33554432")
        .env("AZUMS_TEST_PROCESS_INPUT", path)
        .env("AZUMS_NATIVE_WALLETS_ENABLED", "true")
        .env("AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED", "false")
        .args([
            "--ignored",
            "--exact",
            "local_financial_system::process::action_process",
            "--nocapture",
        ])
        .stdout(Stdio::from(need(log.try_clone())))
        .stderr(Stdio::from(log));
    Guard(need(cmd.spawn()))
}
async fn exit(g: &mut Guard) {
    let start = Instant::now();
    loop {
        if let Some(status) = need(g.0.try_wait()) {
            assert!(
                status.success(),
                "process action failed; inspect private child log"
            );
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(40),
            "child action deadline"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
#[tokio::test]
#[ignore = "launched only by the guarded local process controller"]
async fn action_process() {
    let path = PathBuf::from(need(
        std::env::var_os("AZUMS_TEST_PROCESS_INPUT").ok_or("private process input required"),
    ));
    let input: Value = need(serde_json::from_slice(&need(std::fs::read(&path))));
    assert_eq!(input["purpose"], "RSG01_LOCAL_PROCESS_ONLY");
    let database = need(input["database_url"].as_str().ok_or("QA database"));
    let url = need(reqwest::Url::parse(database));
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert_eq!(url.path(), "/azums_commercial_qa");
    let pool = need(
        db::postgres::PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database)
            .await,
    );
    let name: String = need(
        db::query_scalar("SELECT current_database()")
            .fetch_one(&pool)
            .await,
    );
    assert_eq!(name, "azums_commercial_qa");
    let config = Config {
        environment: "staging".into(),
        database_url: database.into(),
        sandbox_token: "unused-local-child-token".repeat(3),
        api_bind: ([127, 0, 0, 1], 0).into(),
        faults_enabled: false,
        identity_key: [7; 32],
        browser_origin: "https://staging.getazums.com".into(),
        browser_boundary: need(azums_platform::browser::BrowserBoundary::configure(
            "staging",
            "https://staging.getazums.com",
            Some("https://staging.getazums.com"),
            Some("172.29.45.10"),
        )),
        smtp_delivery: true,
        pilot_emails: vec![],
    };
    let state = IdentityState {
        pool,
        config: Arc::new(config),
    };
    let settings: BTreeMap<String, PathBuf> =
        need(serde_json::from_value(input["settings"].clone()));
    assert!(settings.values().all(|p| p.parent() == path.parent()));
    let endpoint = need(LocalEndpoint::new(
        need(need(input["transport"]["address"].as_str().ok_or("address")).parse()),
        need(input["transport"]["token"].as_str().ok_or("token")).into(),
    ));
    let barrier = input["barrier"].as_str().map(|v| {
        (
            v.to_string(),
            need(path.parent().ok_or("private input parent")).join("process-barrier"),
        )
    });
    let context = Context {
        endpoint,
        settings,
        execution_enabled: true,
        metrics: Arc::new(std::sync::Mutex::new(Vec::new())),
        process_fault: barrier,
        gas_daily_limit: 50_000,
        gas_exhaustion: None,
        gas_seed: 0x31,
        peer_progress: None,
        concurrent_crashes: false,
    };
    CONTEXT
        .scope(context, async {
            if input["action"] == "polling" {
                let mut results = Vec::new();
                for _ in 0..4 {
                    match native_financial::polling::tick(&state).await {
                        Ok(n) => results.push(json!({"completed":n})),
                        Err(Error(StatusCode::SERVICE_UNAVAILABLE, _)) => {
                            results.push(json!({"deferred":true}))
                        }
                        Err(e) => panic!("local polling worker: {e:?}"),
                    }
                }
                need(std::fs::write(
                    need(path.parent().ok_or("worker folder"))
                        .join(format!("worker-result-{}.json", std::process::id())),
                    need(serde_json::to_vec(&results)),
                ));
                return;
            }
            let mut headers = HeaderMap::new();
            headers.insert(
                "cookie",
                need(need(input["cookie"].as_str().ok_or("cookie")).parse()),
            );
            headers.insert("idempotency-key", need("rsg01_process_original".parse()));
            let org = need(Uuid::parse_str(need(
                input["organization_id"].as_str().ok_or("org"),
            )));
            let id = need(Uuid::parse_str(need(
                input["transfer_id"].as_str().ok_or("transfer"),
            )));
            let action = need(input["action"].as_str().ok_or("action"));
            assert!(matches!(
                action,
                "dispatch" | "reconcile" | "sign" | "signature"
            ));
            let response = need(
                native_financial::route(
                    &state,
                    &Method::POST,
                    &format!("/v1/organizations/{org}/native/payouts/{id}/{action}"),
                    &headers,
                    input.get("body").cloned().unwrap_or(json!({})),
                    Uuid::new_v4(),
                )
                .await,
            );
            need(std::fs::write(
                need(path.parent().ok_or("private input parent")).join("process-result.json"),
                need(serde_json::to_vec(&response)),
            ));
        })
        .await;
}

pub(super) async fn worker_round(
    state: &IdentityState,
    server: &server::Server,
    folder: &std::path::Path,
    count: usize,
    round: usize,
) -> Value {
    let settings = CONTEXT.with(|c| c.settings.clone());
    let mut children = Vec::new();
    for i in 0..count {
        children.push(launch(folder,json!({"purpose":"RSG01_LOCAL_PROCESS_ONLY","database_url":state.config.database_url,"transport":server.transport,"settings":settings,"action":"polling"}),&format!("worker-{round}-{i}")));
    }
    let pids: Vec<_> = children.iter().map(|c| c.0.id()).collect();
    for child in &mut children {
        exit(child).await;
    }
    json!({"worker_processes":count,"pids":pids,"round":round})
}

pub(super) async fn run(
    state: &IdentityState,
    server: &server::Server,
    folder: &std::path::Path,
    f: reliability::Fixture<'_>,
) {
    assert_eq!(state.config.identity_key, [7; 32]);
    assert_eq!(
        need(reqwest::Url::parse(&state.config.database_url)).host_str(),
        Some("127.0.0.1")
    );
    let context = CONTEXT.with(Clone::clone);
    let mut cases = Vec::new();
    for (i, point) in [
        "before_signing_fence",
        "after_signing_provider_commit",
        "before_dispatch_fence",
        "after_provider_commit",
        "after_dispatch_fence",
    ]
    .into_iter()
    .enumerate()
    {
        let case_folder = folder.join(format!("os-crash-{i}"));
        let peer_before = context
            .peer_progress
            .as_ref()
            .map(|n| n.load(std::sync::atomic::Ordering::SeqCst))
            .unwrap_or(0);
        let case_started = Instant::now();
        need(std::fs::create_dir(&case_folder));
        // Child settings refer only to the parent QA folder, not any real credential.
        let child_settings: BTreeMap<String, PathBuf> = context
            .settings
            .iter()
            .map(|(k, v)| {
                let target = case_folder.join(need(v.file_name().ok_or("QA settings name")));
                need(std::fs::copy(v, &target));
                (k.clone(), target)
            })
            .collect();
        let mut h = f.headers.clone();
        h.insert(
            "idempotency-key",
            need(format!("rsg01_os_process_{i}").parse()),
        );
        let response=need(native_financial::route(state,&Method::POST,&format!("/v1/organizations/{}/native/payouts",f.org),&h,json!({"wallet_id":f.wallet,"asset":"TEST_USDT","merchant_reference":format!("os-crash-{i}"),"recipient":f.recipient,"amount_raw":(i+2).to_string(),"max_fee_raw":"5000","source_token_account":f.source,"destination_token_account":f.destination}),Uuid::new_v4()).await);
        let id = need(Uuid::parse_str(need(
            response["transfers"][0]["id"].as_str().ok_or("id"),
        )));
        let request = need(
            native_financial::route(
                state,
                &Method::GET,
                &format!(
                    "/v1/organizations/{}/native/payouts/{id}/signing-request",
                    f.org
                ),
                &h,
                json!({}),
                Uuid::new_v4(),
            )
            .await,
        );
        let assertion = f.key.assertion(
            need(request["original_body"].as_str().ok_or("original")).as_bytes(),
            5000 + i as u32,
        );
        let signing_case = point.contains("signing");
        let assertion_body = need(serde_json::to_value(assertion));
        if !signing_case {
            need(
                native_financial::route(
                    state,
                    &Method::POST,
                    &format!("/v1/organizations/{}/native/payouts/{id}/sign", f.org),
                    &h,
                    assertion_body.clone(),
                    Uuid::new_v4(),
                )
                .await,
            );
        }
        let before = server.snapshot();
        if point == "after_provider_commit" {
            server.rpc_fault("sendTransaction", "crash_after_submission");
        }
        let input = json!({"purpose":"RSG01_LOCAL_PROCESS_ONLY","database_url":state.config.database_url,"transport":server.transport,"settings":child_settings,"organization_id":f.org,"transfer_id":id,"cookie":f.cookie,"action":if signing_case{"sign"}else{"dispatch"},"body":if signing_case{assertion_body}else{json!({})},"barrier":if point=="after_provider_commit"{Value::Null}else{json!(point)}});
        let mut child = launch(&case_folder, input.clone(), "dispatch");
        let child_pid = child.0.id();
        assert_ne!(child_pid, std::process::id());
        let deadline = Instant::now();
        loop {
            let reached = if point == "after_provider_commit" {
                server.snapshot()["submission_calls"] != before["submission_calls"]
            } else {
                case_folder.join("process-barrier").exists()
            };
            if reached {
                break;
            }
            assert!(
                need(child.0.try_wait()).is_none(),
                "child exited before crash boundary; inspect private log"
            );
            assert!(
                deadline.elapsed() < Duration::from_secs(30),
                "crash boundary deadline"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        need(child.0.kill());
        let status = need(child.0.wait());
        assert!(!status.success());
        let (stored,attempts):(String,i32)=need(db::query_as("SELECT state,dispatch_attempts FROM native_transfers WHERE organization_id=$1 AND id=$2").bind(f.org).bind(id).fetch_one(&state.pool).await);
        let mut restarted = input.clone();
        restarted["barrier"] = Value::Null;
        if signing_case {
            assert_eq!(attempts, 0);
            let signing_attempts: i32 = need(db::query_scalar("SELECT signing_attempts FROM native_transfers WHERE organization_id=$1 AND id=$2").bind(f.org).bind(id).fetch_one(&state.pool).await);
            if point == "before_signing_fence" {
                assert_eq!(
                    (stored.as_str(), signing_attempts),
                    ("awaiting_signature", 0)
                );
                assert_eq!(
                    server.snapshot()["customer_signatures"],
                    before["customer_signatures"]
                );
                let mut resume = launch(&case_folder, restarted.clone(), "restart-sign");
                exit(&mut resume).await;
            } else {
                assert_eq!((stored.as_str(), signing_attempts), ("signing", 1));
                assert!(
                    native_financial::route(
                        state,
                        &Method::POST,
                        &format!("/v1/organizations/{}/native/payouts/{id}/sign", f.org),
                        &h,
                        restarted["body"].clone(),
                        Uuid::new_v4()
                    )
                    .await
                    .is_err()
                );
                let original: Value = need(serde_json::from_str(need(
                    request["original_body"]
                        .as_str()
                        .ok_or("required local test field"),
                )));
                let activity = server.original_signing_activity(&original);
                restarted["action"] = json!("signature");
                restarted["body"] = activity["activity"]["result"]["signRawPayloadResult"].clone();
                let mut resume = launch(
                    &case_folder,
                    restarted.clone(),
                    "recover-original-signature",
                );
                exit(&mut resume).await;
            }
            assert_eq!(
                need(
                    server.snapshot()["customer_signatures"]
                        .as_u64()
                        .ok_or("required local test field")
                ) - need(
                    before["customer_signatures"]
                        .as_u64()
                        .ok_or("required local test field")
                ),
                1
            );
            restarted["action"] = json!("dispatch");
            restarted["body"] = json!({});
            let mut resume = launch(&case_folder, restarted.clone(), "restart-dispatch");
            exit(&mut resume).await;
        } else if point == "before_dispatch_fence" {
            assert_eq!((stored.as_str(), attempts), ("signed", 0));
            assert_eq!(
                server.snapshot()["submission_calls"],
                before["submission_calls"]
            );
            let mut resume = launch(&case_folder, restarted.clone(), "restart-dispatch");
            exit(&mut resume).await;
        } else {
            assert_eq!((stored.as_str(), attempts), ("dispatching", 1));
            assert!(
                native_financial::route(
                    state,
                    &Method::POST,
                    &format!("/v1/organizations/{}/native/payouts/{id}/dispatch", f.org),
                    &h,
                    json!({}),
                    Uuid::new_v4()
                )
                .await
                .is_err()
            );
        }
        if point == "after_dispatch_fence" {
            assert_eq!(
                server.snapshot()["submission_calls"],
                before["submission_calls"]
            );
            assert!(
                native_financial::route(
                    state,
                    &Method::POST,
                    &format!("/v1/organizations/{}/native/payouts/{id}/reconcile", f.org),
                    &h,
                    json!({}),
                    Uuid::new_v4()
                )
                .await
                .is_err()
            );
            cases.push(json!({"case":point,"status":"PASS","application_pid_killed":child_pid,"provider_pid_survived":std::process::id(),"outcome":"unknown_original_retained_for_review","provider_submissions":0,"new_dispatch_denied":true}));
        } else {
            restarted["action"] = json!("reconcile");
            let mut resume = launch(&case_folder, restarted, "restart-reconcile");
            exit(&mut resume).await;
            let final_state: String = need(
                db::query_scalar(
                    "SELECT state FROM native_transfers WHERE organization_id=$1 AND id=$2",
                )
                .bind(f.org)
                .bind(id)
                .fetch_one(&state.pool)
                .await,
            );
            assert_eq!(final_state, "finalized");
            let usage:i64=need(db::query_scalar("SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND source_id=$2").bind(f.org).bind(id).fetch_one(&state.pool).await);
            assert_eq!(usage, 1);
            let after = server.snapshot();
            assert_eq!(
                need(
                    after["submission_calls"]
                        .as_u64()
                        .ok_or("required local test field")
                ) - need(
                    before["submission_calls"]
                        .as_u64()
                        .ok_or("required local test field")
                ),
                1
            );
            assert_eq!(
                need(
                    after["ledger_effects"]
                        .as_u64()
                        .ok_or("required local test field")
                ) - need(
                    before["ledger_effects"]
                        .as_u64()
                        .ok_or("required local test field")
                ),
                1
            );
            assert_eq!(before["token_totals"], after["token_totals"]);
            cases.push(json!({"case":point,"status":"PASS","application_pid_killed":child_pid,"provider_pid_survived":std::process::id(),"economic_effects":1,"provider_submissions":1,"billable_operations":1,"new_process_reconciled_original":true}));
        }
        let original = need(serde_json::from_str(need(
            request["original_body"]
                .as_str()
                .ok_or("required local test field"),
        )));
        let activity = server.original_signing_activity(&original);
        let evidence: String = need(db::query_scalar("SELECT json_build_object('state',state,'transaction_id',transaction_id,'signing_attempts',signing_attempts,'dispatch_attempts',dispatch_attempts,'created_at',created_at,'updated_at',updated_at)::text FROM native_transfers WHERE organization_id=$1 AND id=$2")
            .bind(f.org).bind(id).fetch_one(&state.pool).await);
        let case = need(cases.last_mut().ok_or("latest process case"));
        case["organization_id"] = json!(f.org);
        case["transfer_id"] = json!(id);
        case["original_request_sha256"] = json!(crypto::hash(need(
            request["original_body"]
                .as_str()
                .ok_or("required local test field")
        )));
        case["provider_signing_activity_id"] = activity["activity"]["id"].clone();
        case["retained_original"] = need(serde_json::from_str(&evidence));
        case["elapsed_seconds"] = json!(case_started.elapsed().as_secs_f64());
        case["concurrent_peer_handler_completions"] = json!(
            context
                .peer_progress
                .as_ref()
                .map(|n| n.load(std::sync::atomic::Ordering::SeqCst))
                .unwrap_or(0)
                .saturating_sub(peer_before)
        );
    }
    if context.concurrent_crashes {
        assert!(
            cases
                .iter()
                .any(|c| c["concurrent_peer_handler_completions"]
                    .as_u64()
                    .unwrap_or(0)
                    > 0),
            "crash proof must overlap actual peer workflow handlers"
        );
    }
    let report = json!({"status":"PASS","scope":"LOCAL_OS_PROCESS_CRASH_WITH_INDEPENDENT_SIMULATED_PROVIDER","concurrent_financial_load":context.concurrent_crashes,"cases":cases,"real_provider_requests":0,"real_funds_moved":false,"test_asset":SolanaAsset::LocalUsdt.symbol(),"production_certified":false});
    need(std::fs::write(
        folder.join("rsg01-process.json"),
        need(serde_json::to_vec_pretty(&report)),
    ));
}
