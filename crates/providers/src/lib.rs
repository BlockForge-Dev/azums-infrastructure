//! Genuine external testnet adapters used by the existing Rust API.
//! No service, database, customer key store or replacement financial engine.
pub mod alchemy;
pub mod anchain;
pub mod balances;
pub mod browser_key;
pub mod browser_oneoff;
pub mod collections;
pub mod fx;
#[cfg(feature = "local-lab")]
pub mod local_lab;
pub mod native;
pub mod native_receipts;
pub mod operator;
pub mod passkey;
#[cfg(test)]
mod reliability_tests;
pub mod turnkey;
mod turnkey_control;
pub mod turnkey_native_stamp;
pub mod webhook;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::time::Duration;

pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    SolanaDevnet,
    BaseSepolia,
}
impl Network {
    pub fn name(self) -> &'static str {
        match self {
            Self::SolanaDevnet => "solana_devnet",
            Self::BaseSepolia => "base_sepolia",
        }
    }
    pub fn rpc_host(self) -> &'static str {
        match self {
            Self::SolanaDevnet => "solana-devnet.g.alchemy.com",
            Self::BaseSepolia => "base-sepolia.g.alchemy.com",
        }
    }
    pub fn ws_host(self) -> &'static str {
        match self {
            Self::SolanaDevnet => "solana-devnet.streaming.alchemy.com",
            Self::BaseSepolia => "base-sepolia.g.alchemy.com",
        }
    }
}
pub fn test_environment(environment: &str) -> Result<()> {
    if environment != "staging" {
        return Err("genuine provider test adapters are restricted to staging");
    }
    Ok(())
}
pub fn digest(raw: &[u8]) -> String {
    format!("{:x}", Sha256::digest(raw))
}
pub fn client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .user_agent("Azums-Provider-Testnet/1.0")
        .build()
        .map_err(|_| "provider TLS client unavailable")
}
pub async fn bounded_json(response: reqwest::Response) -> Result<Value> {
    if !response.status().is_success() {
        return Err("provider request rejected");
    }
    bounded_json_body(response).await
}
pub(crate) async fn bounded_json_body(response: reqwest::Response) -> Result<Value> {
    if response.content_length().is_some_and(|v| v > 2_097_152) {
        return Err("provider response exceeds bound");
    }
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "provider response unavailable")?
    {
        if bytes.len() + chunk.len() > 2_097_152 {
            return Err("provider response exceeds bound");
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "provider returned invalid JSON")
}
