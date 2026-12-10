//! Explicit private Paystack test-mode probe. No IAM impersonation or entitlement.
use super::paystack_client::{Initialization, Paystack};
use super::paystack_model::{Catalog, Plan};
use super::subscription_model;
use serde_json::{Value, json};
use std::path::Path;
fn read(path: &Path) -> Result<Value, &'static str> {
    let bytes = std::fs::read(path).map_err(|_| "private probe checkpoint unavailable")?;
    if bytes.len() > 65536 {
        return Err("probe exceeds bound");
    }
    serde_json::from_slice(&bytes).map_err(|_| "invalid private probe checkpoint")
}
fn save(path: &Path, value: &Value) -> Result<(), &'static str> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)
        .map_err(|_| "probe persistence failed")?;
    file.write_all(&serde_json::to_vec_pretty(value).map_err(|_| "probe encoding failed")?)
        .map_err(|_| "probe persistence failed")?;
    file.sync_all().map_err(|_| "probe persistence failed")
}
fn field<'a>(v: &'a Value, name: &str) -> Result<&'a str, &'static str> {
    v.get(name)
        .and_then(Value::as_str)
        .ok_or("original probe field missing")
}
pub(super) async fn run(args: &[String]) -> Result<(), &'static str> {
    if args.len() != 5
        || !matches!(
            args[0].as_str(),
            "initialize" | "verify" | "subscribe" | "cancel" | "status"
        )
    {
        return Err(
            "subscription-probe <initialize|verify|subscribe|cancel|status> <test-settings> <catalog> <private-checkpoint> <future-ISO-date>",
        );
    }
    let mut provider = Paystack::test_operator(Path::new(&args[1]))?;
    if provider.mode != "test" {
        return Err("test-only probe required");
    }
    let catalog: Catalog =
        serde_json::from_value(read(Path::new(&args[2]))?).map_err(|_| "invalid test catalog")?;
    catalog.validate_for(true)?;
    if catalog.approved || catalog.version != super::pricing::catalog()?.version {
        return Err("founder-proposed unapproved test catalog required");
    }
    let plan: Plan = catalog
        .plans
        .iter()
        .find(|p| p.id == "launch_monthly" && p.currency == "NGN" && p.renewal == "automatic")
        .cloned()
        .ok_or("original NGN Launch test plan required")?;
    // The host operator explicitly exercises the real test transport. This does
    // not change feature flags, IAM, billing records or public API authority.
    provider.transport_only = false;
    let code = plan
        .provider_plan_code
        .as_deref()
        .ok_or("test plan code missing")?;
    let observed = provider.resource("plan", code).await?;
    let integration = subscription_model::plan_identity(&observed, &plan)?;
    let path = Path::new(&args[3]);
    let mut checkpoint = if path.exists() {
        read(path)?
    } else {
        json!({})
    };
    if checkpoint.is_object() && checkpoint.as_object().is_some_and(|v| v.is_empty()) {
        if args[0] != "initialize" {
            return Err("initialize the original probe first");
        }
        if !subscription_model::timestamp(&args[4]) {
            return Err("explicit future subscription start required");
        }
        let probe = uuid::Uuid::new_v4();
        let reference = format!("azums-staging-probe-{probe}");
        checkpoint = json!({"probe_id":probe,"reference":reference,"plan":plan,"integration":integration,"start_date":args[4],"state":"initialization_dispatch","email":"founder@getazums.com","mode":"test","live_money_enabled":false});
        // A lost initialization never creates another provider reference.
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| "prior original probe exists")?;
        file.write_all(
            &serde_json::to_vec_pretty(&checkpoint).map_err(|_| "probe encoding failed")?,
        )
        .map_err(|_| "probe persistence failed")?;
        file.sync_all().map_err(|_| "probe persistence failed")?;
        let result=provider.initialize("founder@getazums.com",&plan,&reference,json!({"azums_test_probe":probe,"purpose":"authorized staging provider verification","live_collections_enabled":false}),"https://staging.getazums.com").await;
        match result {
            Initialization::Ready(url) => {
                checkpoint["authorization_url"] = json!(url);
                checkpoint["state"] = json!("awaiting_test_payment");
            }
            Initialization::Rejected => checkpoint["state"] = json!("rejected"),
            Initialization::Unknown => checkpoint["state"] = json!("initialization_unknown"),
        };
        save(path, &checkpoint)?;
        println!(
            "Original test checkout checkpoint persisted privately; no application entitlement created."
        );
        return Ok(());
    }
    if checkpoint["plan"] != serde_json::to_value(&plan).map_err(|_| "plan encoding failed")?
        || checkpoint["integration"].as_u64() != Some(integration)
        || checkpoint["mode"] != "test"
        || checkpoint["email"] != "founder@getazums.com"
    {
        return Err("original probe authority changed");
    }
    if args[0] == "initialize" {
        return Err("original probe already exists; inspect or verify it");
    }
    let reference = field(&checkpoint, "reference")?.to_owned();
    let (payment, evidence) = provider.verify(&reference).await?;
    if payment.reference != reference
        || payment.currency != plan.currency
        || payment.amount.to_string() != plan.amount_minor
        || payment.customer_email != "founder@getazums.com"
        || payment.metadata["azums_test_probe"] != checkpoint["probe_id"]
        || payment.status != "success"
    {
        return Err("original genuine test payment is not verified");
    }
    checkpoint["payment_verified"] = json!(true);
    checkpoint["payment_evidence_sha256"] = json!(evidence);
    if args[0] == "subscribe" && checkpoint.get("subscription_dispatch").is_none() {
        checkpoint["subscription_dispatch"] = json!("persisted");
        save(path, &checkpoint)?;
        let customer = payment
            .customer_code
            .as_deref()
            .ok_or("verified customer code missing")?;
        let authorization = payment
            .authorization_code
            .as_deref()
            .ok_or("reusable test authorization missing")?;
        match provider
            .create_fixed_subscription(
                customer,
                authorization,
                code,
                field(&checkpoint, "start_date")?,
            )
            .await
        {
            Ok(sub) => checkpoint["subscription_code"] = json!(sub),
            Err(Initialization::Rejected) => checkpoint["state"] = json!("subscription_rejected"),
            Err(_) => checkpoint["state"] = json!("subscription_unknown"),
        };
        save(path, &checkpoint)?;
    }
    if let Some(code) = checkpoint
        .get("subscription_code")
        .and_then(Value::as_str)
        .map(str::to_owned)
    {
        let raw = provider.resource("subscription", &code).await?;
        let sub = subscription_model::subscription(&raw, &plan, integration)?;
        if Some(&sub.customer) != payment.customer_code.as_ref()
            || payment
                .authorization_code
                .as_ref()
                .map(|s| super::crypto::hash(s))
                .as_ref()
                != Some(&sub.authorization_hash)
        {
            return Err("test subscription differs from original payment authority");
        }
        checkpoint["subscription_verified"] = json!(true);
        checkpoint["provider_status"] = json!(sub.status);
        checkpoint["invoice_count"] = json!(sub.invoices.len());
        checkpoint["observed_field_names"] = json!(
            raw.as_object()
                .map(|v| v.keys().cloned().collect::<Vec<_>>())
        );
        if args[0] == "cancel" && checkpoint.get("cancellation_dispatch").is_none() {
            checkpoint["cancellation_dispatch"] = json!("persisted");
            save(path, &checkpoint)?;
            let _ = provider.cancel_fixed_subscription(&code, &sub.token).await;
            checkpoint["state"] = json!("cancellation_requested");
            save(path, &checkpoint)?;
        }
        let refreshed = provider.resource("subscription", &code).await?;
        let sub = subscription_model::subscription(&refreshed, &plan, integration)?;
        checkpoint["provider_status"] = json!(sub.status);
        checkpoint["cancellation_verified"] = json!(matches!(
            sub.status.as_str(),
            "non-renewing" | "cancelled" | "complete" | "completed"
        ));
    }
    save(path, &checkpoint)?;
    let report = json!({"scope":"GENUINE_PAYSTACK_TEST_PROVIDER_PROBE_NOT_CUSTOMER_APPLICATION_E2E","payment_verified":checkpoint["payment_verified"],"subscription_verified":checkpoint["subscription_verified"],"cancellation_verified":checkpoint["cancellation_verified"],"provider_status":checkpoint["provider_status"],"invoice_count":checkpoint["invoice_count"],"observed_field_names":checkpoint["observed_field_names"],"amount_minor":plan.amount_minor,"currency":plan.currency,"mode":"test","application_entitlement_created":false,"live_money_enabled":false});
    save(&path.with_extension("sanitized.json"), &report)?;
    println!(
        "Genuine test provider observations saved in redacted evidence; no application entitlement created."
    );
    Ok(())
}
