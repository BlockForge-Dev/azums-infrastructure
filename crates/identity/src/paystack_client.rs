//! Fixed-origin TLS Paystack transport; secrets are never Debug or browser data.
use super::paystack_model::{Catalog, Plan, VerifiedPayment};
use azums_platform::Config;
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

pub(super) enum Initialization {
    Ready(String),
    Rejected,
    Unknown,
}

pub(super) struct Paystack {
    http: Client,
    secret: String,
    signing_secret: Option<String>,
    pub catalog: Catalog,
    pub catalog_document: String,
    pub catalog_sha256: String,
    pub staging_webhook: Option<String>,
}

impl Paystack {
    pub fn load(config: &Config) -> Result<Option<Self>, &'static str> {
        if !config.real_service() {
            return Ok(None);
        }
        match std::env::var("AZUMS_PAYSTACK_ENABLED").as_deref() {
            Err(_) | Ok("false") => return Ok(None),
            Ok("true") => {}
            _ => return Err("invalid Paystack activation setting"),
        }
        let path = std::env::var("AZUMS_PAYSTACK_SECRET_KEY_FILE")
            .map_err(|_| "Paystack live credential file required")?;
        let secret = std::fs::read_to_string(path)
            .map_err(|_| "Paystack credential unavailable")?
            .trim_end_matches(['\r', '\n'])
            .to_owned();
        if !secret.starts_with("sk_live_")
            || !(40..=128).contains(&secret.len())
            || !secret
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err("a genuine Paystack live key is required; test keys are disabled");
        }
        let path = std::env::var("AZUMS_PLAN_CATALOG_FILE")
            .map_err(|_| "approved commercial catalogue required")?;
        let raw = std::fs::read(path).map_err(|_| "commercial catalogue unavailable")?;
        if raw.len() > 65536 {
            return Err("commercial catalogue exceeds bound");
        }
        let catalog: Catalog =
            serde_json::from_slice(&raw).map_err(|_| "invalid commercial catalogue")?;
        catalog.validate()?;
        let catalog_document =
            serde_json::to_string(&catalog).map_err(|_| "commercial catalogue encoding failed")?;
        let catalog_sha256 = super::crypto::hash(&catalog_document);
        let signing_secret = if let Ok(path) = std::env::var("AZUMS_PAYSTACK_WEBHOOK_SECRET_FILE") {
            let value = std::fs::read_to_string(path)
                .map_err(|_| "webhook signing secret unavailable")?
                .trim_end_matches(['\r', '\n'])
                .to_owned();
            if !value.starts_with("whsec_")
                || !(20..=256).contains(&value.len())
                || value
                    .bytes()
                    .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
            {
                return Err("invalid webhook signing secret");
            }
            Some(value)
        } else {
            None
        };
        let staging_webhook = std::env::var("AZUMS_PAYSTACK_STAGING_WEBHOOK_URL").ok();
        if let Some(value) = &staging_webhook
            && (config.environment != "production"
                || value != "https://staging.getazums.com/v1/billing/paystack/webhook")
        {
            return Err("only the fixed staging webhook can receive staging references");
        }
        let http = Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .user_agent("Azums-Commercial-Billing/0.2")
            .build()
            .map_err(|_| "Paystack transport unavailable")?;
        Ok(Some(Self {
            http,
            secret,
            signing_secret,
            catalog,
            catalog_document,
            catalog_sha256,
            staging_webhook,
        }))
    }

    async fn bounded_json(mut response: reqwest::Response) -> Result<Value, &'static str> {
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "provider response unavailable")?
        {
            if bytes.len() + chunk.len() > 262144 {
                return Err("provider response exceeds bound");
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| "invalid provider response")
    }

    pub async fn initialize(
        &self,
        email: &str,
        plan: &Plan,
        reference: &str,
        metadata: Value,
        origin: &str,
    ) -> Initialization {
        let request = json!({"email":email,"amount":plan.amount_minor,"currency":plan.currency,"reference":reference,
            "callback_url":format!("{origin}/app/billing"),"metadata":metadata});
        let response = match self
            .http
            .post("https://api.paystack.co/transaction/initialize")
            .bearer_auth(&self.secret)
            .json(&request)
            .send()
            .await
        {
            Ok(response) => response,
            Err(_) => return Initialization::Unknown,
        };
        if matches!(
            response.status(),
            StatusCode::BAD_REQUEST
                | StatusCode::UNAUTHORIZED
                | StatusCode::FORBIDDEN
                | StatusCode::UNPROCESSABLE_ENTITY
        ) {
            return Initialization::Rejected;
        }
        if !response.status().is_success() {
            return Initialization::Unknown;
        }
        let Ok(value) = Self::bounded_json(response).await else {
            return Initialization::Unknown;
        };
        if value.get("status").and_then(Value::as_bool) != Some(true)
            || value.pointer("/data/reference").and_then(Value::as_str) != Some(reference)
        {
            return Initialization::Unknown;
        }
        let Some(candidate) = value
            .pointer("/data/authorization_url")
            .and_then(Value::as_str)
        else {
            return Initialization::Unknown;
        };
        let Ok(url) = reqwest::Url::parse(candidate) else {
            return Initialization::Unknown;
        };
        if url.scheme() != "https"
            || url.host_str() != Some("checkout.paystack.com")
            || url.port().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || url.path() == "/"
            || candidate.len() > 2048
        {
            return Initialization::Unknown;
        }
        Initialization::Ready(url.to_string())
    }

    pub async fn verify(&self, reference: &str) -> Result<(VerifiedPayment, String), &'static str> {
        if reference.len() > 128
            || !reference
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-=".contains(&b))
        {
            return Err("invalid original provider reference");
        }
        let response = self
            .http
            .get(format!(
                "https://api.paystack.co/transaction/verify/{reference}"
            ))
            .bearer_auth(&self.secret)
            .send()
            .await
            .map_err(|_| "provider verification unavailable")?;
        if !response.status().is_success() {
            return Err("provider verification unavailable");
        }
        let value = Self::bounded_json(response).await?;
        let receipt = super::paystack_model::verified_payment(&value)?;
        // Store a commitment to authenticated provider evidence, not card details,
        // reusable authorization codes or the raw provider response.
        let digest = super::crypto::hash(
            &serde_json::to_string(&value).map_err(|_| "provider evidence encoding failed")?,
        );
        Ok((receipt, digest))
    }

    pub fn webhook_valid(
        &self,
        raw: &[u8],
        modern: Option<&str>,
        legacy: Option<&str>,
        now: u64,
    ) -> bool {
        super::paystack_model::webhook_valid(
            raw,
            modern,
            legacy,
            self.signing_secret.as_deref(),
            &self.secret,
            now,
        )
    }

    pub async fn forward_staging(
        &self,
        raw: Vec<u8>,
        modern: Option<&str>,
        legacy: Option<&str>,
    ) -> Result<(), &'static str> {
        let target = self
            .staging_webhook
            .as_ref()
            .ok_or("staging webhook routing is not configured")?;
        let mut request = self
            .http
            .post(target)
            .header("content-type", "application/json")
            .body(raw);
        if let Some(value) = modern {
            request = request.header("Paystack-Signature", value);
        }
        if let Some(value) = legacy {
            request = request.header("x-paystack-signature", value);
        }
        let response = request
            .send()
            .await
            .map_err(|_| "staging webhook delivery unavailable")?;
        if response.status() != StatusCode::OK {
            return Err("staging webhook was not durably accepted");
        }
        Ok(())
    }
}
