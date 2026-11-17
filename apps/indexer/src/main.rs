use azums_fixtures::EventPage;
use azums_platform::{
    Config,
    db::{self, Row},
};
use std::time::Duration;

async fn cycle(
    pool: &db::PgPool,
    client: &reqwest::Client,
    environment: &str,
    source: &str,
    token: &str,
) -> Result<usize, &'static str> {
    let after: i64 =
        db::query_scalar("SELECT last_sequence FROM fixture_indexer_cursors WHERE environment=$1")
            .bind(environment)
            .fetch_one(pool)
            .await
            .map_err(|_| "fixture cursor unavailable")?;
    let response = client
        .get(format!("{source}v1/fixture/events?after={after}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| "fixture source unavailable")?;
    if response.status() != reqwest::StatusCode::OK {
        return Err("fixture source rejected request");
    }
    // Fixed upper bound before parsing, including when Content-Length is omitted.
    let mut response = response;
    let mut bytes = vec![];
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "fixture source read failed")?
    {
        if bytes.len() + chunk.len() > 524288 {
            return Err("fixture source page exceeds limit");
        }
        bytes.extend_from_slice(&chunk);
    }
    let page: EventPage =
        serde_json::from_slice(&bytes).map_err(|_| "invalid fixture source page")?;
    if page.environment != environment
        || page.evidence_mode != "simulated"
        || page.events.len() > 100
    {
        return Err("fixture source contract mismatch");
    }
    let mut previous = after;
    for event in &page.events {
        event.validate(environment)?;
        if event.sequence <= previous {
            return Err("fixture source sequence not increasing");
        }
        previous = event.sequence;
    }
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "fixture index transaction unavailable")?;
    let row=db::query("SELECT last_sequence,source_origin FROM fixture_indexer_cursors WHERE environment=$1 FOR UPDATE").bind(environment).fetch_one(&mut *tx).await.map_err(|_|"fixture cursor lock failed")?;
    let current: i64 = row
        .try_get("last_sequence")
        .map_err(|_| "invalid fixture cursor")?;
    let origin: String = row
        .try_get("source_origin")
        .map_err(|_| "invalid fixture source")?;
    if origin != source {
        return Err("fixture source cannot change under an existing cursor");
    }
    if current != after {
        return Ok(0);
    } // Another indexer committed this page first.
    for event in &page.events {
        let encoded =
            serde_json::to_string(event).map_err(|_| "fixture event serialization failed")?;
        // Cursor and observations commit together. Conflicts are errors, not ignored data.
        db::query("INSERT INTO fixture_observations(environment,source_sequence,fixture_tx_id,intent_id,phase,event) VALUES($1,$2,$3,$4,$5,$6::jsonb)").bind(environment).bind(event.sequence).bind(&event.fixture_tx_id).bind(event.intent.intent_id).bind(&event.phase).bind(encoded).execute(&mut *tx).await.map_err(|_|"fixture observation insert failed")?;
    }
    db::query(
        "UPDATE fixture_indexer_cursors SET last_sequence=$1,updated_at=now() WHERE environment=$2",
    )
    .bind(previous)
    .bind(environment)
    .execute(&mut *tx)
    .await
    .map_err(|_| "fixture cursor update failed")?;
    tx.commit()
        .await
        .map_err(|_| "fixture index commit failed")?;
    Ok(page.events.len())
}

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    azums_platform::telemetry("azums_indexer");
    let config = Config::load()?;
    if config.real_service() {
        return Err("the fixture indexer is unavailable in staging and production");
    }
    azums_fixtures::enabled_environment(&config.environment)?;
    let token = azums_fixtures::token()?;
    if config.authorized(&token) {
        return Err("fixture credential must differ from operator credential");
    }
    let url = std::env::var("AZUMS_LAB_URL").unwrap_or_else(|_| "http://127.0.0.1:8081/".into());
    let source = azums_fixtures::source_url(&url)?.to_string();
    let pool = azums_platform::connect(&config).await?;
    db::query("INSERT INTO fixture_indexer_cursors(environment,source_origin) VALUES($1,$2) ON CONFLICT DO NOTHING").bind(&config.environment).bind(&source).execute(&pool).await.map_err(|_|"fixture cursor initialization failed")?;
    let bound: String =
        db::query_scalar("SELECT source_origin FROM fixture_indexer_cursors WHERE environment=$1")
            .bind(&config.environment)
            .fetch_one(&pool)
            .await
            .map_err(|_| "fixture source binding unavailable")?;
    if bound != source {
        return Err("existing cursor belongs to another source origin");
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| "fixture client unavailable")?;
    let mut interval = tokio::time::interval(Duration::from_millis(250));
    let shutdown = azums_platform::shutdown();
    tokio::pin!(shutdown);
    tracing::info!(event="fixture_indexer_started",environment=%config.environment,evidence_mode="simulated",mainnet_enabled=false);
    loop {
        tokio::select! {
            _=&mut shutdown=>break,
            _=interval.tick()=>{
                if azums_identity::base_tick(&pool,&config.environment).await.is_err(){tracing::warn!(event="base_fixture_replay_degraded",alert=true);}
                if azums_identity::solana_tick(&pool,&config.environment).await.is_err(){tracing::warn!(event="solana_fixture_replay_degraded",alert=true);}
                match cycle(&pool,&client,&config.environment,&source,&token).await {
                    Ok(count)=>if count>0 {tracing::info!(event="fixture_page_committed",count,evidence_mode="simulated");},
                    Err(_)=>tracing::warn!(event="fixture_indexer_degraded",alert=true,evidence_mode="simulated"),
                }
            }
        }
    }
    pool.close().await;
    Ok(())
}
