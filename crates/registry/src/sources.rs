//! Bounded read-only JSON-RPC transport. The HTTP fixture sources share one operator.
use super::{Asset, asset, manifest};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

pub const SCENARIOS: [&str; 13] = [
    "success",
    "primary_timeout",
    "secondary_timeout",
    "both_timeout",
    "wrong_chain",
    "wrong_decimals",
    "wrong_program",
    "missing_token",
    "malformed",
    "rpc_error",
    "lagging",
    "wrong_id",
    "wrong_environment",
];
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub asset_id: String,
    pub asset_version: String,
    pub scenario: String,
}
fn chain(a: &Asset) -> Result<String, &'static str> {
    manifest()?["networks"]
        .as_array()
        .ok_or("invalid networks")?
        .iter()
        .find(|n| n["network_id"] == a.network_id)
        .and_then(|n| n["chain_identity"].as_str())
        .map(str::to_owned)
        .ok_or("unknown network")
}
async fn rpc(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    environment: &str,
    id: u64,
    method: &str,
    params: Value,
) -> Result<Value, &'static str> {
    let mut response = client
        .post(url)
        .bearer_auth(token)
        .json(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
        .send()
        .await
        .map_err(|_| "unavailable")?;
    if response.status() != reqwest::StatusCode::OK {
        return Err("unavailable");
    }
    if response
        .headers()
        .get("x-azums-fixture-environment")
        .and_then(|v| v.to_str().ok())
        != Some(environment)
    {
        return Err("invalid_environment");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "unavailable")? {
        if bytes.len() + chunk.len() > 65536 {
            return Err("invalid_response");
        }
        bytes.extend_from_slice(&chunk);
    }
    let body: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid_response")?;
    if body["jsonrpc"] != "2.0"
        || body["id"] != id
        || body.get("error").is_some()
        || body.get("result").is_none()
    {
        return Err("invalid_response");
    }
    Ok(body["result"].clone())
}
fn hex_number(v: &Value) -> Result<u64, &'static str> {
    let s = v
        .as_str()
        .and_then(|s| s.strip_prefix("0x"))
        .ok_or("invalid_response")?;
    if s.is_empty() || s.len() > 16 {
        return Err("invalid_response");
    }
    u64::from_str_radix(s, 16).map_err(|_| "invalid_response")
}
async fn read(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    environment: &str,
    a: &Asset,
) -> Result<u64, &'static str> {
    let expected = chain(a).map_err(|_| "invalid_response")?;
    if a.network_id == "solana-mainnet" {
        if rpc(
            client,
            url,
            token,
            environment,
            1,
            "getGenesisHash",
            json!([]),
        )
        .await?
            != expected
        {
            return Err("identity_mismatch");
        }
        let head = rpc(
            client,
            url,
            token,
            environment,
            2,
            "getSlot",
            json!([{"commitment":"finalized"}]),
        )
        .await?
        .as_u64()
        .filter(|h| *h > 0)
        .ok_or("invalid_response")?;
        let value=rpc(client,url,token,environment,3,"getAccountInfo",json!([a.token_identifier,{"encoding":"jsonParsed","commitment":"finalized","minContextSlot":head}])).await?;
        let slot = value["context"]["slot"]
            .as_u64()
            .ok_or("invalid_response")?;
        let mint = &value["value"];
        if slot < head
            || slot - head > 32
            || mint["owner"].as_str() != a.token_program.as_deref()
            || mint["executable"] != false
            || mint["data"]["parsed"]["type"] != "mint"
            || mint["data"]["program"] != "spl-token"
            || mint["data"]["parsed"]["info"]["isInitialized"] != true
            || mint["data"]["parsed"]["info"]["decimals"] != a.decimals
        {
            return Err("asset_metadata_mismatch");
        }
        Ok(slot)
    } else {
        if rpc(client, url, token, environment, 1, "eth_chainId", json!([])).await? != expected {
            return Err("identity_mismatch");
        }
        let block = rpc(
            client,
            url,
            token,
            environment,
            2,
            "eth_getBlockByNumber",
            json!(["finalized", false]),
        )
        .await?;
        let head = hex_number(&block["number"])?;
        if head == 0 {
            return Err("invalid_response");
        }
        let tag = block["number"].clone();
        let code = rpc(
            client,
            url,
            token,
            environment,
            3,
            "eth_getCode",
            json!([a.token_identifier, tag]),
        )
        .await?;
        let code = code
            .as_str()
            .and_then(|s| s.strip_prefix("0x"))
            .ok_or("invalid_response")?;
        if code.is_empty()
            || code.len() % 2 != 0
            || !code.bytes().all(|b| b.is_ascii_hexdigit())
            || code.bytes().all(|b| b == b'0')
        {
            return Err("asset_metadata_mismatch");
        }
        let decimals = rpc(
            client,
            url,
            token,
            environment,
            4,
            "eth_call",
            json!([{"to":a.token_identifier,"data":"0x313ce567"},tag]),
        )
        .await?;
        let word = decimals
            .as_str()
            .and_then(|s| s.strip_prefix("0x"))
            .ok_or("invalid_response")?;
        if word.len() != 64
            || !word.bytes().all(|b| b.is_ascii_hexdigit())
            || word[..62].bytes().any(|b| b != b'0')
            || u8::from_str_radix(&word[62..], 16).ok() != Some(a.decimals)
        {
            return Err("asset_metadata_mismatch");
        }
        Ok(head)
    }
}
fn classify(
    primary: &Result<u64, &str>,
    secondary: &Result<u64, &str>,
) -> (&'static str, &'static str) {
    match (primary, secondary) {
        (Ok(a), Ok(b)) if a.abs_diff(*b) <= 32 => ("healthy", "metadata_agreement"),
        (Ok(_), Ok(_)) => ("unknown", "provider_height_disagreement"),
        (Ok(_), Err("unavailable")) => ("degraded", "primary_only"),
        (Err("unavailable"), Ok(_)) => ("degraded", "secondary_fallback"),
        (Err("unavailable"), Err("unavailable")) => ("unknown", "both_unavailable"),
        _ => ("unknown", "untrusted_provider_response"),
    }
}
pub async fn check(input: Check, environment: &str) -> Result<Value, &'static str> {
    let a = asset(&input.asset_id, &input.asset_version)?;
    if !SCENARIOS.contains(&input.scenario.as_str()) {
        return Err("unknown source fixture scenario");
    }
    azums_fixtures::enabled_environment(environment)?;
    let origin = azums_fixtures::source_url(
        &std::env::var("AZUMS_LAB_URL").unwrap_or_else(|_| "http://127.0.0.1:18081/".into()),
    )?;
    let token = azums_fixtures::token()?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(600))
        .connect_timeout(Duration::from_millis(300))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|_| "source transport unavailable")?;
    let prefix = format!("{origin}v1/fixture/rpc");
    let first = format!("{prefix}/primary/{}/{}", a.asset_id, input.scenario);
    let second = format!("{prefix}/secondary/{}/{}", a.asset_id, input.scenario);
    let (p, s) = tokio::join!(
        read(&client, &first, &token, environment, &a),
        read(&client, &second, &token, environment, &a)
    );
    let (status, reason) = classify(&p, &s);
    let detail = |name: &str, result: Result<u64, &str>| match result {
        Ok(height) => json!({"provider":name,"status":"metadata_matches","height":height}),
        Err(error) => json!({"provider":name,"status":error}),
    };
    Ok(
        json!({"asset_id":a.asset_id,"asset_version":a.asset_version,"manifest_sha256":super::SHA256,"scenario":input.scenario,"status":status,"reason":reason,"providers":[detail("fixture_primary",p),detail("fixture_secondary",s)],"source_mode":"local_fixture","independent_operators":false,"metadata_agreement":status=="healthy","live_source_certified":false,"payment_or_finality_verified":false,"mainnet_enabled":false}),
    )
}

/// RPC-shaped server fixtures exercise the actual bounded transport and parser.
pub fn fixture_result(
    a: &Asset,
    method: &str,
    params: &Value,
    scenario: &str,
    secondary: bool,
) -> Result<Value, &'static str> {
    let bad = secondary;
    let height = if bad && scenario == "lagging" {
        9000
    } else {
        10000
    };
    let decimals = if bad && scenario == "wrong_decimals" {
        18
    } else {
        a.decimals
    };
    match method {
        "getGenesisHash" if params == &json!([]) => Ok(if bad && scenario == "wrong_chain" {
            json!("wrong-cluster")
        } else {
            json!(chain(a)?)
        }),
        "getSlot" if params == &json!([{"commitment":"finalized"}]) => Ok(json!(height)),
        "getAccountInfo"
            if params
                == &json!([a.token_identifier,{"encoding":"jsonParsed","commitment":"finalized","minContextSlot":height}]) =>
        {
            if bad && scenario == "missing_token" {
                return Ok(json!({"context":{"slot":height},"value":null}));
            }
            Ok(
                json!({"context":{"slot":height},"value":{"owner":if bad && scenario=="wrong_program" {"wrong-program"} else {a.token_program.as_deref().unwrap_or("")},"executable":false,"data":{"program":"spl-token","parsed":{"type":"mint","info":{"decimals":decimals,"isInitialized":true}}}}}),
            )
        }
        "eth_chainId" if params == &json!([]) => Ok(if bad && scenario == "wrong_chain" {
            json!("0x1")
        } else {
            json!(chain(a)?)
        }),
        "eth_getBlockByNumber" if params == &json!(["finalized", false]) => {
            Ok(json!({"number":format!("0x{height:x}")}))
        }
        "eth_getCode" if params == &json!([a.token_identifier, format!("0x{height:x}")]) => {
            Ok(json!(
                if bad && matches!(scenario, "wrong_program" | "missing_token") {
                    "0x"
                } else {
                    "0x60016000"
                }
            ))
        }
        "eth_call"
            if params
                == &json!([{"to":a.token_identifier,"data":"0x313ce567"},format!("0x{height:x}")]) =>
        {
            Ok(json!(format!("0x{decimals:064x}")))
        }
        _ => Err("unsupported read-only fixture RPC method or parameters"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disagreement_and_failover_are_distinct() {
        assert_eq!(classify(&Ok(100), &Ok(101)).0, "healthy");
        assert_eq!(
            classify(&Err("unavailable"), &Ok(100)),
            ("degraded", "secondary_fallback")
        );
        assert_eq!(classify(&Ok(100), &Err("identity_mismatch")).0, "unknown");
        assert_eq!(
            classify(&Err("unavailable"), &Err("unavailable")).0,
            "unknown"
        );
        assert_eq!(classify(&Ok(100), &Ok(200)).0, "unknown");
    }
}
