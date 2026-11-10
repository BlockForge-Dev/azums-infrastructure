use azums_domain::{Asset, DiagnosticRequest, Network, Scenario};
use serde_json::Value;
use std::{env, time::Duration};

#[tokio::main]
async fn main() -> Result<(), &'static str> {
    let base = env::var("AZUMS_API_URL").unwrap_or_else(|_| "http://127.0.0.1:18080".to_owned());
    let parsed = reqwest::Url::parse(&base).map_err(|_| "invalid simulator URL")?;
    if parsed.scheme() != "http"
        || !matches!(parsed.host_str(), Some("127.0.0.1" | "localhost" | "api"))
    {
        return Err("M06 simulator only connects to the local API or Compose api service");
    }
    let token = if let Ok(path) = env::var("AZUMS_SANDBOX_TOKEN_FILE") {
        std::fs::read_to_string(path)
            .map_err(|_| "simulator credential file unavailable")?
            .trim()
            .to_owned()
    } else {
        env::var("AZUMS_SANDBOX_TOKEN").map_err(|_| "simulator credential required")?
    };
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| "simulator client failed")?;
    for (network, asset) in [
        (Network::Solana, Asset::Usdc),
        (Network::Solana, Asset::Usdt),
        (Network::Base, Asset::Usdc),
    ] {
        let request = DiagnosticRequest {
            network,
            asset,
            scenario: Scenario::Success,
        };
        let response = client
            .post(format!("{base}/v1/sandbox/jobs"))
            .bearer_auth(&token)
            .header("idempotency-key", uuid::Uuid::new_v4().to_string())
            .json(&request)
            .send()
            .await
            .map_err(|_| "API unavailable")?;
        if response.status() != reqwest::StatusCode::ACCEPTED {
            return Err("diagnostic rejected");
        }
        let value: Value = response.json().await.map_err(|_| "invalid API response")?;
        let id = value["job"]["id"].as_str().ok_or("missing job identity")?;
        let mut completed = false;
        for _ in 0..60 {
            let value: Value = client
                .get(format!("{base}/v1/sandbox/jobs/{id}"))
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|_| "API unavailable")?
                .json()
                .await
                .map_err(|_| "invalid job response")?;
            if value["job"]["state"] == "completed" {
                println!(
                    "{}",
                    serde_json::json!({"job_id":id,"network":request.network_name(),"asset":request.asset_name(),"state":"completed","evidence_mode":"simulated","mainnet_enabled":false})
                );
                completed = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        if !completed {
            return Err("diagnostic worker did not complete before deadline");
        }
    }
    Ok(())
}
