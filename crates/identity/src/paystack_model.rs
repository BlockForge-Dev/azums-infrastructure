//! Paystack purchase validation. Provider evidence never grants token-signing authority.
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::Sha512;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    pub id: String,
    pub name: String,
    pub currency: String,
    pub amount_minor: String,
    pub interval: String,
    pub renewal: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_plan_code: Option<String>,
    pub features: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provisioned_wallet_limit: Option<i32>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Catalog {
    pub version: String,
    pub approved: bool,
    pub plans: Vec<Plan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settlement_reference: Option<SettlementReference>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SettlementReference {
    pub currency: String,
    pub rate_numerator: String,
    pub rate_denominator: String,
    pub source_epoch: u64,
}

pub(super) fn identifier(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

pub(super) fn amount(value: &str) -> Option<u64> {
    let n = value.parse::<u64>().ok()?;
    (n > 0 && n.to_string() == value).then_some(n)
}

impl Catalog {
    pub fn validate_for(&self, test: bool) -> Result<(), &'static str> {
        if (!test && !self.approved)
            || !identifier(&self.version, 80)
            || self.plans.is_empty()
            || self.plans.len() > 20
        {
            return Err("an approved versioned commercial catalogue is required");
        }
        let mut ids = std::collections::BTreeSet::new();
        for plan in &self.plans {
            if !identifier(&plan.id, 64)
                || !ids.insert(&plan.id)
                || plan.name.trim() != plan.name
                || plan.name.is_empty()
                || plan.name.len() > 100
                || plan.name.chars().any(char::is_control)
                || !matches!(
                    plan.currency.as_str(),
                    "NGN" | "USD" | "GHS" | "ZAR" | "KES" | "XOF"
                )
                || amount(&plan.amount_minor).is_none()
                || (plan.currency == "XOF"
                    && amount(&plan.amount_minor).is_none_or(|n| n % 100 != 0))
                || !matches!(plan.interval.as_str(), "monthly" | "annually")
                || !matches!(plan.renewal.as_str(), "manual" | "automatic")
                || (plan.renewal == "automatic"
                    && (!test
                        || !plan
                            .provider_plan_code
                            .as_ref()
                            .is_some_and(|s| s.starts_with("PLN_") && identifier(s, 80))))
                || plan.features.is_empty()
                || plan.features.len() > 20
                || plan
                    .features
                    .iter()
                    .any(|f| !matches!(f.as_str(), "api_keys" | "team_management"))
                || plan
                    .provisioned_wallet_limit
                    .is_some_and(|limit| limit <= 0 || !self.approved)
            {
                return Err(
                    "invalid commercial plan; exact prices, supported currency and explicit manual renewal are required",
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone)]
pub(super) struct VerifiedPayment {
    pub transaction_id: String,
    pub reference: String,
    pub amount: u64,
    pub currency: String,
    pub customer_email: String,
    pub metadata: Value,
    pub fees: Option<u64>,
    pub status: String,
    pub customer_code: Option<String>,
    pub authorization_code: Option<String>,
    pub paid_at: Option<String>,
}

#[cfg(test)]
pub(super) fn verified_payment(response: &Value) -> Result<VerifiedPayment, &'static str> {
    verified_payment_for(response, "live")
}
pub(super) fn verified_payment_for(
    response: &Value,
    mode: &str,
) -> Result<VerifiedPayment, &'static str> {
    if response.get("status").and_then(Value::as_bool) != Some(true) {
        return Err("provider verification failed");
    }
    let data = response.get("data").ok_or("provider transaction missing")?;
    if !matches!(mode, "live" | "test") || data.get("domain").and_then(Value::as_str) != Some(mode)
    {
        return Err("provider evidence mode does not match the configured realm");
    }
    let transaction_id = data
        .get("id")
        .and_then(Value::as_u64)
        .filter(|v| *v > 0)
        .ok_or("provider transaction identity missing")?
        .to_string();
    let reference = data
        .get("reference")
        .and_then(Value::as_str)
        .filter(|s| s.len() <= 128)
        .ok_or("provider reference missing")?
        .to_owned();
    let amount = data
        .get("amount")
        .and_then(Value::as_u64)
        .filter(|v| *v > 0)
        .ok_or("exact provider minor units required")?;
    let currency = data
        .get("currency")
        .and_then(Value::as_str)
        .ok_or("provider currency missing")?
        .to_owned();
    let customer_email = data
        .pointer("/customer/email")
        .and_then(Value::as_str)
        .filter(|s| s.len() <= 254)
        .ok_or("provider customer missing")?
        .to_ascii_lowercase();
    let metadata = match data.get("metadata") {
        Some(Value::Object(_)) => data["metadata"].clone(),
        Some(Value::String(raw)) if raw.len() <= 8192 => {
            serde_json::from_str(raw).map_err(|_| "invalid provider metadata")?
        }
        _ => return Err("original purchase metadata missing"),
    };
    if !metadata.is_object() {
        return Err("original purchase metadata missing");
    }
    let fees = match data.get("fees") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_u64()
                .filter(|v| *v <= amount)
                .ok_or("invalid provider fees")?,
        ),
    };
    let status = data
        .get("status")
        .and_then(Value::as_str)
        .filter(|s| {
            matches!(
                *s,
                "success"
                    | "failed"
                    | "abandoned"
                    | "ongoing"
                    | "pending"
                    | "processing"
                    | "queued"
                    | "reversed"
            )
        })
        .ok_or("unknown provider transaction status")?
        .to_owned();
    Ok(VerifiedPayment {
        transaction_id,
        reference,
        amount,
        currency,
        customer_email,
        metadata,
        fees,
        status,
        customer_code: data
            .pointer("/customer/customer_code")
            .and_then(Value::as_str)
            .filter(|s| s.starts_with("CUS_") && identifier(s, 80))
            .map(str::to_owned),
        authorization_code: data
            .pointer("/authorization/authorization_code")
            .and_then(Value::as_str)
            .filter(|s| {
                s.starts_with("AUTH_")
                    && identifier(s, 128)
                    && data
                        .pointer("/authorization/reusable")
                        .and_then(Value::as_bool)
                        == Some(true)
            })
            .map(str::to_owned),
        paid_at: data
            .get("paid_at")
            .and_then(Value::as_str)
            .filter(|s| super::subscription_model::timestamp(s))
            .map(str::to_owned),
    })
}

fn hex_signature(value: &str) -> Option<[u8; 64]> {
    if value.len() != 128
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    let mut signature = [0; 64];
    for (index, byte) in signature.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(signature)
}

pub(super) fn webhook_valid(
    raw: &[u8],
    modern: Option<&str>,
    legacy: Option<&str>,
    signing_secret: Option<&str>,
    api_secret: &str,
    now: u64,
) -> bool {
    if raw.len() > 262144
        || !(api_secret.starts_with("sk_live_") || api_secret.starts_with("sk_test_"))
    {
        return false;
    }
    // Once a dedicated signing secret is configured, never downgrade to the
    // timestamp-less legacy header if the modern signature is missing/invalid.
    if let Some(secret) = signing_secret {
        if !secret.starts_with("whsec_") {
            return false;
        }
        let Some(header) = modern.filter(|h| h.len() <= 2048) else {
            return false;
        };
        let mut timestamp = None;
        let mut signatures = Vec::new();
        for part in header.split(',') {
            let Some((name, value)) = part.trim().split_once('=') else {
                return false;
            };
            match name {
                "t" => {
                    if timestamp.is_some()
                        || value.is_empty()
                        || !value.bytes().all(|b| b.is_ascii_digit())
                    {
                        return false;
                    }
                    timestamp = value.parse::<u64>().ok();
                }
                "v1" => {
                    if let Some((kid, signature)) = value.split_once(':')
                        && kid.starts_with("whk_")
                        && let Some(signature) = hex_signature(signature)
                    {
                        signatures.push(signature);
                    }
                }
                _ => {}
            }
        }
        let Some(timestamp) = timestamp else {
            return false;
        };
        if now.abs_diff(timestamp) > 300 {
            return false;
        }
        let Ok(mut mac) = Hmac::<Sha512>::new_from_slice(secret.as_bytes()) else {
            return false;
        };
        mac.update(timestamp.to_string().as_bytes());
        mac.update(b".");
        mac.update(raw);
        signatures
            .iter()
            .any(|signature| mac.clone().verify_slice(signature).is_ok())
    } else {
        if modern.is_some() {
            return false;
        }
        let Some(signature) = legacy.and_then(hex_signature) else {
            return false;
        };
        let Ok(mut mac) = Hmac::<Sha512>::new_from_slice(api_secret.as_bytes()) else {
            return false;
        };
        mac.update(raw);
        mac.verify_slice(&signature).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wallet_capacity_is_explicitly_approved_and_preserves_legacy_plan_bytes() {
        let legacy = r#"{"id":"example","name":"Example","currency":"NGN","amount_minor":"1000","interval":"monthly","renewal":"manual","features":["api_keys"]}"#;
        let Ok(plan) = serde_json::from_str::<Plan>(legacy) else {
            panic!("legacy plan must decode");
        };
        assert_eq!(plan.provisioned_wallet_limit, None);
        assert_eq!(serde_json::to_string(&plan).ok().as_deref(), Some(legacy));
        let mut catalog = Catalog {
            version: "isolated_wallet_capacity".into(),
            approved: false,
            plans: vec![plan],
            settlement_reference: None,
        };
        assert!(catalog.validate_for(true).is_ok());
        catalog.plans[0].provisioned_wallet_limit = Some(7);
        assert!(catalog.validate_for(true).is_err());
        catalog.approved = true;
        assert!(catalog.validate_for(true).is_ok());
        for invalid in [0, -1] {
            catalog.plans[0].provisioned_wallet_limit = Some(invalid);
            assert!(catalog.validate_for(true).is_err());
        }
        let Ok(mut out_of_range) = serde_json::from_str::<Value>(legacy) else {
            panic!("legacy plan must decode to JSON");
        };
        out_of_range["provisioned_wallet_limit"] = json!(i64::from(i32::MAX) + 1);
        assert!(serde_json::from_value::<Plan>(out_of_range).is_err());
    }

    fn mac(key: &str, raw: &[u8]) -> String {
        let mut mac = Hmac::<Sha512>::new_from_slice(key.as_bytes())
            .unwrap_or_else(|_| panic!("fixture key"));
        mac.update(raw);
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
    #[test]
    fn modern_signature_uses_exact_bytes_timestamp_and_no_downgrade() {
        let raw = br#"{"event":"charge.success"}"#;
        let api = "sk_live_private_unit_fixture";
        let secret = "whsec_private_unit_fixture";
        let time = 1_800_000_000;
        let mut signed = time.to_string().into_bytes();
        signed.push(b'.');
        signed.extend_from_slice(raw);
        let header = format!("t={time},v1=whk_local:{}", mac(secret, &signed));
        assert!(webhook_valid(
            raw,
            Some(&header),
            None,
            Some(secret),
            api,
            time
        ));
        assert!(!webhook_valid(
            raw,
            Some(&header),
            None,
            Some(secret),
            api,
            time + 301
        ));
        assert!(!webhook_valid(
            b"changed",
            Some(&header),
            None,
            Some(secret),
            api,
            time
        ));
        assert!(!webhook_valid(
            raw,
            None,
            Some(&mac(api, raw)),
            Some(secret),
            api,
            time
        ));
        assert!(!webhook_valid(
            raw,
            Some(&format!("{header},t={time}")),
            None,
            Some(secret),
            api,
            time
        ));
        assert!(webhook_valid(
            raw,
            None,
            Some(&mac(api, raw)),
            None,
            api,
            time
        ));
        assert!(!webhook_valid(
            raw,
            None,
            Some(&mac(api, raw)),
            None,
            "sk_test_not_live",
            time
        ));
    }
    #[test]
    fn verification_retains_u64_identity_and_rejects_test_or_inexact_money() {
        let mut input = json!({"status":true,"data":{"domain":"live","id":18446744073709551615u64,"reference":"azums.production.original","amount":9007199254740993u64,"currency":"NGN","customer":{"email":"OWNER@EXAMPLE.COM"},"metadata":{"purchase":"original"},"fees":10,"status":"success"}});
        let value = verified_payment(&input).unwrap_or_else(|_| panic!("valid receipt"));
        assert_eq!(value.transaction_id, "18446744073709551615");
        assert_eq!(value.amount, 9007199254740993);
        assert_eq!(value.customer_email, "owner@example.com");
        assert_eq!(value.fees, Some(10));
        assert_eq!(value.reference, "azums.production.original");
        assert_eq!(value.currency, "NGN");
        assert_eq!(value.status, "success");
        assert_eq!(value.metadata["purchase"], "original");
        input["data"]["domain"] = json!("test");
        assert!(verified_payment(&input).is_err());
        assert!(verified_payment_for(&input, "test").is_ok());
        input["data"]["domain"] = json!("live");
        assert!(verified_payment_for(&input, "test").is_err());
        input["data"]["amount"] = json!(1.1);
        assert!(verified_payment(&input).is_err());
        for value in ["01", "0", "1.0", "-1", "18446744073709551616"] {
            assert!(amount(value).is_none());
        }
    }
}
