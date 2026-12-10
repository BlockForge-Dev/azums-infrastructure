//! Explicit opt-in local test transport. Never an automatic provider fallback.
//! The normal production feature set does not compile this module.
use crate::{Network, Result, bounded_json};
use serde_json::Value;
use std::{net::SocketAddr, time::Duration};
pub mod screening;

#[derive(Clone)]
pub struct LocalEndpoint {
    address: SocketAddr,
    token: String,
    http: reqwest::Client,
}
impl LocalEndpoint {
    /// Explicit test-provider call. No external screening vendor is implied.
    pub async fn screen(&self, request: Value) -> Result<Value> {
        self.request("/screen", None, request).await
    }
    pub fn new(address: SocketAddr, token: String) -> Result<Self> {
        if !address.ip().is_loopback()
            || !address.is_ipv4()
            || address.port() < 1024
            || token.len() != 64
            || !token.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("explicit loopback-only isolated test endpoint required");
        }
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(3))
            .build()
            .map_err(|_| "isolated test HTTP client unavailable")?;
        Ok(Self {
            address,
            token,
            http,
        })
    }
    pub(crate) fn client(&self) -> reqwest::Client {
        self.http.clone()
    }
    pub(crate) async fn request(
        &self,
        path: &str,
        network: Option<Network>,
        body: Value,
    ) -> Result<Value> {
        if !matches!(path, "/rpc" | "/screen" | "/turnkey") {
            return Err("isolated test path denied");
        }
        let mut request = self
            .http
            .post(format!("http://{}{path}", self.address))
            .header("X-Azums-Isolated-Lab", &self.token)
            .json(&body);
        if let Some(network) = network {
            request = request.header("X-Azums-Test-Network", network.name());
        }
        let response = request
            .send()
            .await
            .map_err(|_| "isolated provider result unavailable")?;
        bounded_json(response).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_provider_configuration_cannot_target_remote_networks_or_privileged_ports() {
        for address in [
            "192.0.2.1:4000",
            "0.0.0.0:4000",
            "127.0.0.1:443",
            "[::1]:4000",
        ] {
            let address = address
                .parse()
                .unwrap_or_else(|_| panic!("isolated endpoint vector"));
            assert!(LocalEndpoint::new(address, "11".repeat(32)).is_err());
        }
        assert!(
            LocalEndpoint::new(
                "127.0.0.1:4000"
                    .parse()
                    .unwrap_or_else(|_| panic!("isolated endpoint")),
                "11".repeat(32)
            )
            .is_ok()
        );
    }
}
