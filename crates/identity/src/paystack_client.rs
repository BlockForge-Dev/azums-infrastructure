//! Fixed-origin TLS Paystack transport; secrets are never Debug or browser data.
use super::paystack_model::{Catalog, Plan, VerifiedPayment};
use azums_platform::Config;
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Clone, Copy)]
struct Acceptance {
    org: uuid::Uuid,
    expires: u64,
}
fn acceptance(
    org: Option<&str>,
    expires: Option<&str>,
) -> Result<Option<Acceptance>, &'static str> {
    let org = org.filter(|v| !v.is_empty());
    let expires = expires.filter(|v| !v.is_empty());
    match (org, expires) {
        (None, None) => Ok(None),
        (Some(org), Some(expires)) => {
            let org =
                uuid::Uuid::parse_str(org).map_err(|_| "invalid test acceptance workspace")?;
            let expires = expires
                .parse::<u64>()
                .map_err(|_| "invalid test acceptance deadline")?;
            if org.is_nil() || expires == 0 {
                return Err("explicit test workspace and deadline required");
            }
            Ok(Some(Acceptance { org, expires }))
        }
        _ => Err("test acceptance workspace and deadline must be configured together"),
    }
}
fn acceptance_config() -> Result<Option<Acceptance>, &'static str> {
    acceptance(
        std::env::var("AZUMS_PAYSTACK_TEST_ACCEPTANCE_ORGANIZATION_ID")
            .ok()
            .as_deref(),
        std::env::var("AZUMS_PAYSTACK_TEST_ACCEPTANCE_EXPIRES_EPOCH")
            .ok()
            .as_deref(),
    )
}
fn admitted(
    environment: &str,
    globally_ready: bool,
    cohort: Option<Acceptance>,
    org: uuid::Uuid,
    now: u64,
) -> bool {
    environment == "staging"
        && if let Some(cohort) = cohort {
            cohort.org == org && now < cohort.expires
        } else {
            globally_ready
        }
}
pub(super) fn purchase_allowed(config: &Config, org: uuid::Uuid) -> bool {
    acceptance_config().is_ok_and(|cohort| {
        admitted(
            &config.environment,
            std::env::var("AZUMS_PAYSTACK_RECURRING_READY").as_deref() == Ok("true"),
            cohort,
            org,
            super::now(),
        )
    })
}
pub(super) fn acceptance_restricted() -> bool {
    // A malformed configuration must never advertise generally available purchases.
    !matches!(acceptance_config(), Ok(None))
}
pub(super) fn acceptance_open() -> bool {
    acceptance_config()
        .ok()
        .flatten()
        .is_some_and(|a| super::now() < a.expires)
}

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
    pub mode: &'static str,
    pub transport_only: bool,
}

impl Paystack {
    pub(super) fn test_operator(path: &std::path::Path) -> Result<Self, &'static str> {
        let raw = std::fs::read(path).map_err(|_| "private test Paystack settings unavailable")?;
        if raw.len() > 8192 {
            return Err("test settings exceed bound");
        }
        let settings: Value =
            serde_json::from_slice(&raw).map_err(|_| "invalid test Paystack settings")?;
        let secret = settings
            .get("secret_key")
            .and_then(Value::as_str)
            .ok_or("test credential missing")?
            .to_owned();
        if settings.get("mode").and_then(Value::as_str) != Some("test")
            || !secret.starts_with("sk_test_")
            || !(32..=128).contains(&secret.len())
            || !secret
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err("only Paystack test credentials are permitted");
        }
        let catalog = Catalog {
            version: super::pricing::catalog()?.version,
            approved: false,
            plans: vec![],
            settlement_reference: None,
        };
        let signing_secret = match settings.get("webhook_signing_secret") {
            None | Some(Value::Null) => None,
            Some(Value::String(value))
                if value.starts_with("whsec_")
                    && (20..=256).contains(&value.len())
                    && !value
                        .bytes()
                        .any(|b| b.is_ascii_whitespace() || b.is_ascii_control()) =>
            {
                Some(value.clone())
            }
            _ => return Err("invalid private test webhook signing secret"),
        };
        let http = Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .user_agent("Azums-Staging-Integration/0.3")
            .build()
            .map_err(|_| "test transport unavailable")?;
        Ok(Self {
            http,
            secret,
            signing_secret,
            catalog,
            catalog_document: String::new(),
            catalog_sha256: String::new(),
            staging_webhook: None,
            mode: "test",
            transport_only: true,
        })
    }
    pub(super) async fn operator_get(&self, path: &str) -> Result<Value, &'static str> {
        if self.mode != "test"
            || !matches!(
                path,
                "/plan?perPage=50"
                    | "/transaction?perPage=1"
                    | "/integration/payment_session_timeout"
            )
        {
            return Err("test operator read not allowed");
        }
        let response = self
            .http
            .get(format!("https://api.paystack.co{path}"))
            .bearer_auth(&self.secret)
            .send()
            .await
            .map_err(|_| "test provider read unavailable")?;
        if !response.status().is_success() {
            return Err("Paystack test credential request rejected");
        }
        Self::bounded_json(response).await
    }
    pub(super) async fn create_test_plan(
        &self,
        name: &str,
        amount_minor: &str,
        interval: &str,
    ) -> Result<Value, &'static str> {
        self.create_test_plan_currency(name, amount_minor, interval, "USD")
            .await
    }
    pub(super) async fn create_test_plan_currency(
        &self,
        name: &str,
        amount_minor: &str,
        interval: &str,
        currency: &str,
    ) -> Result<Value, &'static str> {
        if self.mode != "test"
            || !matches!(interval, "monthly" | "annually")
            || super::paystack_model::amount(amount_minor).is_none()
            || !matches!(currency, "USD" | "NGN" | "GHS" | "ZAR" | "KES" | "XOF")
            || (currency == "XOF"
                && super::paystack_model::amount(amount_minor).is_none_or(|v| v % 100 != 0))
        {
            return Err("explicit test plan with exact price required");
        }
        let response=self.http.post("https://api.paystack.co/plan").bearer_auth(&self.secret).json(&json!({"name":name,"amount":amount_minor,"currency":currency,"interval":interval,"send_invoices":true,"send_sms":false})).send().await.map_err(|_|"test plan creation outcome unknown; do not repeat")?;
        Self::bounded_json(response).await
    }
    pub fn load(config: &Config) -> Result<Option<Self>, &'static str> {
        if !config.real_service() {
            return Ok(None);
        }
        match std::env::var("AZUMS_PAYSTACK_ENABLED").as_deref() {
            Err(_) | Ok("false") => return Ok(None),
            Ok("true") => {}
            _ => return Err("invalid Paystack activation setting"),
        }
        if config.environment != "staging" {
            return Err(
                "production Paystack purchases require outstanding founder cost provider and regulatory approvals",
            );
        }
        if std::env::var("AZUMS_PAYSTACK_TEST_TRANSPORT_ONLY").as_deref() == Ok("true") {
            let path = std::env::var("AZUMS_PAYSTACK_TEST_SETTINGS_FILE")
                .map_err(|_| "private staging test settings required")?;
            // Only signature authentication and ignored ping/unknown-reference
            // handling. Empty catalog, no initialization or paid entitlements.
            return Self::test_operator(std::path::Path::new(&path)).map(Some);
        }
        let cohort = acceptance_config()?;
        if std::env::var("AZUMS_PAYSTACK_RECURRING_READY").as_deref() != Ok("true")
            && cohort.is_none()
        {
            return Err(
                "recurring subscription reconciliation has not passed its staging acceptance gates",
            );
        }
        let path = std::env::var("AZUMS_PAYSTACK_SECRET_KEY_FILE")
            .map_err(|_| "Paystack staging test credential file required")?;
        let secret = std::fs::read_to_string(path)
            .map_err(|_| "Paystack credential unavailable")?
            .trim_end_matches(['\r', '\n'])
            .to_owned();
        if !secret.starts_with("sk_test_")
            || !(40..=128).contains(&secret.len())
            || !secret
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err("only a genuine Paystack test key is permitted for staging");
        }
        let path = std::env::var("AZUMS_PLAN_CATALOG_FILE")
            .map_err(|_| "proposed USD test catalogue required")?;
        let raw = std::fs::read(path).map_err(|_| "commercial catalogue unavailable")?;
        if raw.len() > 65536 {
            return Err("commercial catalogue exceeds bound");
        }
        let catalog: Catalog =
            serde_json::from_slice(&raw).map_err(|_| "invalid commercial catalogue")?;
        catalog.validate_for(true)?;
        let proposal = super::pricing::catalog()?;
        if catalog.version != proposal.version || catalog.approved || catalog.plans.len() != 6 {
            return Err("staging must use the exact founder-proposed unapproved USD catalog");
        }
        for plan in &catalog.plans {
            let (base, interval) = plan
                .id
                .rsplit_once('_')
                .ok_or("versioned test plan identity required")?;
            let proposed = proposal
                .plans
                .iter()
                .find(|p| p.id == base && matches!(base, "launch" | "growth" | "scale"))
                .ok_or("test plan not in founder proposal")?;
            let amount = match interval {
                "monthly" => &proposed.monthly_minor,
                "annually" => &proposed.annual_minor,
                _ => return Err("unsupported test billing interval"),
            };
            let usd = amount
                .as_deref()
                .ok_or("proposal amount missing")?
                .parse::<u64>()
                .map_err(|_| "invalid proposal amount")?;
            let expected = match &catalog.settlement_reference {
                None if plan.currency == "USD" => usd,
                Some(reference)
                    if reference.currency == plan.currency && reference.source_epoch > 0 =>
                {
                    let rate = azums_providers::fx::Rate {
                        numerator: reference
                            .rate_numerator
                            .parse()
                            .map_err(|_| "invalid reference numerator")?,
                        denominator: reference
                            .rate_denominator
                            .parse()
                            .map_err(|_| "invalid reference denominator")?,
                    };
                    rate.paystack_amount(usd, &plan.currency)?
                }
                _ => return Err("explicit settlement reference required"),
            };
            if plan.amount_minor != expected.to_string()
                || plan.interval != interval
                || plan.renewal != "automatic"
            {
                return Err("test plan differs from the exact proposed USD tariff");
            }
        }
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
            mode: "test",
            transport_only: false,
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

    pub(super) async fn resource(&self, kind: &str, code: &str) -> Result<Value, &'static str> {
        if self.transport_only
            || self.mode != "test"
            || !matches!(kind, "plan" | "subscription" | "transaction")
            || !super::paystack_model::identifier(code, 128)
        {
            return Err("fixed test provider resource required");
        }
        let response = self
            .http
            .get(format!("https://api.paystack.co/{kind}/{code}"))
            .bearer_auth(&self.secret)
            .send()
            .await
            .map_err(|_| "provider resource unavailable")?;
        if !response.status().is_success() {
            return Err("provider resource unavailable");
        }
        let value = Self::bounded_json(response).await?;
        if value.get("status").and_then(Value::as_bool) != Some(true) {
            return Err("provider resource rejected");
        }
        value
            .get("data")
            .cloned()
            .ok_or("provider resource missing")
    }
    pub(super) async fn create_fixed_subscription(
        &self,
        customer: &str,
        authorization: &str,
        plan: &str,
        start: &str,
    ) -> Result<String, Initialization> {
        if self.transport_only
            || self.mode != "test"
            || !customer.starts_with("CUS_")
            || !authorization.starts_with("AUTH_")
            || !plan.starts_with("PLN_")
            || ![customer, authorization, plan]
                .iter()
                .all(|v| super::paystack_model::identifier(v, 128))
            || !super::subscription_model::timestamp(start)
        {
            return Err(Initialization::Rejected);
        }
        let response=self.http.post("https://api.paystack.co/subscription").bearer_auth(&self.secret).json(&json!({"customer":customer,"authorization":authorization,"plan":plan,"start_date":start})).send().await.map_err(|_|Initialization::Unknown)?;
        if matches!(
            response.status(),
            StatusCode::BAD_REQUEST
                | StatusCode::UNAUTHORIZED
                | StatusCode::FORBIDDEN
                | StatusCode::UNPROCESSABLE_ENTITY
        ) {
            return Err(Initialization::Rejected);
        }
        if !response.status().is_success() {
            return Err(Initialization::Unknown);
        }
        let value = Self::bounded_json(response)
            .await
            .map_err(|_| Initialization::Unknown)?;
        if value.get("status").and_then(Value::as_bool) != Some(true) {
            return Err(Initialization::Unknown);
        }
        value
            .pointer("/data/subscription_code")
            .and_then(Value::as_str)
            .filter(|s| s.starts_with("SUB_") && super::paystack_model::identifier(s, 128))
            .map(str::to_owned)
            .ok_or(Initialization::Unknown)
    }
    pub(super) async fn cancel_fixed_subscription(
        &self,
        code: &str,
        token: &str,
    ) -> Result<(), &'static str> {
        if self.transport_only
            || self.mode != "test"
            || !code.starts_with("SUB_")
            || !super::paystack_model::identifier(code, 128)
            || !super::paystack_model::identifier(token, 256)
        {
            return Err("fixed subscription identity required");
        }
        let response = self
            .http
            .post("https://api.paystack.co/subscription/disable")
            .bearer_auth(&self.secret)
            .json(&json!({"code":code,"token":token}))
            .send()
            .await
            .map_err(|_| "cancellation outcome unknown")?;
        if !response.status().is_success() {
            return Err("cancellation not confirmed");
        }
        let value = Self::bounded_json(response).await?;
        if value.get("status").and_then(Value::as_bool) != Some(true) {
            return Err("cancellation not confirmed");
        }
        Ok(())
    }

    pub async fn initialize(
        &self,
        email: &str,
        plan: &Plan,
        reference: &str,
        metadata: Value,
        origin: &str,
    ) -> Initialization {
        if self.transport_only {
            return Initialization::Rejected;
        }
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
        if self.transport_only {
            return Err("webhook-only test transport cannot verify or activate financial access");
        }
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
        let receipt = super::paystack_model::verified_payment_for(&value, self.mode)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acceptance_is_tenant_bound_and_expiry_does_not_become_global_access() {
        let org = uuid::Uuid::from_u128(1);
        let other = uuid::Uuid::from_u128(2);
        let cohort = Some(Acceptance { org, expires: 100 });
        assert!(admitted("staging", false, cohort, org, 99));
        assert!(!admitted("staging", true, cohort, other, 99));
        assert!(!admitted("staging", true, cohort, org, 100));
        assert!(!admitted("production", true, cohort, org, 99));
        assert!(!admitted("staging", false, None, org, 99));
        assert!(admitted("staging", true, None, org, 99));
        assert!(acceptance(Some(&org.to_string()), Some("100")).is_ok());
        assert!(acceptance(Some(&org.to_string()), None).is_err());
        assert!(acceptance(None, Some("100")).is_err());
        assert!(acceptance(Some("bad"), Some("100")).is_err());
        assert!(acceptance(Some(&uuid::Uuid::nil().to_string()), Some("100")).is_err());
        assert!(acceptance(Some(&org.to_string()), Some("0")).is_err());
    }
    #[tokio::test]
    async fn webhook_only_transport_cannot_initialize_or_verify_a_purchase() {
        let http = Client::builder()
            .https_only(true)
            .resolve("api.paystack.co", ([127, 0, 0, 1], 9).into())
            .timeout(Duration::from_millis(10))
            .build()
            .unwrap_or_else(|_| panic!("isolated no-external-network client"));
        let p = Paystack {
            http,
            secret: String::new(),
            signing_secret: None,
            catalog: Catalog {
                version: "isolated".into(),
                approved: false,
                plans: vec![],
                settlement_reference: None,
            },
            catalog_document: String::new(),
            catalog_sha256: String::new(),
            staging_webhook: None,
            mode: "test",
            transport_only: true,
        };
        let plan = Plan {
            id: "launch_monthly".into(),
            name: "Isolated refusal test".into(),
            currency: "USD".into(),
            amount_minor: "9900".into(),
            interval: "monthly".into(),
            renewal: "automatic".into(),
            provider_plan_code: None,
            provisioned_wallet_limit: None,
            features: vec![],
        };
        assert!(matches!(
            p.initialize(
                "isolated@example.test",
                &plan,
                "azums-staging-original",
                json!({}),
                "https://staging.getazums.com"
            )
            .await,
            Initialization::Rejected
        ));
        assert!(matches!(
            p.verify("azums-staging-original").await,
            Err("webhook-only test transport cannot verify or activate financial access")
        ));
    }
}
