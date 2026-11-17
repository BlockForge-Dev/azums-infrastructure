use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, Request, State, rejection::JsonRejection},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use azums_fixtures::{Event, EventPage, Intent};
use azums_platform::{
    Config,
    db::{self, Row},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use subtle::ConstantTimeEq;
use uuid::Uuid;

#[derive(Clone)]
struct Lab {
    pool: db::PgPool,
    environment: String,
    token: Arc<String>,
    config: Arc<Config>,
}
struct Error(StatusCode, &'static str);
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({"message":self.1,"evidence_mode":"simulated","mainnet_enabled":false})),
        )
            .into_response()
    }
}
impl From<db::Error> for Error {
    fn from(_: db::Error) -> Self {
        Self(
            StatusCode::SERVICE_UNAVAILABLE,
            "fixture persistence unavailable",
        )
    }
}
fn invalid(message: &'static str) -> Error {
    Error(StatusCode::UNPROCESSABLE_ENTITY, message)
}
type Result<T> = std::result::Result<T, Error>;

async fn observe(mut request: Request<Body>, next: Next) -> Response {
    let id = Uuid::new_v4();
    request
        .extensions_mut()
        .insert(azums_platform::RequestId(id));
    let mut response = next.run(request).await;
    let status = response.status().as_u16();
    if status >= 400 {
        tracing::warn!(event="fixture_request_rejected",request_id=%id,status,alert=status>=500);
    } else {
        tracing::info!(event="fixture_request",request_id=%id,status);
    }
    if let Ok(value) = HeaderValue::from_str(&id.to_string()) {
        response.headers_mut().insert("x-request-id", value);
    }
    response
        .headers_mut()
        .insert("cache-control", HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    response
}
async fn authorize(State(state): State<Lab>, request: Request, next: Next) -> Response {
    let bearer = request
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    if !bearer.is_some_and(|v| {
        bool::from(Sha256::digest(v.as_bytes()).ct_eq(&Sha256::digest(state.token.as_bytes())))
    }) {
        return Error(StatusCode::UNAUTHORIZED, "fixture credential required").into_response();
    }
    next.run(request).await
}
async fn health(State(state): State<Lab>) -> Result<Json<Value>> {
    db::query("SELECT 1").execute(&state.pool).await?;
    Ok(Json(
        json!({"status":"ready","service":"azums-lab","environment":state.environment,"evidence_mode":"simulated","mainnet_enabled":false,"asset_signing":false}),
    ))
}
async fn sign(
    State(state): State<Lab>,
    body: std::result::Result<Json<Intent>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(intent) =
        body.map_err(|_| Error(StatusCode::BAD_REQUEST, "strict fixture JSON required"))?;
    intent.validate(&state.environment).map_err(invalid)?;
    let marker = azums_fixtures::proof(&state.token, &intent).map_err(invalid)?;
    Ok(Json(
        json!({"intent_digest":intent.digest().map_err(invalid)?,"fixture_proof":marker,"evidence_mode":"simulated","real_signature":false}),
    ))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Broadcast {
    intent: Intent,
    fixture_proof: String,
}
async fn broadcast(
    State(state): State<Lab>,
    body: std::result::Result<Json<Broadcast>, JsonRejection>,
) -> Result<Response> {
    let Json(input) =
        body.map_err(|_| Error(StatusCode::BAD_REQUEST, "strict fixture JSON required"))?;
    input.intent.validate(&state.environment).map_err(invalid)?;
    if !azums_fixtures::proof_valid(&state.token, &input.intent, &input.fixture_proof) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "fixture authorization does not match intent",
        ));
    }
    let intent = &input.intent;
    let digest = intent.digest().map_err(invalid)?;
    let tx_id = format!("fixture_tx_{digest}");
    let encoded =
        serde_json::to_string(intent).map_err(|_| invalid("fixture serialization unavailable"))?;
    let mut tx = state.pool.begin().await?;
    // Serial allocation and commit order prevent an indexer from skipping a lower
    // sequence still uncommitted in another broadcaster transaction.
    db::query("SELECT singleton FROM azums_environment WHERE singleton=true FOR UPDATE")
        .fetch_one(&mut *tx)
        .await?;
    let inserted = db::query("INSERT INTO fixture_transactions(environment,intent_id,intent_digest,fixture_tx_id,intent) VALUES($1,$2,$3,$4,$5::jsonb) ON CONFLICT (environment,intent_id) DO NOTHING")
        .bind(&state.environment).bind(intent.intent_id).bind(&digest).bind(&tx_id).bind(&encoded).execute(&mut *tx).await?.rows_affected()==1;
    if inserted {
        for phase in intent.behavior.phases() {
            db::query(
                "INSERT INTO fixture_events(environment,fixture_tx_id,phase) VALUES($1,$2,$3)",
            )
            .bind(&state.environment)
            .bind(&tx_id)
            .bind(phase)
            .execute(&mut *tx)
            .await?;
        }
    } else {
        let previous: String = db::query_scalar(
            "SELECT intent_digest FROM fixture_transactions WHERE environment=$1 AND intent_id=$2",
        )
        .bind(&state.environment)
        .bind(intent.intent_id)
        .fetch_one(&mut *tx)
        .await?;
        if previous != digest {
            return Err(Error(
                StatusCode::CONFLICT,
                "fixture intent identity already has different input",
            ));
        }
    }
    tx.commit().await?;
    Ok((StatusCode::ACCEPTED,Json(json!({"fixture_tx_id":tx_id,"replayed":!inserted,"evidence_mode":"simulated","mainnet_enabled":false}))).into_response())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    after: Option<i64>,
}
async fn events(
    State(state): State<Lab>,
    query: std::result::Result<Query<Cursor>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<EventPage>> {
    let Query(cursor) =
        query.map_err(|_| Error(StatusCode::BAD_REQUEST, "invalid fixture cursor"))?;
    let after = cursor.after.unwrap_or(0);
    if after < 0 {
        return Err(invalid("nonnegative cursor required"));
    }
    let rows=db::query("SELECT e.sequence,e.fixture_tx_id,e.phase,t.intent::text AS intent FROM fixture_events e JOIN fixture_transactions t ON t.environment=e.environment AND t.fixture_tx_id=e.fixture_tx_id WHERE e.environment=$1 AND e.sequence>$2 ORDER BY e.sequence LIMIT 100").bind(&state.environment).bind(after).fetch_all(&state.pool).await?;
    let mut events = vec![];
    for row in rows {
        let encoded: String = row.try_get("intent")?;
        let intent: Intent = serde_json::from_str(&encoded)
            .map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE, "stored fixture invalid"))?;
        events.push(Event {
            sequence: row.try_get("sequence")?,
            fixture_tx_id: row.try_get("fixture_tx_id")?,
            intent,
            phase: row.try_get("phase")?,
        });
    }
    Ok(Json(EventPage {
        environment: state.environment,
        evidence_mode: "simulated".into(),
        events,
    }))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RpcInput {
    jsonrpc: String,
    id: u64,
    method: String,
    params: Value,
}
async fn registry_rpc(
    State(state): State<Lab>,
    Path((provider, asset_id, scenario)): Path<(String, String, String)>,
    body: std::result::Result<Json<RpcInput>, JsonRejection>,
) -> Result<Response> {
    let Json(input) = body.map_err(|_| invalid("strict fixture RPC required"))?;
    if input.jsonrpc != "2.0"
        || !matches!(provider.as_str(), "primary" | "secondary")
        || !azums_registry::sources::SCENARIOS.contains(&scenario.as_str())
    {
        return Err(invalid("invalid fixture source"));
    }
    let secondary = provider == "secondary";
    let a = azums_registry::asset(&asset_id, "2026-11-12.1").map_err(invalid)?;
    if scenario == "both_timeout"
        || scenario == "primary_timeout" && !secondary
        || scenario == "secondary_timeout" && secondary
    {
        tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
    }
    let result = azums_registry::sources::fixture_result(
        &a,
        &input.method,
        &input.params,
        &scenario,
        secondary,
    )
    .map_err(invalid)?;
    let body = if secondary && scenario == "rpc_error" {
        json!({"jsonrpc":"2.0","id":input.id,"error":{"code":-32000,"message":"fixture error"}})
    } else if secondary && scenario == "malformed" {
        json!({"invalid":true})
    } else {
        json!({"jsonrpc":"2.0","id":if secondary && scenario=="wrong_id" {input.id+1} else {input.id},"result":result})
    };
    let mut response = Json(body).into_response();
    response.headers_mut().insert(
        "x-azums-fixture-environment",
        HeaderValue::from_str(if secondary && scenario == "wrong_environment" {
            "other"
        } else {
            &state.environment
        })
        .map_err(|_| invalid("invalid environment"))?,
    );
    Ok(response)
}
async fn collection_webhook(
    State(state): State<Lab>,
    Path(endpoint): Path<Uuid>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    match azums_identity::collection_fixture_receive(
        &state.pool,
        &state.config,
        endpoint,
        &headers,
        &body,
    )
    .await
    {
        Ok(v) => Json(v).into_response(),
        Err(message) => Error(
            if message == "fixture_receiver_unavailable" {
                StatusCode::SERVICE_UNAVAILABLE
            } else {
                StatusCode::BAD_REQUEST
            },
            message,
        )
        .into_response(),
    }
}
async fn payout_submit(State(state): State<Lab>, body: axum::body::Bytes) -> Response {
    match azums_identity::payout_fixture_network(&state.pool, &state.config, Some(&body), None)
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => Error(StatusCode::SERVICE_UNAVAILABLE, e).into_response(),
    }
}
async fn payout_lookup(State(state): State<Lab>, Path(id): Path<Uuid>) -> Response {
    match azums_identity::payout_fixture_network(&state.pool, &state.config, None, Some(id)).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => Error(StatusCode::NOT_FOUND, e).into_response(),
    }
}
async fn billing_submit(State(state): State<Lab>, body: axum::body::Bytes) -> Response {
    match azums_identity::billing_fixture(&state.pool, &state.config, Some(&body), None).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => Error(StatusCode::SERVICE_UNAVAILABLE, e).into_response(),
    }
}
async fn billing_lookup(State(state): State<Lab>, Path(id): Path<Uuid>) -> Response {
    match azums_identity::billing_fixture(&state.pool, &state.config, None, Some(id)).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => Error(StatusCode::NOT_FOUND, e).into_response(),
    }
}
#[tokio::main]
async fn main() -> std::result::Result<(), &'static str> {
    azums_platform::telemetry("azums_lab");
    let config = Config::load()?;
    if config.real_service() {
        return Err("the fixture lab is unavailable in staging and production");
    }
    azums_fixtures::enabled_environment(&config.environment)?;
    let token = Arc::new(azums_fixtures::token()?);
    if config.authorized(&token) {
        return Err("fixture credential must be distinct from operator credential");
    }
    let pool = azums_platform::connect(&config).await?;
    let bind = std::env::var("AZUMS_LAB_BIND").unwrap_or_else(|_| "127.0.0.1:8081".into());
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|_| "fixture bind failed")?;
    let state = Lab {
        pool,
        environment: config.environment.clone(),
        config: Arc::new(config),
        token,
    };
    let protected = Router::new()
        .route("/v1/fixture/billing", post(billing_submit))
        .route("/v1/fixture/billing/{id}", get(billing_lookup))
        .route("/v1/fixture/payouts", post(payout_submit))
        .route("/v1/fixture/payouts/{id}", get(payout_lookup))
        .route(
            "/v1/fixture/webhooks/{endpoint}",
            post(collection_webhook).layer(DefaultBodyLimit::max(16384)),
        )
        .route(
            "/v1/fixture/rpc/{provider}/{asset}/{scenario}",
            post(registry_rpc),
        )
        .route("/v1/fixture/authorize", post(sign))
        .route("/v1/fixture/broadcast", post(broadcast))
        .route("/v1/fixture/events", get(events))
        .route_layer(middleware::from_fn_with_state(state.clone(), authorize));
    let app = Router::new()
        .route("/health/ready", get(health))
        .merge(protected)
        .with_state(state)
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn(observe));
    tracing::info!(
        event = "fixture_lab_started",
        evidence_mode = "simulated",
        mainnet_enabled = false,
        asset_signing = false
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(azums_platform::shutdown())
        .await
        .map_err(|_| "fixture server failed")
}
