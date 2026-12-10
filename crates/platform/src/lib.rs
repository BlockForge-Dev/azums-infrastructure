use azums_domain::DiagnosticRequest;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::{env, net::SocketAddr, time::Duration};
use subtle::ConstantTimeEq;
use uuid::Uuid;
pub mod browser;
pub mod database;
pub mod runtime;
pub use database::connect_wallet_provisioner;

// Depend only on PostgreSQL/core, avoiding unused MySQL/SQLite packages in the lockfile.
pub mod db {
    pub use sqlx_core::{
        error::Error, from_row::FromRow, query::query, query_as::query_as,
        query_scalar::query_scalar, raw_sql::raw_sql, row::Row,
    };
    pub use sqlx_postgres::PgPool;
    pub mod postgres {
        pub use sqlx_postgres::{PgConnection, PgPoolOptions, PgRow};
    }
    pub mod migrate {
        pub use sqlx_core::migrate::*;
    }
}
use db as sqlx;

pub fn migrator() -> sqlx::migrate::Migrator {
    use sqlx::migrate::{Migration, MigrationType, Migrator};
    use std::borrow::Cow;
    // Exact SQLx version is pinned; these are the same embedded migration fields
    // used by its macro without importing unrelated database drivers.
    Migrator {
        migrations: Cow::Owned(vec![
            Migration::new(
                1,
                Cow::Borrowed("m06 foundation"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0001_m06_foundation.sql")),
                false,
            ),
            Migration::new(
                2,
                Cow::Borrowed("m07 identity"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0002_m07_identity.sql")),
                false,
            ),
            Migration::new(
                3,
                Cow::Borrowed("v2 m08 fixtures"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0003_v2_m08_fixtures.sql")),
                false,
            ),
            Migration::new(
                4,
                Cow::Borrowed("v2 m09 onboarding"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0004_v2_m09_onboarding.sql"
                )),
                false,
            ),
            Migration::new(
                5,
                Cow::Borrowed("v2 m10 registry"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0005_v2_m10_registry.sql")),
                false,
            ),
            Migration::new(
                6,
                Cow::Borrowed("v2 m11 signers"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0006_v2_m11_signers.sql")),
                false,
            ),
            Migration::new(
                7,
                Cow::Borrowed("v2 m12 wallets"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0007_v2_m12_wallets.sql")),
                false,
            ),
            Migration::new(
                8,
                Cow::Borrowed("v2 m13 destinations"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0008_v2_m13_destinations.sql"
                )),
                false,
            ),
            Migration::new(
                9,
                Cow::Borrowed("v2 m14 solana"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0009_v2_m14_solana.sql")),
                false,
            ),
            Migration::new(
                10,
                Cow::Borrowed("v2 m15 base"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0010_v2_m15_base.sql")),
                false,
            ),
            Migration::new(
                11,
                Cow::Borrowed("v2 m16 collections"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0011_v2_m16_collections.sql"
                )),
                false,
            ),
            Migration::new(
                12,
                Cow::Borrowed("v2 m17 checkout"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0012_v2_m17_checkout.sql")),
                false,
            ),
            Migration::new(
                13,
                Cow::Borrowed("v2 m18 payouts"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0013_v2_m18_payouts.sql")),
                false,
            ),
            Migration::new(
                14,
                Cow::Borrowed("v2 m19 batches"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0014_v2_m19_batches.sql")),
                false,
            ),
            Migration::new(
                15,
                Cow::Borrowed("v2 m20 financial authorization"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0015_v2_m20_financial_authorization.sql"
                )),
                false,
            ),
            Migration::new(
                16,
                Cow::Borrowed("v2 m21 solana sponsorship"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0016_v2_m21_solana_sponsorship.sql"
                )),
                false,
            ),
            Migration::new(
                17,
                Cow::Borrowed("v2 m22 base sponsorship"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0017_v2_m22_base_sponsorship.sql"
                )),
                false,
            ),
            Migration::new(
                18,
                Cow::Borrowed("v2 m23 treasury"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0018_v2_m23_treasury.sql")),
                false,
            ),
            Migration::new(
                19,
                Cow::Borrowed("v2 m24 risk"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0019_v2_m24_risk.sql")),
                false,
            ),
            Migration::new(
                20,
                Cow::Borrowed("v2 m25 cctp"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0020_v2_m25_cctp.sql")),
                false,
            ),
            Migration::new(
                21,
                Cow::Borrowed("v2 m26 outcomes"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0021_v2_m26_outcomes.sql")),
                false,
            ),
            Migration::new(
                22,
                Cow::Borrowed("v2 m27 evidence"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0022_v2_m27_evidence.sql")),
                false,
            ),
            Migration::new(
                23,
                Cow::Borrowed("v2 m28 recovery"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0023_v2_m28_recovery.sql")),
                false,
            ),
            Migration::new(
                24,
                Cow::Borrowed("v2 m29 billing"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0024_v2_m29_billing.sql")),
                false,
            ),
            Migration::new(
                25,
                Cow::Borrowed("v2 m30 developer support"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0025_v2_m30_developer_support.sql"
                )),
                false,
            ),
            Migration::new(
                26,
                Cow::Borrowed("hosted identity mail delivery"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0026_hosted_mail_delivery.sql"
                )),
                false,
            ),
            Migration::new(
                27,
                Cow::Borrowed("real deployment environments"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0027_real_deployment_environments.sql"
                )),
                false,
            ),
            Migration::new(
                28,
                Cow::Borrowed("commercial plan payments"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0028_commercial_plan_payments.sql"
                )),
                false,
            ),
            Migration::new(
                29,
                Cow::Borrowed("native customer wallets"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0029_native_customer_wallets.sql"
                )),
                false,
            ),
            Migration::new(
                30,
                Cow::Borrowed("billing currency quotes"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0030_billing_currency_quotes.sql"
                )),
                false,
            ),
            Migration::new(
                31,
                Cow::Borrowed("recurring subscription lifecycle"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0031_recurring_subscription_lifecycle.sql"
                )),
                false,
            ),
            Migration::new(
                32,
                Cow::Borrowed("staff access"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0032_staff_access.sql")),
                false,
            ),
            Migration::new(
                33,
                Cow::Borrowed("website beta requests"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0033_website_beta_requests.sql"
                )),
                false,
            ),
            Migration::new(
                34,
                Cow::Borrowed("website beta confirmations"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0034_website_beta_confirmations.sql"
                )),
                false,
            ),
            Migration::new(
                35,
                Cow::Borrowed("turnkey oneoff creation guard"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0035_turnkey_oneoff_creation_guard.sql"
                )),
                false,
            ),
            Migration::new(
                36,
                Cow::Borrowed("mfa setup notices"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0036_mfa_setup_notices.sql"
                )),
                false,
            ),
            Migration::new(
                37,
                Cow::Borrowed("staff platform reads"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0037_staff_platform_reads.sql"
                )),
                false,
            ),
            Migration::new(
                38,
                Cow::Borrowed("unaccepted subscription closure"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0038_unaccepted_subscription_closure.sql"
                )),
                false,
            ),
            Migration::new(
                39,
                Cow::Borrowed("manual wallet handoff"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0039_manual_wallet_handoff.sql"
                )),
                false,
            ),
            Migration::new(
                40,
                Cow::Borrowed("worker observability"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0040_worker_observability.sql"
                )),
                false,
            ),
            Migration::new(
                41,
                Cow::Borrowed("native observer scheduling"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0041_native_observer_scheduling.sql"
                )),
                false,
            ),
            Migration::new(
                42,
                Cow::Borrowed("native receiving and orders"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0042_native_receiving_and_orders.sql"
                )),
                false,
            ),
            Migration::new(
                43,
                Cow::Borrowed("native transfer admission"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0043_native_transfer_admission.sql"
                )),
                false,
            ),
            Migration::new(
                44,
                Cow::Borrowed("native webhooks"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0044_native_webhooks.sql")),
                false,
            ),
            Migration::new(
                45,
                Cow::Borrowed("native signing observations"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0045_native_signing_observations.sql"
                )),
                false,
            ),
            Migration::new(
                46,
                Cow::Borrowed("native wallet ownership"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0046_native_wallet_ownership.sql"
                )),
                false,
            ),
            Migration::new(
                47,
                Cow::Borrowed("native finalized failures"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0047_native_finalized_failures.sql"
                )),
                false,
            ),
            Migration::new(
                48,
                Cow::Borrowed("native usage invoices"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0048_native_usage_invoices.sql"
                )),
                false,
            ),
            Migration::new(
                49,
                Cow::Borrowed("native signed outcome receipts"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0049_native_outcome_receipts.sql"
                )),
                false,
            ),
            Migration::new(
                50,
                Cow::Borrowed("native automatic sweep proposals"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0050_native_sweep_policies.sql"
                )),
                false,
            ),
            Migration::new(
                51,
                Cow::Borrowed("native fee evidence"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0051_native_fee_evidence.sql"
                )),
                false,
            ),
            Migration::new(
                52,
                Cow::Borrowed("native Base fee consent"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0052_native_base_fee_consent.sql"
                )),
                false,
            ),
            Migration::new(
                53,
                Cow::Borrowed("native compliance review"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0053_native_compliance_review.sql"
                )),
                false,
            ),
            Migration::new(
                54,
                Cow::Borrowed("native Solana sponsorship"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0054_native_solana_sponsorship.sql"
                )),
                false,
            ),
            Migration::new(
                55,
                Cow::Borrowed("native cross chain reservations"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0055_native_cross_chain_reservations.sql"
                )),
                false,
            ),
            Migration::new(
                56,
                Cow::Borrowed("native CCTP source archives"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0056_native_cctp_source_archives.sql"
                )),
                false,
            ),
            Migration::new(
                57,
                Cow::Borrowed("native Base smart accounts"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0057_native_base_smart_accounts.sql"
                )),
                false,
            ),
            Migration::new(
                58,
                Cow::Borrowed("native cross-chain parent outcomes"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0058_native_cross_chain_outcomes.sql"
                )),
                false,
            ),
            Migration::new(
                59,
                Cow::Borrowed("native CCTP original signing recovery"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0059_native_cctp_signing_recovery.sql"
                )),
                false,
            ),
            Migration::new(
                60,
                Cow::Borrowed("native CCTP source and destination preparations"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0060_native_cctp_preparations.sql"
                )),
                false,
            ),
            Migration::new(
                61,
                Cow::Borrowed("native CCTP durable original attestation polling"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0061_native_cctp_attestations.sql"
                )),
                false,
            ),
            Migration::new(
                62,
                Cow::Borrowed("native CCTP original destination mint preparation"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0062_native_cctp_mint_preparations.sql"
                )),
                false,
            ),
            Migration::new(
                63,
                Cow::Borrowed("native Base paymaster financial journal"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0063_native_base_paymaster_journal.sql"
                )),
                false,
            ),
            Migration::new(
                64,
                Cow::Borrowed("native isolated test asset accounting"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0064_native_test_asset_accounting.sql"
                )),
                false,
            ),
            Migration::new(
                65,
                Cow::Borrowed("staff organization restriction lifecycle"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0065_staff_organization_restrictions.sql"
                )),
                false,
            ),
            Migration::new(
                66,
                Cow::Borrowed("native webhook active destinations"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0066_native_webhook_active_destinations.sql"
                )),
                false,
            ),
            Migration::new(
                67,
                Cow::Borrowed("manual wallet evidence gated continuations"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0067_manual_wallet_continuations.sql"
                )),
                false,
            ),
            Migration::new(
                68,
                Cow::Borrowed("original bounded request nonacceptance review"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0068_original_request_nonacceptance.sql"
                )),
                false,
            ),
            Migration::new(
                69,
                Cow::Borrowed("case bound unused preparation replacement"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0069_unused_preparation_replacement.sql"
                )),
                false,
            ),
            Migration::new(
                70,
                Cow::Borrowed("case bound expired unsigned registration reopen"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0070_unsigned_registration_reopen.sql"
                )),
                false,
            ),
            Migration::new(
                71,
                Cow::Borrowed("separate accepted registration finalization window"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0071_accepted_registration_finalization.sql"
                )),
                false,
            ),
            Migration::new(
                72,
                Cow::Borrowed("isolated native device submission window"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0072_native_device_window.sql"
                )),
                false,
            ),
            Migration::new(
                73,
                Cow::Borrowed("one reviewed unused native preparation replacement"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0073_unused_native_preparation.sql"
                )),
                false,
            ),
            Migration::new(
                74,
                Cow::Borrowed(
                    "bounded unused native setup preparations; one global creation claim",
                ),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0074_bounded_native_setup_sessions.sql"
                )),
                false,
            ),
            Migration::new(
                75,
                Cow::Borrowed("customer-held browser wallet registration and ownership"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0075_browser_customer_wallet_keys.sql"
                )),
                false,
            ),
            Migration::new(
                76,
                Cow::Borrowed("separate device-approved customer browser creation"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0076_browser_wallet_oneoff_creation.sql"
                )),
                false,
            ),
            Migration::new(
                77,
                Cow::Borrowed("isolated browser wallet provisioning dispatch and acceptance"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0077_browser_wallet_provisioner.sql"
                )),
                false,
            ),
            Migration::new(
                78,
                Cow::Borrowed("bounded tenant and customer wallet provisioning scale"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0078_wallet_scale.sql")),
                false,
            ),
            Migration::new(
                79,
                Cow::Borrowed("scaled wallet quarantine"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!(
                    "../../../migrations/0079_scaled_wallet_quarantine.sql"
                )),
                false,
            ),
        ]),
        ..Migrator::DEFAULT
    }
}

// Intentionally no Debug: credentials must not appear in error or startup logs.
#[derive(Clone)]
pub struct RequestId(pub Uuid);

// Intentionally no Debug on configuration values.
#[derive(Clone)]
pub struct Config {
    pub environment: String,
    pub database_url: String,
    pub sandbox_token: String,
    pub api_bind: SocketAddr,
    pub faults_enabled: bool,
    pub identity_key: [u8; 32],
    pub browser_origin: String,
    pub browser_boundary: browser::BrowserBoundary,
    pub smtp_delivery: bool,
    pub pilot_emails: Vec<String>,
}

fn secret(name: &str) -> Result<String, &'static str> {
    let direct = env::var(name).ok();
    let file = env::var(format!("{name}_FILE")).ok();
    match (direct, file) {
        (Some(value), None) if !value.is_empty() => Ok(value),
        (None, Some(path)) => std::fs::read_to_string(path)
            .map(|value| value.trim_end_matches(['\r', '\n']).to_owned())
            .map_err(|_| "secret file unavailable"),
        _ => Err("provide exactly one secret value or secret file"),
    }
}

pub fn validate_environment(value: &str) -> Result<(), &'static str> {
    if matches!(value, "local" | "sandbox" | "staging" | "production") {
        Ok(())
    } else {
        Err("unknown deployment environment")
    }
}

impl Config {
    pub fn load() -> Result<Self, &'static str> {
        let environment = env::var("AZUMS_ENV").unwrap_or_else(|_| "local".to_owned());
        validate_environment(&environment)?;
        let sandbox_token = secret("AZUMS_SANDBOX_TOKEN")?;
        if sandbox_token.len() < 32 || !sandbox_token.is_ascii() {
            return Err("sandbox token must contain at least 32 ASCII characters");
        }
        let database_url = secret("AZUMS_DATABASE_URL")?;
        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            return Err("PostgreSQL connection configuration required");
        }
        let api_bind = env::var("AZUMS_API_BIND")
            .unwrap_or_else(|_| "127.0.0.1:8080".to_owned())
            .parse()
            .map_err(|_| "invalid API bind address")?;
        let faults_enabled = match env::var("AZUMS_FAULTS_ENABLED").as_deref() {
            Ok("true") => true,
            Ok("false") | Err(_) => false,
            _ => return Err("AZUMS_FAULTS_ENABLED must be true or false"),
        };
        runtime::validate_fixture_configuration(
            &environment,
            faults_enabled,
            env::var("AZUMS_LAB_ENABLED").as_deref() == Ok("true"),
            env::var("AZUMS_SIGNER_FIXTURE_ENABLED").as_deref() == Ok("true"),
        )?;
        let encoded = secret("AZUMS_IDENTITY_KEY")?;
        if encoded.len() != 64 || !encoded.is_ascii() {
            return Err("identity encryption key must be 32 bytes in hex");
        }
        let mut identity_key = [0u8; 32];
        for (index, byte) in identity_key.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&encoded[index * 2..index * 2 + 2], 16)
                .map_err(|_| "invalid identity encryption key")?;
        }
        let browser_origin =
            env::var("AZUMS_BROWSER_ORIGIN").unwrap_or_else(|_| "http://127.0.0.1:18080".into());
        let approved_origin = match (
            env::var("AZUMS_HOSTED_ORIGIN").ok(),
            env::var("AZUMS_HOSTED_SANDBOX_ORIGIN").ok(),
        ) {
            (Some(_), Some(_)) => return Err("configure exactly one hosted origin"),
            (Some(origin), None) | (None, Some(origin)) => Some(origin),
            (None, None) => None,
        };
        let browser_boundary = browser::BrowserBoundary::configure(
            &environment,
            &browser_origin,
            approved_origin.as_deref(),
            env::var("AZUMS_TRUSTED_PROXY_IP").ok().as_deref(),
        )?;
        let smtp_delivery = match env::var("AZUMS_MAIL_DELIVERY").as_deref() {
            Ok("smtp") => true,
            Ok("local_fixture") | Err(_) => false,
            _ => return Err("unsupported identity mail delivery mode"),
        };
        if browser_boundary.hosted && !smtp_delivery {
            return Err("hosted sandbox requires explicit SMTP delivery");
        }
        let pilot_emails = if browser_boundary.hosted && environment != "production" {
            let configured = env::var("AZUMS_MAIL_RECIPIENTS")
                .map_err(|_| "hosted sandbox requires explicit pilot recipients")?;
            let addresses: Vec<String> =
                configured.split(',').map(|s| s.trim().to_owned()).collect();
            if addresses.is_empty()
                || addresses.len() > 20
                || addresses.iter().any(|s| {
                    s.len() > 254
                        || !s.is_ascii()
                        || s.contains(char::is_whitespace)
                        || s.bytes().any(|b| b.is_ascii_control())
                        || s.to_lowercase() != *s
                        || s.split('@').count() != 2
                        || s.starts_with('@')
                        || s.ends_with('@')
                })
            {
                return Err("invalid hosted pilot recipients");
            }
            addresses
        } else {
            Vec::new()
        };
        Ok(Self {
            browser_origin,
            browser_boundary,
            smtp_delivery,
            pilot_emails,
            identity_key,
            environment,
            database_url,
            sandbox_token,
            api_bind,
            faults_enabled,
        })
    }

    pub fn authorized(&self, bearer: &str) -> bool {
        Sha256::digest(bearer.as_bytes())
            .ct_eq(&Sha256::digest(self.sandbox_token.as_bytes()))
            .into()
    }

    pub fn mail_delivery_mode(&self) -> &'static str {
        if self.smtp_delivery {
            "smtp"
        } else {
            "local_fixture"
        }
    }

    pub fn real_service(&self) -> bool {
        runtime::real_service(&self.environment)
    }
}

pub fn telemetry(service: &'static str) {
    // Do not enable SQL statement/connection or HTTP header/body logging through RUST_LOG.
    let filter =
        format!("warn,azums_api=info,azums_worker=info,azums_platform=info,{service}=info");
    let _ = tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .with_target(true)
        .try_init();
}

pub async fn connect(config: &Config) -> Result<PgPool, &'static str> {
    database::connect(config, database::Access::Runtime).await
}

#[derive(Debug, Serialize)]
pub struct Job {
    pub id: Uuid,
    pub organization_id: Option<Uuid>,
    pub request_id: Uuid,
    pub network: String,
    pub asset: String,
    pub scenario: String,
    pub state: String,
    pub attempts: i32,
    pub result_code: Option<String>,
}

impl<'row> sqlx::FromRow<'row, sqlx::postgres::PgRow> for Job {
    fn from_row(row: &'row sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self {
            id: row.try_get("id")?,
            organization_id: row.try_get("organization_id")?,
            request_id: row.try_get("request_id")?,
            network: row.try_get("network")?,
            asset: row.try_get("asset")?,
            scenario: row.try_get("scenario")?,
            state: row.try_get("state")?,
            attempts: row.try_get("attempts")?,
            result_code: row.try_get("result_code")?,
        })
    }
}

pub enum EnqueueError {
    Conflict,
    Database,
}

pub async fn enqueue(
    pool: &PgPool,
    environment: &str,
    key: &str,
    request_id: Uuid,
    request: &DiagnosticRequest,
) -> Result<Job, EnqueueError> {
    enqueue_scoped(pool, environment, None, key, request_id, request).await
}

pub async fn enqueue_scoped(
    pool: &PgPool,
    environment: &str,
    organization_id: Option<Uuid>,
    key: &str,
    request_id: Uuid,
    request: &DiagnosticRequest,
) -> Result<Job, EnqueueError> {
    let mut tx = pool.begin().await.map_err(|_| EnqueueError::Database)?;
    let job = enqueue_on(
        &mut tx,
        environment,
        organization_id,
        key,
        request_id,
        request,
    )
    .await?;
    tx.commit().await.map_err(|_| EnqueueError::Database)?;
    Ok(job)
}
pub async fn enqueue_on(
    conn: &mut sqlx::postgres::PgConnection,
    environment: &str,
    organization_id: Option<Uuid>,
    key: &str,
    request_id: Uuid,
    request: &DiagnosticRequest,
) -> Result<Job, EnqueueError> {
    // Immutable diagnostic input. This queue never accepts signed transactions or keys.
    let payload = serde_json::to_vec(request).map_err(|_| EnqueueError::Database)?;
    let payload_hash = format!("{:x}", Sha256::digest(payload));
    sqlx::query("INSERT INTO diagnostic_jobs (id, environment, idempotency_key, payload_hash, request_id, network, asset, scenario,organization_id) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING")
        .bind(Uuid::new_v4()).bind(environment).bind(key).bind(&payload_hash).bind(request_id)
        .bind(request.network_name()).bind(request.asset_name()).bind(request.scenario.as_str()).bind(organization_id)
        .execute(&mut *conn).await.map_err(|_| EnqueueError::Database)?;
    let original: String = sqlx::query_scalar(
        "SELECT payload_hash FROM diagnostic_jobs WHERE environment=$1 AND idempotency_key=$2 AND organization_id IS NOT DISTINCT FROM $3",
    )
    .bind(environment)
    .bind(key)
    .bind(organization_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| EnqueueError::Database)?;
    if original != payload_hash {
        return Err(EnqueueError::Conflict);
    }
    let job = sqlx::query_as::<_, Job>("SELECT id,organization_id,request_id,network,asset,scenario,state,attempts,result_code FROM diagnostic_jobs WHERE environment=$1 AND idempotency_key=$2 AND organization_id IS NOT DISTINCT FROM $3")
        .bind(environment).bind(key).bind(organization_id).fetch_one(&mut *conn).await.map_err(|_| EnqueueError::Database)?;
    Ok(job)
}

pub async fn find_job(
    pool: &PgPool,
    environment: &str,
    id: Uuid,
) -> Result<Option<Job>, sqlx::Error> {
    sqlx::query_as("SELECT id,organization_id,request_id,network,asset,scenario,state,attempts,result_code FROM diagnostic_jobs WHERE environment=$1 AND id=$2 AND organization_id IS NULL")
        .bind(environment).bind(id).fetch_optional(pool).await
}

pub async fn shutdown() {
    #[cfg(unix)]
    {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = signal.recv() => {} }
        } else {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sql_migration_is_registered_with_identical_bytes() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
        let entries =
            std::fs::read_dir(directory).unwrap_or_else(|_| panic!("migration directory"));
        let registered = migrator();
        let mut count = 0;
        for entry in entries {
            let path = entry.unwrap_or_else(|_| panic!("migration entry")).path();
            if path.extension().and_then(|v| v.to_str()) != Some("sql") {
                continue;
            }
            let name = path.file_name().and_then(|v| v.to_str()).unwrap_or("");
            let version = name
                .split('_')
                .next()
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(-1);
            let embedded = registered
                .iter()
                .find(|m| m.version == version)
                .unwrap_or_else(|| panic!("SQL migration not registered: {name}"));
            let disk =
                std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("SQL migration bytes"));
            assert_eq!(
                embedded.sql.as_ref(),
                disk,
                "embedded migration differs: {name}"
            );
            count += 1;
        }
        assert_eq!(count, registered.iter().count());
    }

    #[test]
    fn only_explicit_deployment_environments_are_valid() {
        for environment in ["mainnet", "", "LOCAL", "test"] {
            assert!(validate_environment(environment).is_err());
        }
        assert!(validate_environment("local").is_ok());
        assert!(validate_environment("sandbox").is_ok());
        assert!(validate_environment("staging").is_ok());
        assert!(validate_environment("production").is_ok());
    }
}
