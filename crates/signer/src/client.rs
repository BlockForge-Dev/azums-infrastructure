use crate::*;
use reqwest::{Client, Url, redirect::Policy};
use std::{env, time::Duration};
pub struct Adapter {
    client: Client,
    origin: Url,
    token: String,
    pub environment: String,
    pub public_key: String,
}
pub fn origin(value: &str) -> Result<Url, &'static str> {
    let u = Url::parse(value).map_err(|_| "invalid fixture signer origin")?;
    if u.scheme() != "http"
        || !matches!(
            u.host_str(),
            Some("127.0.0.1" | "localhost" | "signer-fixture")
        )
        || !u.username().is_empty()
        || u.password().is_some()
        || u.path() != "/"
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err("fixture signer must be a pinned local HTTP origin");
    }
    Ok(u)
}
impl Adapter {
    pub async fn issue_outcome_receipt(
        &self,
        material: &crate::evidence::Material,
        trusted_key: &str,
    ) -> Result<crate::evidence::Signed, &'static str> {
        material.validate(&self.environment)?;
        let result: crate::evidence::Signed = self
            .response(
                self.client
                    .post(format!("{}v1/outcome-receipts", self.origin))
                    .json(material),
            )
            .await?;
        result.verify(&material.statement, trusted_key, &self.environment)?;
        Ok(result)
    }
    pub async fn lookup_outcome_receipt(
        &self,
        statement: &crate::evidence::Statement,
        trusted_key: &str,
    ) -> Result<crate::evidence::Signed, &'static str> {
        let result: crate::evidence::Signed = self
            .response(self.client.get(format!(
                "{}v1/outcome-receipts/{}",
                self.origin, statement.receipt_id
            )))
            .await?;
        result.verify(statement, trusted_key, &self.environment)?;
        Ok(result)
    }
    pub async fn attest_cctp(
        &self,
        source: &crate::payout::Signed,
    ) -> Result<crate::cctp::Attestation, &'static str> {
        let result: crate::cctp::Attestation = self
            .response(
                self.client
                    .post(format!("{}v1/cctp/attest", self.origin))
                    .json(&serde_json::json!({"source_payout_id":source.proof.template.payout_id})),
            )
            .await?;
        result.verify(source, &self.public_key)?;
        Ok(result)
    }
    pub async fn sign_payout(
        &self,
        proof: crate::payout::Proof,
    ) -> Result<crate::payout::Signed, &'static str> {
        proof.verify(&self.environment, now())?;
        let expected = proof.template.clone();
        let signed: crate::payout::Signed = self
            .response(
                self.client
                    .post(format!("{}v1/payouts/sign", self.origin))
                    .json(&proof),
            )
            .await?;
        signed.verify(&expected, &self.public_key, &self.environment, now())?;
        Ok(signed)
    }
    pub async fn provision_wallet(
        &self,
        request: &crate::wallet::Provision,
    ) -> Result<crate::wallet::WalletReceipt, &'static str> {
        request.validate(&self.environment)?;
        let receipt: crate::wallet::WalletReceipt = self
            .response(
                self.client
                    .post(format!("{}v1/wallets/provision", self.origin))
                    .json(request),
            )
            .await?;
        receipt.verify(request, &self.public_key, &self.environment)?;
        Ok(receipt)
    }
    pub async fn lookup_wallet(
        &self,
        expected: &crate::wallet::Provision,
    ) -> Result<crate::wallet::WalletReceipt, &'static str> {
        let receipt: crate::wallet::WalletReceipt = self
            .response(
                self.client
                    .get(format!("{}v1/wallets/{}", self.origin, expected.wallet_id)),
            )
            .await?;
        receipt.verify(expected, &self.public_key, &self.environment)?;
        Ok(receipt)
    }
    pub fn load(environment: &str) -> Result<Self, &'static str> {
        if !matches!(environment, "local" | "sandbox")
            || env::var("AZUMS_SIGNER_FIXTURE_ENABLED").as_deref() != Ok("true")
        {
            return Err("signer fixture explicitly disabled outside development");
        }
        let read = |name: &str| -> Result<String, &'static str> {
            let path = env::var(name).map_err(|_| "signer configuration file required")?;
            let raw =
                std::fs::read_to_string(path).map_err(|_| "signer configuration unavailable")?;
            Ok(raw.trim().into())
        };
        let token = read("AZUMS_SIGNER_TRANSPORT_TOKEN_FILE")?;
        decode(&token, 32)?;
        let public_key = read("AZUMS_SIGNER_PUBLIC_KEY_FILE")?;
        decode(&public_key, 32)?;
        let origin = origin(
            &env::var("AZUMS_SIGNER_URL").unwrap_or_else(|_| "http://127.0.0.1:18082/".into()),
        )?;
        let client = Client::builder()
            .timeout(Duration::from_secs(3))
            .connect_timeout(Duration::from_secs(1))
            .redirect(Policy::none())
            .no_proxy()
            .build()
            .map_err(|_| "signer transport unavailable")?;
        Ok(Self {
            client,
            origin,
            token,
            public_key,
            environment: environment.into(),
        })
    }
    async fn response<T: serde::de::DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<T, &'static str> {
        let mut r = request
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|_| "unknown_external_outcome")?;
        if !r.status().is_success() {
            return Err(if r.status().is_server_error() {
                "unknown_external_outcome"
            } else {
                "signer_rejected"
            });
        }
        let mut raw = vec![];
        while let Some(c) = r.chunk().await.map_err(|_| "unknown_external_outcome")? {
            if raw.len() + c.len() > 16384 {
                return Err("invalid_signer_response");
            }
            raw.extend_from_slice(&c);
        }
        serde_json::from_slice(&raw).map_err(|_| "invalid_signer_response")
    }
    pub async fn capabilities(&self, profile: &str) -> Result<SignedCapabilities, &'static str> {
        if !PROFILES.contains(&profile) {
            return Err("unknown signer profile");
        }
        let result: SignedCapabilities = self
            .response(
                self.client
                    .get(format!("{}v1/capabilities/{profile}", self.origin)),
            )
            .await?;
        result.verify(&self.public_key, &self.environment, profile, now())?;
        Ok(result)
    }
    pub async fn execute(&self, proof: CustomerProof) -> Result<Receipt, &'static str> {
        proof.verify(&self.environment, now())?;
        let expected = proof.approval.clone();
        let receipt: Receipt = self
            .response(
                self.client
                    .post(format!("{}v1/execute", self.origin))
                    .json(&proof),
            )
            .await?;
        receipt.verify(&expected, &self.public_key, &self.environment, now())?;
        Ok(receipt)
    }
    pub async fn lookup(&self, id: Uuid) -> Result<Receipt, &'static str> {
        let receipt: Receipt = self
            .response(
                self.client
                    .get(format!("{}v1/operations/{id}", self.origin)),
            )
            .await?;
        if receipt.proof.approval.operation_id != id {
            return Err("operation lookup returned a different identity");
        }
        // Historical verification does not renew the authorization TTL. API ingestion
        // still checks its current clock and binding revision before accepting evidence.
        receipt.verify(
            &receipt.proof.approval,
            &self.public_key,
            &self.environment,
            now().min(receipt.proof.approval.expires_at.saturating_sub(1)),
        )?;
        Ok(receipt)
    }
}
