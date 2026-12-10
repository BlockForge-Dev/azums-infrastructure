//! Fixed-host, bounded genuine Alchemy Devnet/Sepolia RPC and subscriptions.
use crate::{Network, Result, bounded_json, client, digest, test_environment};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, time::Duration};
#[cfg(all(test, feature = "local-lab"))]
mod lab_tests;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Secrets {
    api_key: String,
    application: String,
    networks: Vec<Network>,
    captured_at: String,
}

pub struct Alchemy {
    http: reqwest::Client,
    key: String,
    #[cfg(feature = "local-lab")]
    lab: Option<crate::local_lab::LocalEndpoint>,
}
impl Alchemy {
    pub fn load(environment: &str, path: &Path) -> Result<Self> {
        test_environment(environment)?;
        let raw = std::fs::read(path).map_err(|_| "Alchemy private configuration unavailable")?;
        if raw.len() > 8192 {
            return Err("Alchemy configuration exceeds bound");
        }
        let secret: Secrets =
            serde_json::from_slice(&raw).map_err(|_| "invalid Alchemy configuration")?;
        if !(20..=128).contains(&secret.api_key.len())
            || !secret
                .api_key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            || secret.application != "Azums Staging"
            || secret.networks.len() != 2
            || !secret.networks.contains(&Network::SolanaDevnet)
            || !secret.networks.contains(&Network::BaseSepolia)
            || secret.captured_at.is_empty()
        {
            return Err("dedicated testnet Alchemy configuration required");
        }
        Ok(Self {
            http: client()?,
            key: secret.api_key,
            #[cfg(feature = "local-lab")]
            lab: None,
        })
    }
    #[cfg(feature = "local-lab")]
    pub fn isolated_lab(endpoint: crate::local_lab::LocalEndpoint) -> Self {
        Self {
            http: endpoint.client(),
            key: String::new(),
            lab: Some(endpoint),
        }
    }
    pub(crate) fn is_local_lab(&self) -> bool {
        #[cfg(feature = "local-lab")]
        {
            self.lab.is_some()
        }
        #[cfg(not(feature = "local-lab"))]
        {
            false
        }
    }
    pub(crate) async fn rpc(&self, network: Network, method: &str, params: Value) -> Result<Value> {
        #[cfg(feature = "local-lab")]
        if let Some(lab) = &self.lab {
            let body = lab
                .request(
                    "/rpc",
                    Some(network),
                    json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}),
                )
                .await?;
            if body["jsonrpc"] != "2.0"
                || body["id"] != 1
                || body.get("error").is_some_and(|v| !v.is_null())
            {
                return Err("isolated RPC result rejected");
            }
            return body
                .get("result")
                .cloned()
                .ok_or("isolated RPC result missing");
        }
        let response = self
            .http
            .post(format!("https://{}/v2/{}", network.rpc_host(), self.key))
            .json(&json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
            .send()
            .await
            .map_err(|_| "Alchemy transport unavailable")?;
        let body = bounded_json(response).await?;
        if body.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
            || body.get("id").and_then(Value::as_u64) != Some(1)
            || body.get("error").is_some_and(|v| !v.is_null())
        {
            return Err("Alchemy RPC request rejected");
        }
        body.get("result").cloned().ok_or("Alchemy result missing")
    }
    pub async fn verify_network(&self, network: Network) -> Result<Value> {
        let (method, expected) = match network {
            Network::SolanaDevnet => (
                "getGenesisHash",
                "EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG",
            ),
            Network::BaseSepolia => ("eth_chainId", "0x14a34"),
        };
        let result = self.rpc(network, method, json!([])).await?;
        if result.as_str() != Some(expected) {
            return Err("RPC network identity mismatch; refusing further operations");
        }
        Ok(json!({"network":network,"identity":result,"provider":"alchemy","testnet":true}))
    }
    pub async fn read(&self, network: Network, method: &str, params: Value) -> Result<Value> {
        let allowed = match network {
            Network::SolanaDevnet => matches!(
                method,
                "getGenesisHash"
                    | "getFeeForMessage"
                    | "getHealth"
                    | "getVersion"
                    | "getSlot"
                    | "getBlockHeight"
                    | "getBlock"
                    | "getBlockTime"
                    | "getLatestBlockhash"
                    | "getAccountInfo"
                    | "getMultipleAccounts"
                    | "getBalance"
                    | "getTokenAccountsByOwner"
                    | "getTokenSupply"
                    | "getTokenAccountBalance"
                    | "getSignatureStatuses"
                    | "getTransaction"
                    | "getSignaturesForAddress"
                    | "getMinimumBalanceForRentExemption"
            ),
            Network::BaseSepolia => matches!(
                method,
                "eth_chainId"
                    | "eth_blockNumber"
                    | "eth_getBlockByNumber"
                    | "eth_getTransactionByHash"
                    | "eth_getTransactionReceipt"
                    | "eth_getBalance"
                    | "eth_getTransactionCount"
                    | "eth_gasPrice"
                    | "eth_estimateGas"
                    | "eth_call"
                    | "eth_getCode"
                    | "eth_getStorageAt"
                    | "eth_getLogs"
            ),
        };
        if !allowed {
            return Err("RPC method is not an allowed testnet read");
        }
        if serde_json::to_vec(&params)
            .map_err(|_| "RPC parameter encoding failed")?
            .len()
            > 16384
        {
            return Err("RPC parameters exceed bound");
        }
        self.rpc(network, method, params).await
    }
    pub async fn submit_verified(
        &self,
        network: Network,
        transaction: &crate::native::VerifiedTransaction,
    ) -> Result<Value> {
        if transaction.is_local_only() && !self.is_local_lab() {
            return Err("local test funds cannot be submitted to a real provider");
        }
        if transaction.network() != network {
            return Err("signed transaction network mismatch");
        }
        self.verify_network(network).await?;
        match network {
   Network::SolanaDevnet=>self.rpc(network,"sendTransaction",json!([transaction.encoded(),{"encoding":"base64","skipPreflight":false,"preflightCommitment":"confirmed","maxRetries":0}])).await,
   Network::BaseSepolia=>self.rpc(network,"eth_sendRawTransaction",json!([transaction.encoded()])).await,
  }
    }
    pub async fn request_devnet_airdrop(&self, address: &str) -> Result<Value> {
        self.verify_network(Network::SolanaDevnet).await?;
        crate::native::solana_public(address)?;
        self.rpc(
            Network::SolanaDevnet,
            "requestAirdrop",
            json!([address,1_000_000_000u64,{"commitment":"confirmed"}]),
        )
        .await
    }
    pub async fn subscription_probe(&self, network: Network) -> Result<Value> {
        if self.is_local_lab() {
            return Err("isolated local provider does not open external subscriptions");
        }
        use tokio_tungstenite::tungstenite::Message;
        self.verify_network(network).await?;
        let url = format!("wss://{}/v2/{}", network.ws_host(), self.key);
        let (mut stream, _) = tokio::time::timeout(
            Duration::from_secs(15),
            tokio_tungstenite::connect_async(url),
        )
        .await
        .map_err(|_| "Alchemy subscription connection timed out")?
        .map_err(|_| "Alchemy subscription connection unavailable")?;
        let method = if network == Network::SolanaDevnet {
            "slotSubscribe"
        } else {
            "eth_subscribe"
        };
        let params = if network == Network::SolanaDevnet {
            json!([])
        } else {
            json!(["newHeads"])
        };
        stream
            .send(Message::Text(
                json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})
                    .to_string()
                    .into(),
            ))
            .await
            .map_err(|_| "subscription request unavailable")?;
        let mut subscription = None;
        let mut observed = None;
        let mut delivered = 0usize;
        let receive = async {
            for _ in 0..12 {
                let message = stream
                    .next()
                    .await
                    .ok_or("subscription ended")?
                    .map_err(|_| "subscription read unavailable")?;
                if let Message::Text(text) = message {
                    delivered += text.len();
                    if text.len() > 262144 || delivered > 524288 {
                        return Err("subscription evidence exceeds bound");
                    }
                    let value: Value =
                        serde_json::from_str(&text).map_err(|_| "invalid subscription message")?;
                    if value.get("error").is_some() {
                        return Err("provider rejected subscription");
                    }
                    if value.get("id").and_then(Value::as_u64) == Some(1) {
                        subscription = value.get("result").cloned();
                    }
                    if value.get("method").and_then(Value::as_str)
                        == Some(if network == Network::SolanaDevnet {
                            "slotNotification"
                        } else {
                            "eth_subscription"
                        })
                    {
                        if value.pointer("/params/subscription") != subscription.as_ref() {
                            return Err("subscription identity mismatch");
                        }
                        observed = Some(digest(text.as_bytes()));
                        break;
                    }
                }
            }
            Ok(())
        };
        let received = tokio::time::timeout(Duration::from_secs(25), receive).await;
        if let Some(id) = subscription.clone() {
            let method = if network == Network::SolanaDevnet {
                "slotUnsubscribe"
            } else {
                "eth_unsubscribe"
            };
            let _ = stream
                .send(Message::Text(
                    json!({"jsonrpc":"2.0","id":2,"method":method,"params":[id]})
                        .to_string()
                        .into(),
                ))
                .await;
        }
        let _ = stream.close(None).await;
        match received {
            Ok(value) => value?,
            Err(_) => return Err("no subscription observation within bounded test window"),
        }
        if subscription.is_none() || observed.is_none() {
            return Err("subscription acknowledgement or observation missing");
        }
        Ok(
            json!({"network":network,"subscribed":true,"notification_received":true,"notification_sha256":observed,"bytes_received":delivered,"subscription_closed":true}),
        )
    }
    pub async fn probe(&self) -> Result<Value> {
        let mut records = Vec::new();
        for network in [Network::SolanaDevnet, Network::BaseSepolia] {
            let identity = self.verify_network(network).await?;
            let height = self
                .read(
                    network,
                    if network == Network::SolanaDevnet {
                        "getSlot"
                    } else {
                        "eth_blockNumber"
                    },
                    if network == Network::SolanaDevnet {
                        json!([{"commitment":"finalized"}])
                    } else {
                        json!([])
                    },
                )
                .await?;
            records.push(json!({"identity":identity,"finalized_or_head_position":height,"source":"genuine_alchemy_testnet_rpc","independent_finality_certified":false}));
        }
        Ok(json!({"provider":"alchemy","checks":records,"production_approved":false}))
    }
    pub async fn observe_test_tokens(&self, network: Network) -> Result<Value> {
        self.verify_network(network).await?;
        match network {
            Network::SolanaDevnet => {
                const MINT: &str = "4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU";
                let supply = self
                    .read(
                        network,
                        "getTokenSupply",
                        json!([MINT,{"commitment":"finalized"}]),
                    )
                    .await?;
                if supply.pointer("/value/decimals").and_then(Value::as_u64) != Some(6)
                    || supply
                        .pointer("/value/amount")
                        .and_then(Value::as_str)
                        .is_none()
                {
                    return Err("Devnet USDC token precision or exact supply invalid");
                }
                let signatures = self
                    .read(
                        network,
                        "getSignaturesForAddress",
                        json!([MINT,{"limit":1,"commitment":"finalized"}]),
                    )
                    .await?;
                let mut transaction =
                    json!({"retrieved":false,"reason":"no finalized mint transaction returned"});
                if let Some(signature) = signatures
                    .as_array()
                    .and_then(|v| v.first())
                    .and_then(|v| v.get("signature"))
                    .and_then(Value::as_str)
                {
                    let status = self
                        .read(
                            network,
                            "getSignatureStatuses",
                            json!([[signature],{"searchTransactionHistory":true}]),
                        )
                        .await?;
                    let data=self.read(network,"getTransaction",json!([signature,{"encoding":"jsonParsed","commitment":"finalized","maxSupportedTransactionVersion":0}])).await?;
                    transaction = json!({"retrieved":!data.is_null(),"signature":signature,"slot":data.get("slot"),"reported_confirmation_status":status.pointer("/value/0/confirmationStatus"),"execution_error":data.pointer("/meta/err"),"response_sha256":digest(data.to_string().as_bytes()),"source":"public_testnet_mint_activity_not_an_azums_customer_payment"});
                }
                Ok(
                    json!({"network":network,"asset":"USDC","mint":MINT,"decimals":6,"total_supply_raw":supply.pointer("/value/amount"),"commitment":"finalized","transaction":transaction,"usdt_testnet_configured":false,"customer_balances_inferred":false}),
                )
            }
            Network::BaseSepolia => {
                const CONTRACT: &str = "0x036CbD53842c5426634e7929541eC2318f3dCF7e";
                let decimals = self
                    .read(
                        network,
                        "eth_call",
                        json!([{"to":CONTRACT,"data":"0x313ce567"},"finalized"]),
                    )
                    .await?;
                let raw = decimals.as_str().ok_or("token decimals unavailable")?;
                if u64::from_str_radix(raw.trim_start_matches("0x"), 16)
                    .map_err(|_| "token decimals invalid")?
                    != 6
                {
                    return Err("Base test USDC precision mismatch");
                }
                let block = self
                    .read(network, "eth_getBlockByNumber", json!(["finalized", false]))
                    .await?;
                let mut transaction =
                    json!({"retrieved":false,"reason":"no transaction in sampled finalized block"});
                if let Some(id) = block
                    .get("transactions")
                    .and_then(Value::as_array)
                    .and_then(|v| v.first())
                    .and_then(Value::as_str)
                {
                    let data = self
                        .read(network, "eth_getTransactionByHash", json!([id]))
                        .await?;
                    let receipt = self
                        .read(network, "eth_getTransactionReceipt", json!([id]))
                        .await?;
                    if receipt.get("blockHash") != block.get("hash")
                        || receipt.get("blockNumber") != block.get("number")
                    {
                        return Err("finalized transaction receipt and block disagree");
                    }
                    transaction = json!({"retrieved":!data.is_null()&&!receipt.is_null(),"transaction_hash":id,"block_number":receipt.get("blockNumber"),"block_hash":receipt.get("blockHash"),"execution_status":receipt.get("status"),"response_sha256":digest(receipt.to_string().as_bytes()),"source":"public_testnet_block_activity_not_an_azums_customer_payment"});
                }
                Ok(
                    json!({"network":network,"asset":"USDC","contract":CONTRACT,"decimals":6,"finality_tag":"finalized","finalized_block_number":block.get("number"),"transaction":transaction,"independent_finality_certified":false,"customer_balances_inferred":false}),
                )
            }
        }
    }
}
