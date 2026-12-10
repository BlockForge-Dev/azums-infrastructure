use axum::{
    Extension, Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Request, State, rejection::JsonRejection},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use azums_domain::DiagnosticRequest;
use azums_platform::db as sqlx;
use azums_platform::{Config, EnqueueError, RequestId};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{sync::Arc, time::Instant};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    config: Arc<Config>,
    pool: PgPool,
}

fn problem(status: StatusCode, code: &'static str, message: &'static str, id: Uuid) -> Response {
    (
        status,
        Json(json!({"code":code,"message":message,"request_id":id})),
    )
        .into_response()
}

async fn observe(mut request: Request<Body>, next: Next) -> Response {
    let id = Uuid::new_v4();
    // Four admitted requests per normal database connection. The former 128
    // slots allowed read/authentication queues to exceed the local client's
    // deadline at 100-way load; reject excess work before taking a DB lease.
    let _capacity = if request.uri().path() == "/health/live" {
        None
    } else {
        match azums_platform::runtime::admit_request() {
            Ok(permit) => Some(permit),
            Err(_) => {
                return problem(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "capacity_exceeded",
                    "service is busy; retry the original request later",
                    id,
                );
            }
        }
    };
    let started = Instant::now();
    // Generate server-owned IDs; never log raw URI, headers, body or query strings.
    let method = request.method().clone();
    request.extensions_mut().insert(RequestId(id));
    let response = next.run(request).await;
    let status = response.status();
    if status.is_server_error() {
        tracing::error!(event="http_server_error", request_id=%id, %method, status=status.as_u16(), alert=true);
    } else {
        tracing::info!(event="http_request", request_id=%id, %method, status=status.as_u16(), elapsed_ms=started.elapsed().as_millis() as u64);
    }
    let mut response = response;
    if let Ok(value) = HeaderValue::from_str(&id.to_string()) {
        response.headers_mut().insert("x-request-id", value);
    }
    response
        .headers_mut()
        .insert("cache-control", HeaderValue::from_static("no-store"));
    response.headers_mut().insert("content-security-policy",HeaderValue::from_static("default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; frame-ancestors 'none'; form-action 'self'"));
    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    response
        .headers_mut()
        .insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    response
}

async fn authorize(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let id = request
        .extensions()
        .get::<RequestId>()
        .map_or(Uuid::nil(), |id| id.0);
    let token = request
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    if !token.is_some_and(|value| state.config.authorized(value)) {
        return problem(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "sandbox credential required",
            id,
        );
    }
    next.run(request).await
}

async fn live(Extension(id): Extension<RequestId>) -> Json<Value> {
    Json(json!({"status":"alive","service":"azums-api","request_id":id.0}))
}

async fn ready(State(state): State<AppState>, Extension(id): Extension<RequestId>) -> Response {
    let database = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await;
    if database.is_err() {
        tracing::error!(event="database_unavailable", request_id=%id.0, alert=true);
        return problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "database_unavailable",
            "database unavailable",
            id.0,
        );
    }
    if state.config.real_service() {
        return Json(json!({"status":"ready","database":"ready","environment":state.config.environment,"request_id":id.0})).into_response();
    }
    let healthy: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM worker_heartbeats WHERE environment=$1 AND last_seen > now() - interval '15 seconds')")
        .bind(&state.config.environment).fetch_one(&state.pool).await.unwrap_or(false);
    if !healthy {
        return problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "worker_unavailable",
            "worker heartbeat unavailable",
            id.0,
        );
    }
    (StatusCode::OK, Json(json!({"status":"ready","database":"ready","worker":"ready","environment":state.config.environment,"mainnet_enabled":false,"request_id":id.0}))).into_response()
}

async fn system(State(state): State<AppState>, Extension(id): Extension<RequestId>) -> Json<Value> {
    if state.config.real_service() {
        return Json(
            json!({"name":"Azums","version":env!("CARGO_PKG_VERSION"),"environment":state.config.environment,"evidence_mode":"provider_backed","capabilities":{"identity":"connected","email":"connected","billing":azums_identity::commercial_configuration_status(&state.config),"wallets":"not_connected","collections":"not_connected","checkout":"not_connected","payouts":"not_connected","treasury":"not_connected","gas":"not_connected","crosschain":"not_connected","compliance":"not_connected","outcomes":"not_connected","recovery":"not_connected"},"request_id":id.0}),
        );
    }
    Json(
        json!({"name":"Azums","milestone":"V2 M30","version":env!("CARGO_PKG_VERSION"),
        "environment":state.config.environment,"evidence_mode":"simulated","mainnet_enabled":false,
        "asset_scope":[{"network":"solana","assets":["USDC","USDT"]},{"network":"base","assets":["USDC"]}],
        "cctp":"local_fixture_usdc_only_no_circle_or_live_verification","request_id":id.0}),
    )
}

async fn submit(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    headers: axum::http::HeaderMap,
    body: Result<Json<DiagnosticRequest>, JsonRejection>,
) -> Response {
    let Ok(Json(request)) = body else {
        return problem(
            StatusCode::BAD_REQUEST,
            "invalid_json",
            "valid diagnostic JSON required; unknown fields are rejected",
            id.0,
        );
    };
    if let Err(message) = request.validate(state.config.faults_enabled) {
        return problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "unsupported_diagnostic",
            message,
            id.0,
        );
    }
    let key = headers.get("idempotency-key").and_then(|v| v.to_str().ok());
    let Some(key) = key.filter(|v| {
        !v.is_empty()
            && v.len() <= 128
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    }) else {
        return problem(
            StatusCode::BAD_REQUEST,
            "invalid_idempotency_key",
            "provide a 1-128 character alphanumeric idempotency key using dash, underscore or dot",
            id.0,
        );
    };
    match azums_platform::enqueue(&state.pool, &state.config.environment, key, id.0, &request).await
    {
        Ok(job) => (
            StatusCode::ACCEPTED,
            Json(json!({"job":job,"evidence_mode":"simulated","request_id":id.0})),
        )
            .into_response(),
        Err(EnqueueError::Conflict) => problem(
            StatusCode::CONFLICT,
            "idempotency_conflict",
            "key already identifies different diagnostic input",
            id.0,
        ),
        Err(EnqueueError::Database) => {
            tracing::error!(event="database_unavailable", request_id=%id.0, alert=true);
            problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "database_unavailable",
                "diagnostic persistence unavailable; retry with the same key",
                id.0,
            )
        }
    }
}

async fn job(
    State(state): State<AppState>,
    Extension(id): Extension<RequestId>,
    Path(raw): Path<String>,
) -> Response {
    let Ok(job_id) = Uuid::parse_str(&raw) else {
        return problem(
            StatusCode::BAD_REQUEST,
            "invalid_job_id",
            "valid job ID required",
            id.0,
        );
    };
    match azums_platform::find_job(&state.pool, &state.config.environment, job_id).await {
        Ok(Some(job)) => {
            Json(json!({"job":job,"evidence_mode":"simulated","request_id":id.0})).into_response()
        }
        Ok(None) => problem(
            StatusCode::NOT_FOUND,
            "not_found",
            "diagnostic job not found",
            id.0,
        ),
        Err(_) => problem(
            StatusCode::SERVICE_UNAVAILABLE,
            "database_unavailable",
            "database unavailable",
            id.0,
        ),
    }
}

async fn fault(State(state): State<AppState>, Extension(id): Extension<RequestId>) -> Response {
    if !state.config.faults_enabled {
        return problem(
            StatusCode::NOT_FOUND,
            "not_found",
            "route unavailable",
            id.0,
        );
    }
    problem(
        StatusCode::INTERNAL_SERVER_ERROR,
        "simulated_error",
        "intentional sandbox diagnostic error",
        id.0,
    )
}

async fn missing(Extension(id): Extension<RequestId>) -> Response {
    problem(
        StatusCode::NOT_FOUND,
        "not_found",
        "route unavailable",
        id.0,
    )
}

async fn dashboard() -> axum::response::Html<&'static str> {
    axum::response::Html(include_str!(
        "../../../tests/fixtures/legacy-web/dashboard/index.html"
    ))
}
async fn dashboard_js() -> impl IntoResponse {
    (
        [("content-type", "text/javascript; charset=utf-8")],
        include_str!("../../../tests/fixtures/legacy-web/dashboard/app.js"),
    )
}
async fn dashboard_css() -> impl IntoResponse {
    (
        [("content-type", "text/css; charset=utf-8")],
        include_str!("../../../tests/fixtures/legacy-web/dashboard/app.css"),
    )
}

async fn checkout_page() -> axum::response::Html<&'static str> {
    axum::response::Html(include_str!(
        "../../../tests/fixtures/legacy-web/dashboard/checkout.html"
    ))
}
async fn checkout_js() -> impl IntoResponse {
    (
        [("content-type", "text/javascript; charset=utf-8")],
        include_str!("../../../tests/fixtures/legacy-web/dashboard/checkout.js"),
    )
}
async fn checkout_css() -> impl IntoResponse {
    (
        [("content-type", "text/css; charset=utf-8")],
        include_str!("../../../tests/fixtures/legacy-web/dashboard/checkout.css"),
    )
}
async fn public_site() -> axum::response::Html<&'static str> {
    axum::response::Html(include_str!(
        "../../../tests/fixtures/legacy-web/website/index.html"
    ))
}
async fn developer_site() -> axum::response::Html<&'static str> {
    axum::response::Html(include_str!(
        "../../../tests/fixtures/legacy-web/developer/index.html"
    ))
}
async fn openapi_document() -> impl IntoResponse {
    (
        [("content-type", "application/json; charset=utf-8")],
        include_str!("../../../docs/contracts/v2-m30.openapi.json"),
    )
}
async fn real_openapi_document() -> impl IntoResponse {
    (
        [("content-type", "application/json; charset=utf-8")],
        include_str!("../../../docs/contracts/real-service.openapi.json"),
    )
}

async fn proposed_pricing() -> Response {
    match azums_identity::pricing::catalog() {
        Ok(catalog) => Json(catalog).into_response(),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "Pricing unavailable").into_response(),
    }
}
async fn payment_currencies() -> Response {
    match azums_identity::payment_currencies::catalog() {
        Ok(catalog) => Json(catalog).into_response(),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Payment currencies unavailable",
        )
            .into_response(),
    }
}
async fn public_asset(Path(name): Path<String>) -> Response {
    let (mime, data): (&str, &'static [u8]) = match name.as_str() {
        "public.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../../../tests/fixtures/legacy-web/website/public.css"),
        ),
        "website.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../../../tests/fixtures/legacy-web/website/website.js"),
        ),
        "developer.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../../../tests/fixtures/legacy-web/developer/developer.js"),
        ),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([("content-type", mime)], data).into_response()
}
async fn sdk_asset(Path(name): Path<String>) -> Response {
    let (mime, data): (&str, &'static [u8]) = match name.as_str() {
        "index.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../../../sdk/typescript/dist/index.js"),
        ),
        "operations.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../../../sdk/typescript/dist/operations.js"),
        ),
        "generated.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../../../sdk/typescript/dist/generated.js"),
        ),
        "index.d.ts" => (
            "text/plain; charset=utf-8",
            include_bytes!("../../../sdk/typescript/dist/index.d.ts"),
        ),
        "generated.d.ts" => (
            "text/plain; charset=utf-8",
            include_bytes!("../../../sdk/typescript/dist/generated.d.ts"),
        ),
        "operations.d.ts" => (
            "text/plain; charset=utf-8",
            include_bytes!("../../../sdk/typescript/dist/operations.d.ts"),
        ),
        "azums-sdk.zip" => (
            "application/zip",
            include_bytes!("../../../sdk/typescript/azums-sdk.zip"),
        ),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([("content-type", mime)], data).into_response()
}
fn router(state: AppState) -> Router {
    if state.config.real_service() {
        let identity = azums_identity::router(azums_identity::IdentityState {
            pool: state.pool.clone(),
            config: state.config.clone(),
        });
        return Router::new()
            .route("/openapi.json", get(real_openapi_document))
            .route("/health/live", get(live))
            .route("/health/ready", get(ready))
            .route("/v1/system", get(system))
            .route("/v1/pricing", get(proposed_pricing))
            .route("/v1/pricing/currencies", get(payment_currencies))
            .fallback(missing)
            .with_state(state)
            .merge(identity)
            .layer(DefaultBodyLimit::max(262144))
            .layer(middleware::from_fn(observe));
    }
    let diagnostics = Router::new()
        .route("/jobs", post(submit))
        .route("/jobs/{id}", get(job))
        .route("/diagnostics/error", post(fault))
        .route_layer(middleware::from_fn_with_state(state.clone(), authorize));
    let identity = azums_identity::router(azums_identity::IdentityState {
        pool: state.pool.clone(),
        config: state.config.clone(),
    });
    Router::new()
        .route("/", get(dashboard))
        .route("/site", get(public_site))
        .route("/developers", get(developer_site))
        .route("/openapi.json", get(openapi_document))
        .route("/assets/{name}", get(public_asset))
        .route("/sdk/{name}", get(sdk_asset))
        .route("/assets/app.js", get(dashboard_js))
        .route("/assets/app.css", get(dashboard_css))
        .route("/checkout/{token}", get(checkout_page))
        .route("/assets/checkout.js", get(checkout_js))
        .route("/assets/checkout.css", get(checkout_css))
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .route("/v1/system", get(system))
        .route("/v1/pricing", get(proposed_pricing))
        .route("/v1/pricing/currencies", get(payment_currencies))
        .nest("/v1/sandbox", diagnostics)
        .fallback(missing)
        .with_state(state)
        .merge(identity)
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn(observe))
}

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    if std::env::args().nth(1).as_deref() == Some("paystack-test") {
        return azums_identity::run_paystack_test_operator(std::env::args().skip(2).collect())
            .await;
    }
    if std::env::args().nth(1).as_deref() == Some("provider-test") {
        return azums_providers::operator::run(std::env::args().skip(2).collect()).await;
    }
    azums_platform::telemetry("azums_api");
    let config = Config::load()
        .inspect_err(|_| tracing::error!(event = "invalid_configuration", alert = true))?;
    if std::env::args().nth(1).as_deref() == Some("database-migrate") {
        if std::env::args().count() != 2 {
            return Err("database-migrate takes no arguments");
        }
        azums_platform::database::migrate(&config).await?;
        println!("Database migrations verified; no application or provider worker started.");
        return Ok(());
    }
    azums_identity::validate_commercial_configuration(&config)?;
    if std::env::args().nth(1).as_deref() == Some("integration-status") {
        if std::env::args().count() != 2 {
            return Err("integration-status takes no arguments");
        }
        println!(
            "{}",
            azums_identity::integration_diagnostics(&config).await?
        );
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("browser-wallet-provisioner") {
        let pool = azums_platform::database::connect_wallet_provisioner(&config).await?;
        return azums_identity::run_browser_wallet_provisioner(
            &pool,
            &config,
            std::env::args().skip(2).collect(),
        )
        .await;
    }
    if std::env::var_os("AZUMS_TURNKEY_WALLET_PROVISIONER_SETTINGS_FILE").is_some()
        || std::env::var_os("AZUMS_TURNKEY_WALLET_PROVISIONER_APPROVAL_FILE").is_some()
    {
        return Err("wallet provisioning authority requires an isolated process");
    }
    // The timeout worker retains ordinary runtime authority; it must never
    // receive a credential that can append owner reviews or arm a creation.
    let watchdog = std::env::args().nth(1).as_deref() == Some("provider-oneoff")
        && std::env::args().nth(2).as_deref() == Some("watchdog")
        && std::env::args().count() == 3;
    let browser_oneoff = std::env::args().nth(1).as_deref() == Some("browser-wallet-oneoff");
    let connection = if browser_oneoff
        || std::env::args().nth(1).as_deref() == Some("provider-oneoff") && !watchdog
    {
        azums_platform::database::connect_wallet_operator(&config).await
    } else {
        azums_platform::connect(&config).await
    };
    let pool = connection
        .inspect_err(|_| tracing::error!(event = "startup_database_error", alert = true))?;
    if browser_oneoff {
        return azums_identity::run_browser_oneoff_operator(
            &pool,
            &config,
            std::env::args().skip(2).collect(),
        )
        .await;
    }
    if std::env::args().nth(1).as_deref() == Some("provider-oneoff") {
        return azums_identity::run_provider_oneoff_operator(
            &pool,
            &config,
            std::env::args().skip(2).collect(),
        )
        .await;
    }
    if std::env::args().nth(1).as_deref() == Some("subscription-close-unaccepted") {
        return azums_identity::run_unaccepted_subscription_closure(
            &pool,
            &config,
            std::env::args().skip(2).collect(),
        )
        .await;
    }
    if std::env::args().nth(1).as_deref() == Some("staff-access") {
        let result = azums_identity::run_staff_access_operator(
            &pool,
            &config,
            std::env::args().skip(2).collect(),
        )
        .await?;
        println!("{result}");
        return Ok(());
    }
    if !config.real_service() {
        azums_registry::install(&pool).await?;
    }
    if std::env::args().nth(1).as_deref() == Some("payment-worker") {
        azums_identity::run_payment_worker(&pool, &config).await?;
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("native-observer") {
        return azums_identity::run_native_observer(&pool, &config).await;
    }
    if std::env::args().nth(1).as_deref() == Some("mail-worker") {
        azums_identity::run_mail_worker(&pool, &config).await?;
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("local-mailbox") {
        let recipient = std::env::args().nth(2).ok_or("recipient required")?;
        let value = azums_identity::local_mailbox(&pool, &config, &recipient).await?;
        println!("{value}");
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("local-kyb-review") {
        let args: Vec<String> = std::env::args().skip(2).collect();
        if args.len() != 4 {
            return Err(
                "usage: local-kyb-review <organization-uuid> <submission-uuid> <in_review|fixture_approved|fixture_rejected> <fixture_case_reference>",
            );
        }
        let org = Uuid::parse_str(&args[0]).map_err(|_| "valid organization UUID required")?;
        let submission = Uuid::parse_str(&args[1]).map_err(|_| "valid submission UUID required")?;
        let value =
            azums_identity::review_fixture(&pool, &config, org, submission, &args[2], &args[3])
                .await?;
        println!("{value}");
        return Ok(());
    }
    let listener = tokio::net::TcpListener::bind(config.api_bind)
        .await
        .map_err(|_| "API bind failed")?;
    tracing::info!(event="api_started",environment=%config.environment,mainnet_enabled=false);
    axum::serve(
        listener,
        router(AppState {
            config: Arc::new(config),
            pool,
        })
        .into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(azums_platform::shutdown())
    .await
    .map_err(|_| "API server failed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    #[tokio::test]
    async fn staff_authentication_keeps_origin_csrf_and_api_key_boundaries() {
        let boundary = azums_platform::browser::BrowserBoundary::configure(
            "staging",
            "https://staging.getazums.com",
            Some("https://staging.getazums.com"),
            Some("172.29.45.10"),
        )
        .unwrap_or_else(|_| panic!("trusted staff boundary"));
        let app = app_in_environment("staging", boundary);
        for (path, origin, csrf, bearer) in [
            (
                "/v1/internal/auth/login",
                Some("https://other.example"),
                Some("1"),
                false,
            ),
            (
                "/v1/internal/auth/login",
                Some("https://staging.getazums.com"),
                None,
                false,
            ),
            ("/v1/internal/auth/login", None, Some("1"), false),
            (
                "/v1/public/beta-requests",
                Some("https://other.example"),
                Some("1"),
                false,
            ),
            (
                "/v1/public/beta-requests",
                Some("https://staging.getazums.com"),
                None,
                false,
            ),
            ("/v1/public/beta-requests", None, Some("1"), false),
            ("/v1/public/beta-requests", None, None, true),
            ("/v1/internal/session", None, None, true),
            ("/v1/internal/integrations", None, None, true),
            ("/v1/internal/sections/organizations", None, None, true),
            ("/v1/internal/sections/billing", None, None, true),
            ("/v1/internal/auth/login", None, None, true),
        ] {
            let mut req = Request::builder().uri(path).method(
                if path.ends_with("session")
                    || path.ends_with("integrations")
                    || path.contains("/internal/sections/")
                {
                    "GET"
                } else {
                    "POST"
                },
            );
            req = req.header("x-azums-client-ip", "198.51.100.11");
            if let Some(value) = origin {
                req = req.header("origin", value);
            }
            if let Some(value) = csrf {
                req = req.header("x-azums-csrf", value);
            }
            if bearer {
                req = req.header(
                    "authorization",
                    format!("Bearer azums_staging_{}", "a".repeat(64)),
                );
            }
            let mut req = req
                .body(Body::from("{}"))
                .unwrap_or_else(|_| panic!("bounded staff request"));
            req.extensions_mut()
                .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
                    [172, 29, 45, 10],
                    12345,
                ))));
            let response = app
                .clone()
                .oneshot(req)
                .await
                .unwrap_or_else(|_| panic!("staff boundary response"));
            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{path}");
        }
    }

    fn app() -> Router {
        app_with_boundary(azums_platform::browser::BrowserBoundary::default())
    }

    fn app_with_boundary(browser_boundary: azums_platform::browser::BrowserBoundary) -> Router {
        let environment = if browser_boundary.hosted {
            "sandbox"
        } else {
            "local"
        };
        app_in_environment(environment, browser_boundary)
    }
    fn app_in_environment(
        environment: &str,
        browser_boundary: azums_platform::browser::BrowserBoundary,
    ) -> Router {
        let hosted = browser_boundary.hosted;
        let config = Config {
            environment: environment.into(),
            database_url: "postgres://unused".into(),
            sandbox_token: "x".repeat(64),
            api_bind: ([127, 0, 0, 1], 8080).into(),
            faults_enabled: false,
            identity_key: [0; 32],
            browser_origin: if hosted {
                "https://app.getazums.com"
            } else {
                "http://127.0.0.1:18080"
            }
            .into(),
            browser_boundary,
            smtp_delivery: hosted,
            pilot_emails: if hosted {
                vec!["founder@getazums.com".into()]
            } else {
                vec![]
            },
        };
        let pool = sqlx::postgres::PgPoolOptions::new().connect_lazy("postgres://unused/azums");
        let pool = match pool {
            Ok(p) => p,
            Err(_) => panic!("test connection syntax invalid"),
        };
        router(AppState {
            config: Arc::new(config),
            pool,
        })
    }
    #[tokio::test]
    async fn real_deployments_cannot_reach_financial_fixtures_or_change_realm() {
        for environment in ["staging", "production"] {
            let boundary = azums_platform::browser::BrowserBoundary::configure(
                environment,
                "https://app.getazums.com",
                Some("https://app.getazums.com"),
                Some("172.29.45.10"),
            )
            .unwrap_or_else(|_| panic!("explicit trusted ingress"));
            let app = app_in_environment(environment, boundary);
            let price_response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/v1/pricing")
                        .body(Body::empty())
                        .unwrap_or_else(|_| panic!("pricing request")),
                )
                .await
                .unwrap_or_else(|_| panic!("pricing response"));
            assert_eq!(price_response.status(), StatusCode::OK);
            let price_bytes = axum::body::to_bytes(price_response.into_body(), 65536)
                .await
                .unwrap_or_else(|_| panic!("pricing body"));
            let catalog: Value =
                serde_json::from_slice(&price_bytes).unwrap_or_else(|_| panic!("pricing JSON"));
            assert_eq!(catalog["currency"], "USD");
            assert_eq!(catalog["production_purchases_enabled"], false);
            assert_eq!(catalog["plans"][1]["monthly_minor"], "9900");
            for path in [
                "/v1/organizations/00000000-0000-0000-0000-000000000001/wallets",
                "/v1/organizations/00000000-0000-0000-0000-000000000001/billing/catalog",
                "/v1/checkout/sample",
            ] {
                let request = Request::builder()
                    .uri(path)
                    .body(Body::empty())
                    .unwrap_or_else(|_| panic!("bounded request"));
                let response = app
                    .clone()
                    .oneshot(request)
                    .await
                    .unwrap_or_else(|_| panic!("infallible router"));
                assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
            }
            for path in ["/v1/sandbox/jobs", "/legacy"] {
                let request = Request::builder()
                    .uri(path)
                    .body(Body::empty())
                    .unwrap_or_else(|_| panic!("bounded request"));
                assert_eq!(
                    app.clone()
                        .oneshot(request)
                        .await
                        .unwrap_or_else(|_| panic!("infallible router"))
                        .status(),
                    StatusCode::NOT_FOUND
                );
            }
            let request = Request::builder()
                .uri("/v1/auth/me")
                .header("X-Azums-Environment", "sandbox")
                .body(Body::empty())
                .unwrap_or_else(|_| panic!("bounded request"));
            assert_eq!(
                app.clone()
                    .oneshot(request)
                    .await
                    .unwrap_or_else(|_| panic!("infallible router"))
                    .status(),
                StatusCode::FORBIDDEN
            );
        }
    }

    fn hosted_app() -> Router {
        let boundary = azums_platform::browser::BrowserBoundary::configure(
            "sandbox",
            "https://app.getazums.com",
            Some("https://app.getazums.com"),
            Some("172.29.45.10"),
        );
        match boundary {
            Ok(boundary) => app_with_boundary(boundary),
            Err(_) => panic!("valid test boundary rejected"),
        }
    }

    #[tokio::test]
    async fn hosted_identity_rejects_spoofed_ingress_before_database_access() {
        for peer in [None, Some("127.0.0.1:12000"), Some("172.29.45.11:12000")] {
            let request = Request::builder()
                .uri("/v1/auth/me")
                .header("x-azums-client-ip", "198.51.100.1")
                .body(Body::empty());
            let Ok(mut request) = request else {
                panic!("invalid request fixture")
            };
            if let Some(peer) = peer {
                let Ok(peer) = peer.parse::<std::net::SocketAddr>() else {
                    panic!("invalid peer fixture")
                };
                request
                    .extensions_mut()
                    .insert(axum::extract::ConnectInfo(peer));
            }
            let response = match hosted_app().oneshot(request).await {
                Ok(response) => response,
                Err(_) => panic!("router failed"),
            };
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
        }
    }

    #[tokio::test]
    async fn trusted_ingress_still_requires_exact_origin_and_single_client_header() {
        for duplicate in [false, true] {
            let origin = if duplicate {
                "https://app.getazums.com"
            } else {
                "https://other.getazums.com"
            };
            let request = Request::builder()
                .method("POST")
                .uri("/v1/auth/login")
                .header("origin", origin)
                .header("x-azums-csrf", "1")
                .header("x-azums-client-ip", "198.51.100.1")
                .body(Body::empty());
            let Ok(mut request) = request else {
                panic!("invalid request fixture")
            };
            if duplicate {
                request.headers_mut().append(
                    "x-azums-client-ip",
                    axum::http::HeaderValue::from_static("198.51.100.2"),
                );
            }
            let Ok(peer) = "172.29.45.10:12000".parse::<std::net::SocketAddr>() else {
                panic!("invalid peer fixture")
            };
            request
                .extensions_mut()
                .insert(axum::extract::ConnectInfo(peer));
            let response = match hosted_app().oneshot(request).await {
                Ok(response) => response,
                Err(_) => panic!("router failed"),
            };
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
        }
    }

    #[tokio::test]
    async fn valid_trusted_ingress_reaches_the_existing_router() {
        let request = Request::builder()
            .uri("/v1/auth/not-an-operation")
            .header("x-azums-client-ip", "198.51.100.1")
            .body(Body::empty());
        let Ok(mut request) = request else {
            panic!("invalid request fixture")
        };
        let Ok(peer) = "172.29.45.10:12000".parse::<std::net::SocketAddr>() else {
            panic!("invalid peer fixture")
        };
        request
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(peer));
        let response = match hosted_app().oneshot(request).await {
            Ok(response) => response,
            Err(_) => panic!("router failed"),
        };
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn hosted_missing_origin_rejects_before_account_creation() {
        let builder = Request::builder()
            .method("POST")
            .uri("/v1/auth/register")
            .header("x-azums-csrf", "1")
            .header("x-azums-client-ip", "198.51.100.12")
            .header("content-type", "application/json");
        let Ok(mut request) = builder.body(Body::from(r#"{"email":"outside@getazums.com","password":"private-fixture-password","display_name":"Pilot"}"#)) else { panic!("invalid fixture") };
        let Ok(peer) = "172.29.45.10:12000".parse::<std::net::SocketAddr>() else {
            panic!("invalid peer")
        };
        request
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(peer));
        let response = match hosted_app().oneshot(request).await {
            Ok(response) => response,
            Err(_) => panic!("router failed"),
        };
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn protected_routes_reject_missing_credentials_before_db_access() {
        let request = Request::builder()
            .method("POST")
            .uri("/v1/sandbox/jobs")
            .body(Body::empty());
        let response = match request {
            Ok(request) => app().oneshot(request).await,
            Err(_) => panic!("invalid fixture"),
        };
        let response = match response {
            Ok(r) => r,
            Err(_) => panic!("router failed"),
        };
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(response.headers().contains_key("x-request-id"));
    }

    #[tokio::test]
    async fn wallet_setup_methods_reach_the_identity_boundary() {
        for method in ["GET", "POST"] {
            let request = Request::builder()
                .method(method)
                .uri("/v1/organizations/11111111-1111-4111-8111-111111111111/wallet-enrollments")
                // A mismatched realm is rejected by the real HTTP handler before
                // any database access. Missing method registration returns 405.
                .header("x-azums-environment", "production")
                .body(Body::empty())
                .unwrap_or_else(|_| panic!("bounded wallet request"));
            let response = app()
                .oneshot(request)
                .await
                .unwrap_or_else(|_| panic!("wallet HTTP boundary"));
            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{method}");
        }
        let request = Request::builder()
            .method("DELETE")
            .uri("/v1/organizations/11111111-1111-4111-8111-111111111111/wallet-enrollments")
            .body(Body::empty())
            .unwrap_or_else(|_| panic!("unsupported wallet method"));
        assert_eq!(
            app()
                .oneshot(request)
                .await
                .unwrap_or_else(|_| panic!("wallet HTTP boundary"))
                .status(),
            StatusCode::METHOD_NOT_ALLOWED
        );
    }

    #[tokio::test]
    async fn wallet_control_proof_routes_reach_the_real_identity_boundary() {
        for (method, suffix) in [
            ("GET", "ownership"),
            ("POST", "ownership"),
            ("POST", "ownership-request"),
        ] {
            let path = format!(
                "/v1/organizations/11111111-1111-4111-8111-111111111111/wallets/22222222-2222-4222-8222-222222222222/{suffix}"
            );
            let request = Request::builder()
                .method(method)
                .uri(path)
                .header("x-azums-environment", "production")
                .body(Body::empty())
                .unwrap_or_else(|_| panic!("wallet proof route"));
            let response = app()
                .oneshot(request)
                .await
                .unwrap_or_else(|_| panic!("wallet proof router"));
            assert_eq!(
                response.status(),
                StatusCode::FORBIDDEN,
                "{method} {suffix}"
            );
        }
    }

    #[tokio::test]
    async fn workflow_reads_are_registered_without_mutation_methods() {
        for suffix in [
            "services",
            "workflows",
            "workflows/page/token",
            "workflows/wallet_enrollment/11111111-1111-4111-8111-111111111111",
            "reliability",
        ] {
            for method in ["GET", "POST"] {
                let request = Request::builder()
                    .method(method)
                    .uri(format!(
                        "/v1/organizations/11111111-1111-4111-8111-111111111111/{suffix}"
                    ))
                    .header("x-azums-environment", "production")
                    .body(Body::empty())
                    .unwrap_or_else(|_| panic!("workflow request"));
                let response = app()
                    .oneshot(request)
                    .await
                    .unwrap_or_else(|_| panic!("workflow HTTP boundary"));
                assert_eq!(
                    response.status(),
                    if method == "GET" {
                        StatusCode::FORBIDDEN
                    } else {
                        StatusCode::METHOD_NOT_ALLOWED
                    },
                    "{method} {suffix}"
                );
            }
        }
    }

    #[tokio::test]
    async fn request_ids_are_server_generated_not_client_supplied() {
        let request = Request::builder()
            .uri("/health/live")
            .header("x-request-id", "sensitive-client-input")
            .body(Body::empty());
        let response = match request {
            Ok(request) => app().oneshot(request).await,
            Err(_) => panic!("invalid fixture"),
        };
        let response = match response {
            Ok(r) => r,
            Err(_) => panic!("router failed"),
        };
        assert_eq!(response.status(), StatusCode::OK);
        assert_ne!(
            response
                .headers()
                .get("x-request-id")
                .and_then(|v| v.to_str().ok()),
            Some("sensitive-client-input")
        );
    }
}
