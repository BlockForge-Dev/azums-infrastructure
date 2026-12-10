//! Pure validation of authenticated provider evidence, never browser payment claims.
use super::paystack_model::{Plan, identifier};
use serde_json::Value;

pub(super) const TERMS: &str = "fixed-renewal-v1";
pub(super) const DISCLOSURE: &str = "Authorize this exact fixed subscription fee now and at the selected monthly or annual interval. The first verified payment starts the paid term; recurring billing starts when that term ends. Cancellation stops future renewal and preserves the paid term. Failed renewal gives seven days of grace from the unpaid period's start. Variable usage, gas, screening and sponsorship are excluded and require separate authorization. These are proposed staging test tariffs; no live collection is authorized.";

pub(super) fn timestamp(value: &str) -> bool {
    (20..=35).contains(&value.len())
        && value.as_bytes().get(10) == Some(&b'T')
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || b"-T:.+Z".contains(&b))
        && (value.ends_with('Z') || value.ends_with("+00:00"))
}
fn code(value: &Value, name: &str, prefix: &str) -> Result<String, &'static str> {
    value
        .get(name)
        .and_then(Value::as_str)
        .filter(|s| s.starts_with(prefix) && identifier(s, 128))
        .map(str::to_owned)
        .ok_or("provider identity missing")
}
pub(super) fn plan_identity(value: &Value, plan: &Plan) -> Result<u64, &'static str> {
    if value.get("domain").and_then(Value::as_str) != Some("test")
        || value.get("plan_code").and_then(Value::as_str) != plan.provider_plan_code.as_deref()
        || value
            .get("amount")
            .and_then(Value::as_u64)
            .map(|v| v.to_string())
            .as_deref()
            != Some(&plan.amount_minor)
        || value.get("currency").and_then(Value::as_str) != Some(&plan.currency)
        || value.get("interval").and_then(Value::as_str) != Some(&plan.interval)
    {
        return Err("provider plan differs from accepted fixed terms");
    }
    value
        .get("integration")
        .and_then(Value::as_u64)
        .filter(|v| *v > 0 && *v <= i64::MAX as u64)
        .ok_or("provider account missing")
}

pub(super) struct Subscription {
    pub code: String,
    pub customer: String,
    pub authorization_hash: String,
    pub token: String,
    pub status: String,
    pub next_payment: Option<String>,
    pub invoices: Vec<Value>,
}
pub(super) fn subscription(
    value: &Value,
    plan: &Plan,
    integration: u64,
) -> Result<Subscription, &'static str> {
    let customer = value
        .get("customer")
        .ok_or("subscription customer missing")?;
    if value.get("domain").and_then(Value::as_str) != Some("test")
        || value.get("integration").and_then(Value::as_u64) != Some(integration)
        || customer.get("integration").and_then(Value::as_u64) != Some(integration)
        || customer.get("domain").and_then(Value::as_str) != Some("test")
        || value
            .get("amount")
            .and_then(Value::as_u64)
            .map(|v| v.to_string())
            .as_deref()
            != Some(&plan.amount_minor)
        || plan_identity(value.get("plan").ok_or("subscription plan missing")?, plan)?
            != integration
    {
        return Err("subscription account or fixed terms mismatch");
    }
    let status = value
        .get("status")
        .and_then(Value::as_str)
        .filter(|v| {
            matches!(
                *v,
                "active" | "attention" | "non-renewing" | "cancelled" | "complete" | "completed"
            )
        })
        .ok_or("unknown subscription state")?;
    let auth = code(
        value
            .get("authorization")
            .ok_or("subscription authorization missing")?,
        "authorization_code",
        "AUTH_",
    )?;
    let token = value
        .get("email_token")
        .and_then(Value::as_str)
        .filter(|s| identifier(s, 256))
        .ok_or("subscription cancellation token missing")?;
    let next = match value.get("next_payment_date") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if timestamp(s) => Some(s.clone()),
        _ => return Err("invalid next billing date"),
    };
    Ok(Subscription {
        code: code(value, "subscription_code", "SUB_")?,
        customer: code(customer, "customer_code", "CUS_")?,
        authorization_hash: super::crypto::hash(&auth),
        token: token.to_owned(),
        status: status.to_owned(),
        next_payment: next,
        invoices: {
            let mut invoices = match value.get("invoices") {
                None | Some(Value::Null) => Vec::new(),
                Some(Value::Array(values)) if values.len() <= 100 => values.clone(),
                _ => return Err("bounded subscription invoices required"),
            };
            if let Some(invoice) = value.get("most_recent_invoice").filter(|v| !v.is_null()) {
                invoices.push(invoice.clone());
            }
            invoices
        },
    })
}

pub(super) struct Invoice {
    pub code: String,
    pub id: String,
    pub period_start: String,
    pub period_end: String,
    pub transaction_id: Option<String>,
    pub paid: bool,
    pub failed: bool,
}
pub(super) fn invoice(
    value: &Value,
    plan: &Plan,
    integration: u64,
) -> Result<Invoice, &'static str> {
    if value.get("domain").and_then(Value::as_str) != Some("test")
        || value.get("integration").and_then(Value::as_u64) != Some(integration)
        || value
            .get("amount")
            .and_then(Value::as_u64)
            .map(|v| v.to_string())
            .as_deref()
            != Some(&plan.amount_minor)
    {
        return Err("invoice account or amount mismatch");
    }
    let date = |name: &str| {
        value
            .get(name)
            .and_then(Value::as_str)
            .filter(|s| timestamp(s))
            .map(str::to_owned)
            .ok_or("invoice period missing")
    };
    let paid = matches!(value.get("paid"), Some(Value::Bool(true)))
        || value.get("paid").and_then(Value::as_u64) == Some(1);
    let failed = value
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|s| matches!(s, "failed" | "attention"));
    let transaction_id = value
        .get("transaction")
        .and_then(|v| v.as_u64().or_else(|| v.get("id").and_then(Value::as_u64)))
        .filter(|v| *v > 0)
        .map(|v| v.to_string());
    Ok(Invoice {
        code: code(value, "invoice_code", "INV_")?,
        id: value
            .get("id")
            .and_then(Value::as_u64)
            .filter(|v| *v > 0)
            .ok_or("invoice identity missing")?
            .to_string(),
        period_start: date("period_start")?,
        period_end: date("period_end")?,
        transaction_id,
        paid,
        failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn plan() -> Plan {
        Plan {
            id: "launch_monthly".into(),
            name: "Launch".into(),
            currency: "NGN".into(),
            amount_minor: "13392111".into(),
            interval: "monthly".into(),
            renewal: "automatic".into(),
            provider_plan_code: Some("PLN_original".into()),
            provisioned_wallet_limit: None,
            features: vec!["api_keys".into()],
        }
    }
    #[test]
    fn provider_price_account_and_invoice_identity_are_exact() {
        let p = plan();
        let v = json!({"domain":"test","integration":123,"plan_code":"PLN_original","amount":13392111,"currency":"NGN","interval":"monthly"});
        assert_eq!(plan_identity(&v, &p), Ok(123));
        for (field, bad) in [
            ("domain", json!("live")),
            ("amount", json!(13392110)),
            ("amount", json!(13392111.0)),
            ("currency", json!("USD")),
            ("plan_code", json!("PLN_other")),
        ] {
            let mut changed = v.clone();
            changed[field] = bad;
            assert!(plan_identity(&changed, &p).is_err());
        }
        let i = json!({"domain":"test","integration":123,"id":91,"invoice_code":"INV_original","amount":13392111,"period_start":"2026-12-18T00:00:00Z","period_end":"2027-01-18T00:00:00Z","paid":true,"status":"success","transaction":999});
        assert!(invoice(&i, &p, 123).is_ok());
        assert!(invoice(&i, &p, 124).is_err());
        assert!(!timestamp("2026-12-18T00:00:00Z'; SELECT 1"));
    }
    #[test]
    fn subscription_never_routes_by_email_or_accepts_changed_authority() {
        let p = plan();
        let v = json!({"domain":"test","integration":123,"amount":13392111,"subscription_code":"SUB_original","status":"active","email_token":"private_cancellation_token","next_payment_date":"2026-12-18T00:00:00Z","customer":{"domain":"test","integration":123,"customer_code":"CUS_original"},"authorization":{"authorization_code":"AUTH_original"},"plan":{"domain":"test","integration":123,"plan_code":"PLN_original","amount":13392111,"currency":"NGN","interval":"monthly"}});
        let parsed = subscription(&v, &p, 123)
            .unwrap_or_else(|_| panic!("expected valid isolated provider evidence"));
        let mut with_invoices = v.clone();
        with_invoices["invoices"] = json!([{"invoice_code":"INV_original"}]);
        assert_eq!(
            subscription(&with_invoices, &p, 123)
                .unwrap_or_else(|_| panic!("invoice list"))
                .invoices
                .len(),
            1
        );
        with_invoices["invoices"] = json!("not an invoice list");
        assert!(subscription(&with_invoices, &p, 123).is_err());
        assert_eq!(parsed.customer, "CUS_original");
        assert_eq!(
            parsed.authorization_hash,
            super::super::crypto::hash("AUTH_original")
        );
        for pointer in ["/customer/integration", "/plan/amount", "/integration"] {
            let mut changed = v.clone();
            *changed
                .pointer_mut(pointer)
                .unwrap_or_else(|| panic!("field exists")) = json!(124);
            assert!(subscription(&changed, &p, 123).is_err());
        }
        // The genuine hosted acceptance returned 13392100 for a subscription
        // whose accepted plan and initial paid receipt are exactly 13392111.
        // Parent-account evidence and a matching plan must not hide that loss.
        let mut truncated_renewal = v.clone();
        truncated_renewal["amount"] = json!(13392100);
        assert!(subscription(&truncated_renewal, &p, 123).is_err());
        let mut incomplete_embedded_identity = v.clone();
        incomplete_embedded_identity["customer"]
            .as_object_mut()
            .unwrap_or_else(|| panic!("customer object"))
            .remove("integration");
        assert!(subscription(&incomplete_embedded_identity, &p, 123).is_err());
        let mut changed = v;
        changed["customer"] = json!({"email":"owner@example.test"});
        assert!(subscription(&changed, &p, 123).is_err());
    }
}
