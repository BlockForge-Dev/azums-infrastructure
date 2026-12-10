//! In-process test harness, compiled only for the identity test executable.
//! Normal API/worker binaries have no entry point into this context.
use super::*;
use azums_providers::{alchemy::Alchemy, local_lab::LocalEndpoint, turnkey::Turnkey};
use std::{collections::BTreeMap, path::PathBuf};
mod browser_workflow;
mod database_authority;
mod process;
mod provider_faults;
mod reliability;
pub(crate) mod screening;
mod server;
mod wallet_scale_workflow;
mod worker_pressure;
mod workflows;
mod write_profiles;
fn need<T, E: std::fmt::Debug>(value: std::result::Result<T, E>) -> T {
    value.unwrap_or_else(|e| panic!("isolated local financial system: {e:?}"))
}

#[derive(Clone)]
struct Context {
    endpoint: LocalEndpoint,
    settings: BTreeMap<String, PathBuf>,
    execution_enabled: bool,
    process_fault: Option<(String, PathBuf)>,
    metrics: Arc<std::sync::Mutex<Vec<Value>>>,
    gas_daily_limit: u64,
    gas_seed: u8,
    peer_progress: Option<Arc<std::sync::atomic::AtomicUsize>>,
    concurrent_crashes: bool,
    gas_exhaustion: Option<Arc<tokio::sync::Barrier>>,
}
tokio::task_local! {static CONTEXT:Context;}
pub(crate) fn active() -> bool {
    CONTEXT.try_with(|_| ()).is_ok()
}
pub(crate) fn alchemy() -> Option<Alchemy> {
    CONTEXT
        .try_with(|c| Alchemy::isolated_lab(c.endpoint.clone()))
        .ok()
}
pub(crate) fn turnkey() -> Option<Result<Turnkey>> {
    CONTEXT
        .try_with(|c| {
            c.settings
                .get("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
                .ok_or("isolated wallet settings missing")
                .and_then(|path| Turnkey::load("staging", path))
                .map(|p| p.with_isolated_lab(c.endpoint.clone()))
                .map_err(|_| {
                    Error(
                        StatusCode::SERVICE_UNAVAILABLE,
                        "isolated wallet provider unavailable",
                    )
                })
        })
        .ok()
}
pub(crate) fn setting(name: &str) -> Option<std::ffi::OsString> {
    CONTEXT
        .try_with(|c| c.settings.get(name).map(|p| p.as_os_str().to_os_string()))
        .ok()
        .flatten()
}
pub(crate) fn execution_enabled() -> bool {
    CONTEXT.try_with(|c| c.execution_enabled).unwrap_or(false)
}
pub(crate) async fn submit(
    original: &[u8],
    assertion: &azums_providers::passkey::Assertion,
) -> Option<std::result::Result<Value, &'static str>> {
    let endpoint = CONTEXT.try_with(|c| c.endpoint.clone()).ok()?;
    Some(
        azums_providers::passkey::submit_isolated_customer_assertion(
            &endpoint, original, assertion,
        )
        .await,
    )
}

pub(crate) async fn submit_browser(
    original: &[u8],
    expected_public: &str,
    proof: &azums_providers::browser_key::BrowserProof,
) -> Option<std::result::Result<Value, &'static str>> {
    let endpoint = CONTEXT.try_with(|c| c.endpoint.clone()).ok()?;
    Some(
        azums_providers::browser_key::submit_isolated_customer_proof(
            &endpoint,
            original,
            expected_public,
            proof,
        )
        .await,
    )
}

pub(crate) async fn assert_workflows(state: &IdentityState) {
    let database: String = need(
        db::query_scalar("SELECT current_database()")
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(
        database, "azums_commercial_qa",
        "isolated test system requires its disposable database"
    );
    assert_eq!(state.config.environment, "staging");
    let url = need(reqwest::Url::parse(&state.config.database_url));
    assert_eq!(
        url.host_str(),
        Some("127.0.0.1"),
        "test system requires disposable loopback PostgreSQL"
    );
    assert_eq!(url.path(), "/azums_commercial_qa");

    let mut isolated = state.clone();
    let mut config = (*state.config).clone();
    config.browser_origin = "https://staging.getazums.com".into();
    config.browser_boundary = need(azums_platform::browser::BrowserBoundary::configure(
        "staging",
        &config.browser_origin,
        Some(&config.browser_origin),
        Some("172.29.45.10"),
    ));
    isolated.config = Arc::new(config);
    let provisioner =
        if std::env::var("AZUMS_TEST_DATABASE_AUTHORITY").as_deref() == Ok("restricted") {
            database_authority::restrict(&mut isolated).await
        } else {
            None
        };

    let evidence = PathBuf::from(need(std::env::var("AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE")));
    let folder = evidence
        .parent()
        .unwrap_or_else(|| panic!("isolated evidence folder"));
    let (server, settings) = server::Server::configured(folder).await;
    let context = Context {
        endpoint: server.endpoint.clone(),
        settings,
        execution_enabled: true,
        process_fault: None,
        metrics: Arc::new(std::sync::Mutex::new(Vec::new())),
        gas_daily_limit: if std::env::var("AZUMS_TEST_RSG_WRITES").as_deref() == Ok("true") {
            80_000
        } else {
            50_000
        },
        gas_exhaustion: None,
        gas_seed: 0x31,
        peer_progress: None,
        concurrent_crashes: false,
    };
    CONTEXT
        .scope(
            context,
            Box::pin(async {
                if std::env::var("AZUMS_TEST_WALLET_SCALE_ONLY").as_deref() == Ok("true") {
                    Box::pin(wallet_scale_workflow::run(
                        &isolated,
                        &state.pool,
                        folder,
                        provisioner
                            .as_ref()
                            .unwrap_or_else(|| panic!("separate isolated provisioner required")),
                    ))
                    .await;
                } else if std::env::var("AZUMS_TEST_BROWSER_WALLET_ONLY").as_deref() == Ok("true") {
                    Box::pin(browser_workflow::run(
                        &isolated,
                        &server,
                        folder,
                        provisioner.as_ref(),
                    ))
                    .await;
                } else {
                    Box::pin(workflows::run(&isolated, &server, folder)).await;
                }
            }),
        )
        .await;
    assert!(!active(), "local provider context must not escape the test");
    if std::env::var("AZUMS_TEST_RSG_WRITES").as_deref() == Ok("true") {
        write_profiles::run(&isolated, folder).await;
    }
}

fn measure(family: &str, path: &str, method: &Method, elapsed: std::time::Duration, status: u16) {
    let _=CONTEXT.try_with(|c| {
        if !c.concurrent_crashes && let Some(n) = &c.peer_progress { n.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }
        let path=path.split('/').map(|p|if Uuid::parse_str(p).is_ok(){"{id}"}else{p}).collect::<Vec<_>>().join("/");
        let mut rows=need(c.metrics.lock());assert!(rows.len()<10000,"bounded financial metric buffer");
        let finished=need(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)).as_micros();
        rows.push(json!({"family":family,"path":path,"method":method.as_str(),"elapsed_us":elapsed.as_micros(),"started_epoch_us":finished.saturating_sub(elapsed.as_micros()),"finished_epoch_us":finished,"status":status}));
    });
}

pub(crate) async fn process_barrier(point: &str) {
    let target = CONTEXT.try_with(|c| c.process_fault.clone()).ok().flatten();
    if let Some((expected, path)) = target
        && expected == point
    {
        need(std::fs::write(path, std::process::id().to_string()));
        std::future::pending::<()>().await;
    }
}
