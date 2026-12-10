//! RSG-01 regression probes against the real financial handlers and PostgreSQL.
use super::*;

fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("RSG-01 financial reliability: {e:?}"))
}

pub(crate) async fn pool_safety(state: &IdentityState, org: Uuid, collection: Uuid) -> Value {
    // A one-connection pool makes a nested acquisition deterministic. An
    // already-open financial transaction must use its own connection for reads.
    let pool = need(
        db::postgres::PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(std::time::Duration::from_secs(5))
            .connect(&state.config.database_url)
            .await,
    );
    let mut isolated = state.clone();
    isolated.pool = pool.clone();
    let started = std::time::Instant::now();
    need(need(
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            orders::assess_destination(&isolated, org, collection),
        )
        .await,
    ));
    let result = json!({"status":"PASS","case":"checkout_assessment_one_connection_pool","pool_max_connections":1,"elapsed_ms":started.elapsed().as_millis(),"nested_acquisition_required":false});
    pool.close().await;
    result
}
