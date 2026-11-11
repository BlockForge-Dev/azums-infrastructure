//! Non-financial, deliberately non-chain-compatible development fixtures.
use azums_domain::{Asset, Network};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::env;
use uuid::Uuid;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Behavior {
    Success,
    ProviderTimeout,
    ChainFailed,
    Reorg,
}

impl Behavior {
    pub fn phases(&self) -> &'static [&'static str] {
        match self {
            Self::Success => &["observed", "confirmed", "finalized"],
            Self::ProviderTimeout => &["observed", "unknown"],
            Self::ChainFailed => &["observed", "failed"],
            Self::Reorg => &["observed", "confirmed", "invalidated"],
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub intent_id: Uuid,
    pub environment: String,
    pub network: Network,
    pub asset: Asset,
    pub sender: String,
    pub recipient: String,
    pub amount_base_units: String,
    pub behavior: Behavior,
}

impl Intent {
    pub fn validate(&self, environment: &str) -> Result<(), &'static str> {
        if self.environment != environment || !matches!(environment, "local" | "sandbox") {
            return Err("fixture environment mismatch");
        }
        if self.intent_id.is_nil() || self.network == Network::Base && self.asset == Asset::Usdt {
            return Err("unsupported fixture identity or asset pair");
        }
        for wallet in [&self.sender, &self.recipient] {
            let suffix = wallet
                .strip_prefix("fixture_wallet_")
                .ok_or("fixture wallets only")?;
            if suffix.is_empty()
                || suffix.len() > 40
                || !suffix
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err("invalid fixture wallet");
            }
        }
        if self.sender == self.recipient {
            return Err("fixture sender and recipient must differ");
        }
        let amount = &self.amount_base_units;
        if amount.starts_with('0')
            || !amount.bytes().all(|b| b.is_ascii_digit())
            || amount.parse::<u64>().ok().filter(|v| *v > 0).is_none()
        {
            return Err("positive canonical u64 fixture amount string required");
        }
        Ok(())
    }

    pub fn digest(&self) -> Result<String, &'static str> {
        let bytes = serde_json::to_vec(self).map_err(|_| "fixture serialization unavailable")?;
        Ok(format!("{:x}", Sha256::digest(bytes)))
    }
}

// This MAC is a fixture-only authorization marker, never an asset signature.
pub fn proof(token: &str, intent: &Intent) -> Result<String, &'static str> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(token.as_bytes()).map_err(|_| "fixture MAC unavailable")?;
    mac.update(b"azums-fixture-only-v1:");
    mac.update(intent.digest()?.as_bytes());
    Ok(format!("fixture_proof_{:x}", mac.finalize().into_bytes()))
}

pub fn proof_valid(token: &str, intent: &Intent, provided: &str) -> bool {
    use subtle::ConstantTimeEq;
    proof(token, intent)
        .is_ok_and(|expected| bool::from(expected.as_bytes().ct_eq(provided.as_bytes())))
}

pub fn enabled_environment(environment: &str) -> Result<(), &'static str> {
    if !matches!(environment, "local" | "sandbox")
        || env::var("AZUMS_LAB_ENABLED").as_deref() != Ok("true")
    {
        return Err(
            "fixture lab must be explicitly enabled in local or sandbox; never staging/production",
        );
    }
    Ok(())
}

pub fn token() -> Result<String, &'static str> {
    let file = env::var("AZUMS_LAB_TOKEN_FILE").map_err(|_| "fixture token file required")?;
    let value = std::fs::read_to_string(file).map_err(|_| "fixture token file unavailable")?;
    let value = value.trim().to_owned();
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("fixture token must be 32 random bytes in hex");
    }
    Ok(value)
}

pub fn source_url(value: &str) -> Result<reqwest::Url, &'static str> {
    let url = reqwest::Url::parse(value).map_err(|_| "invalid fixture source URL")?;
    if url.scheme() != "http"
        || !matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "lab"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        return Err(
            "fixture source must be a local HTTP origin without credentials, query or path",
        );
    }
    Ok(url)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub sequence: i64,
    pub fixture_tx_id: String,
    pub intent: Intent,
    pub phase: String,
}

impl Event {
    pub fn validate(&self, environment: &str) -> Result<(), &'static str> {
        self.intent.validate(environment)?;
        if self.sequence <= 0
            || self.fixture_tx_id != format!("fixture_tx_{}", self.intent.digest()?)
            || !self.intent.behavior.phases().contains(&self.phase.as_str())
        {
            return Err("invalid fixture event");
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EventPage {
    pub environment: String,
    pub evidence_mode: String,
    pub events: Vec<Event>,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Intent {
        Intent {
            intent_id: Uuid::from_u128(1),
            environment: "local".into(),
            network: Network::Solana,
            asset: Asset::Usdt,
            sender: "fixture_wallet_alice".into(),
            recipient: "fixture_wallet_treasury".into(),
            amount_base_units: "1000000".into(),
            behavior: Behavior::Success,
        }
    }
    #[test]
    fn proof_binds_exact_intent_and_credential() -> Result<(), &'static str> {
        let original = fixture();
        let marker = proof("a", &original)?;
        assert!(proof_valid("a", &original, &marker));
        assert!(!proof_valid("b", &original, &marker));
        for field in 0..7 {
            let mut changed = original.clone();
            match field {
                0 => changed.asset = Asset::Usdc,
                1 => changed.network = Network::Base,
                2 => changed.recipient = "fixture_wallet_attacker".into(),
                3 => changed.amount_base_units = "2000000".into(),
                4 => changed.environment = "sandbox".into(),
                5 => changed.intent_id = Uuid::from_u128(2),
                _ => changed.behavior = Behavior::ProviderTimeout,
            }
            assert!(!proof_valid("a", &changed, &marker));
        }
        Ok(())
    }
    #[test]
    fn real_addresses_private_fields_and_ambiguous_amounts_rejected() {
        for amount in ["0", "01", "1.0", "-1", "1e6", "18446744073709551616", ""] {
            let mut value = fixture();
            value.amount_base_units = amount.into();
            assert!(value.validate("local").is_err());
        }
        let mut value = fixture();
        value.recipient = "0x1234".into();
        assert!(value.validate("local").is_err());
        let encoded = serde_json::to_value(fixture());
        if let Ok(mut encoded) = encoded {
            encoded["private_key"] = serde_json::json!("rejected");
            assert!(serde_json::from_value::<Intent>(encoded).is_err());
        } else {
            panic!("fixture JSON unavailable");
        }
    }
    #[test]
    fn local_source_cannot_redirect_configuration_to_external_hosts() {
        assert!(source_url("http://lab:8081").is_ok());
        for url in [
            "https://lab/",
            "http://example.com/",
            "http://user:pass@lab/",
            "http://lab/?token=x",
            "http://lab/path",
            "http://lab/#fragment",
        ] {
            assert!(source_url(url).is_err());
        }
    }
}
