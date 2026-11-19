//! AnChain Data API intelligence only. No financial risk decision, sanctions
//! clearance, transfer permission or testnet/mainnet substitution is returned.
use crate::{Result, bounded_json, client, digest, test_environment};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    SolanaMainnet,
    EthereumMainnet,
}
impl Protocol {
    fn code(self) -> &'static str {
        match self {
            Self::SolanaMainnet => "sol",
            Self::EthereumMainnet => "eth",
        }
    }
    fn address(self, value: &str) -> Result<()> {
        match self {
            Self::SolanaMainnet => azums_solana::address(value),
            Self::EthereumMainnet => azums_base::address(value),
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    provider: String,
    environment: String,
    api_key: String,
}
pub struct Anchain {
    http: reqwest::Client,
    key: String,
}
#[derive(Serialize, Deserialize)]
pub struct Risk {
    pub score: u8,
    pub level: u8,
    pub verdict_epoch: u64,
    pub stale: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Intelligence {
    pub provider: String,
    pub protocol: Protocol,
    pub address: String,
    pub address_valid: bool,
    pub risk: Option<Risk>,
    pub categories: Vec<String>,
    pub labels: Vec<String>,
    pub observed_epoch: u64,
    pub evidence_sha256: String,
    pub financial_clearance: bool,
    pub sanctions_check_completed: bool,
    pub testnet_applicable: bool,
    pub base_network_verified: bool,
}
impl Anchain {
    pub fn load(environment: &str, path: &Path) -> Result<Self> {
        test_environment(environment)?;
        let raw = std::fs::read(path).map_err(|_| "private AnChain settings unavailable")?;
        if raw.len() > 4096 {
            return Err("AnChain configuration exceeds bound");
        }
        let c: Settings =
            serde_json::from_slice(&raw).map_err(|_| "invalid private AnChain settings")?;
        if c.provider != "anchain_data"
            || c.environment != "staging"
            || !(16..=256).contains(&c.api_key.len())
            || c.api_key.bytes().any(|b| !(b'!'..=b'~').contains(&b))
        {
            return Err("bounded staging AnChain key required");
        }
        Ok(Self {
            http: client()?,
            key: c.api_key,
        })
    }
    pub async fn score(&self, protocol: Protocol, address: &str, now: u64) -> Result<Intelligence> {
        protocol.address(address)?;
        // Fixed TLS origin, redirects disabled, key in a header, one request.
        // A lost reply is never automatically repeated because it may use credits.
        let r = self
            .http
            .get("https://api.anchainai.com/api/intel/address/score")
            .header("x-api-key", &self.key)
            .query(&[("proto", protocol.code()), ("address", address)])
            .send()
            .await
            .map_err(|_| "AnChain result unavailable; do not automatically retry")?;
        if r.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err("AnChain quota or rate limit reached");
        }
        let value = bounded_json(r).await?;
        parse(value, protocol, address, now)
    }
}
fn strings(value: Option<&Value>) -> Result<Vec<String>> {
    let Some(v) = value else { return Ok(vec![]) };
    let values = v
        .as_array()
        .filter(|v| v.len() <= 64)
        .ok_or("bounded provider labels required")?;
    values
        .iter()
        .map(|v| {
            v.as_str()
                .filter(|s| s.len() <= 256 && !s.chars().any(char::is_control))
                .map(str::to_owned)
                .ok_or("invalid provider label")
        })
        .collect()
}
fn parse(value: Value, protocol: Protocol, address: &str, now: u64) -> Result<Intelligence> {
    protocol.address(address)?;
    if value["status"] != 200 || value["err_msg"].as_str() != Some("") {
        return Err("provider did not return successful intelligence");
    }
    let data = value["data"]
        .as_object()
        .filter(|v| v.len() == 1)
        .ok_or("exact queried address evidence required")?;
    let (key, v) = data.iter().next().ok_or("address intelligence missing")?;
    let same = match protocol {
        Protocol::SolanaMainnet => key == address,
        Protocol::EthereumMainnet => key.eq_ignore_ascii_case(address),
    };
    if !same {
        return Err("provider returned another address");
    }
    let valid = v["is_address_valid"]
        .as_bool()
        .ok_or("explicit provider address validity required")?;
    let risk = if valid {
        let raw = &v["risk"];
        let score = raw["score"]
            .as_u64()
            .filter(|v| *v <= 100)
            .ok_or("bounded provider score required")? as u8;
        let level = raw["level"]
            .as_u64()
            .filter(|v| (1..=4).contains(v))
            .ok_or("bounded provider risk level required")? as u8;
        let expected = match score {
            0..=29 => 1,
            30..=50 => 2,
            51..=79 => 3,
            _ => 4,
        };
        if level != expected {
            return Err("provider score and level conflict");
        }
        let epoch = raw["verdict_time"]
            .as_u64()
            .filter(|v| *v > 0 && *v <= now.saturating_add(300))
            .ok_or("provider verdict time invalid")?;
        Some(Risk {
            score,
            level,
            verdict_epoch: epoch,
            stale: now.saturating_sub(epoch) > 86400,
        })
    } else {
        None
    };
    let bytes = serde_json::to_vec(&value).map_err(|_| "provider evidence encoding unavailable")?;
    Ok(Intelligence {
        provider: "anchain_data".into(),
        protocol,
        address: address.into(),
        address_valid: valid,
        risk,
        categories: strings(v.pointer("/self/category"))?,
        labels: strings(v.pointer("/self/detail"))?,
        observed_epoch: now,
        evidence_sha256: digest(&bytes),
        financial_clearance: false,
        sanctions_check_completed: false,
        testnet_applicable: false,
        base_network_verified: false,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const ADDRESS: &str = "0x0000000000000000000000000000000000000001";
    fn fixture() -> Value {
        json!({"status":200,"err_msg":"","data":{ADDRESS:{"is_address_valid":true,"risk":{"score":50,"level":2,"verdict_time":1000},"self":{"category":["unknown"],"detail":[]}}}})
    }
    #[test]
    fn unknown_or_old_intelligence_never_becomes_a_clearance() {
        let v = parse(fixture(), Protocol::EthereumMainnet, ADDRESS, 90000)
            .unwrap_or_else(|_| panic!("test wire"));
        assert!(v.risk.is_some_and(|r| r.stale && r.score == 50));
        assert!(
            !v.financial_clearance
                && !v.sanctions_check_completed
                && !v.testnet_applicable
                && !v.base_network_verified
        );
    }
    #[test]
    fn malformed_mismatched_and_future_evidence_fail_closed() {
        let mut v = fixture();
        v["data"][ADDRESS]["risk"]["level"] = json!(1);
        assert!(parse(v, Protocol::EthereumMainnet, ADDRESS, 1000).is_err());
        let mut v = fixture();
        v["data"][ADDRESS]["risk"]["score"] = json!(101);
        assert!(parse(v, Protocol::EthereumMainnet, ADDRESS, 1000).is_err());
        assert!(
            parse(
                fixture(),
                Protocol::EthereumMainnet,
                "0x0000000000000000000000000000000000000002",
                1000
            )
            .is_err()
        );
        assert!(parse(fixture(), Protocol::EthereumMainnet, ADDRESS, 100).is_err());
        assert!(
            parse(
                json!({"status":200,"err_msg":"","data":{ADDRESS:{"is_address_valid":true}}}),
                Protocol::EthereumMainnet,
                ADDRESS,
                1000
            )
            .is_err()
        );
    }
    #[test]
    fn invalid_address_has_no_risk_result_and_test_network_cannot_be_silently_substituted() {
        let v = parse(
            json!({"status":200,"err_msg":"","data":{ADDRESS:{"is_address_valid":false}}}),
            Protocol::EthereumMainnet,
            ADDRESS,
            1000,
        )
        .unwrap_or_else(|_| panic!("invalid-address wire"));
        assert!(!v.address_valid && v.risk.is_none());
        assert!(serde_json::from_value::<Protocol>(json!("base_sepolia")).is_err());
        assert!(serde_json::from_value::<Protocol>(json!("solana_devnet")).is_err());
        assert!(serde_json::from_value::<Protocol>(json!("base_mainnet")).is_err());
    }
}
