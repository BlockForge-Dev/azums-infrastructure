//! Private test configuration diagnostics; no entitlement or live collection path.
use super::paystack_client::Paystack;
use serde_json::{Value, json};
use std::{fs::OpenOptions, io::Write, path::Path};
pub async fn run(args: Vec<String>) -> Result<(), &'static str> {
    if args.len() != 3 || args[0] != "prepare-plans" {
        return Err("paystack-test prepare-plans <private-test-config> <private-report-directory>");
    }
    let provider = Paystack::test_operator(Path::new(&args[1]))?;
    let directory = Path::new(&args[2]);
    std::fs::create_dir_all(directory).map_err(|_| "private diagnostic directory unavailable")?;
    let existing = provider.operator_get("/plan?perPage=50").await?;
    if existing.get("status").and_then(Value::as_bool) != Some(true) {
        return Err("Paystack test read rejected");
    }
    let catalog = super::pricing::catalog()?;
    let mut report = json!({"provider":"paystack","mode":"test","authenticated_read":true,"catalog_version":catalog.version,"currency":"USD","configured_plan_results":[],"production_approved":false,"live_payment_attempted":false});
    let mut plans = Vec::new();
    let mut codes = serde_json::Map::new();
    for plan in catalog
        .plans
        .iter()
        .filter(|p| matches!(p.id.as_str(), "launch" | "growth" | "scale"))
    {
        for (interval, price) in [
            ("monthly", &plan.monthly_minor),
            ("annually", &plan.annual_minor),
        ] {
            let amount = price.as_deref().ok_or("proposed fixed fee missing")?;
            let name = format!(
                "AZUMS {} {} {} PROPOSED TEST ONLY",
                catalog.version, plan.id, interval
            );
            let prior = existing
                .get("data")
                .and_then(Value::as_array)
                .and_then(|v| {
                    v.iter()
                        .find(|v| v.get("name").and_then(Value::as_str) == Some(name.as_str()))
                });
            let value = if let Some(prior) = prior {
                json!({"status":true,"data":prior})
            } else {
                let attempt = directory.join(format!("{}-{interval}.dispatch.json", plan.id));
                let mut file=OpenOptions::new().write(true).create_new(true).open(attempt).map_err(|_|"prior plan dispatch exists; reconcile original outcome before any retry")?;
                let bytes=serde_json::to_vec(&json!({"operation":"create_test_plan","name":name,"amount_minor":amount,"currency":"USD","interval":interval,"state":"dispatch_persisted"})).map_err(|_|"test plan dispatch encoding failed")?;
                file.write_all(&bytes)
                    .map_err(|_| "test plan dispatch could not be persisted")?;
                file.sync_all()
                    .map_err(|_| "test dispatch persistence unavailable")?;
                provider.create_test_plan(&name, amount, interval).await?
            };
            let data = value.get("data").cloned().unwrap_or(Value::Null);
            if value.get("status").and_then(Value::as_bool) != Some(true)
                || data.get("currency").and_then(Value::as_str) != Some("USD")
                || data
                    .get("amount")
                    .and_then(Value::as_u64)
                    .map(|v| v.to_string())
                    .as_deref()
                    != Some(amount)
                || data.get("interval").and_then(Value::as_str) != Some(interval)
                || data.get("domain").and_then(Value::as_str) != Some("test")
            {
                report["configured_plan_results"] = json!(plans);
                report["blocked_at"] = json!(format!("{}-{interval}", plan.id));
                report["reason"] = json!(
                    "provider did not confirm the requested exact USD test plan; no currency conversion or entitlement applied"
                );
                save(&directory.join("readiness.json"), &report)?;
                return Err("USD test plan not verified; inspect sanitized readiness report");
            }
            let code = data
                .get("plan_code")
                .and_then(Value::as_str)
                .filter(|v| v.starts_with("PLN_") && v.len() < 80)
                .ok_or("provider plan code missing")?;
            let id = format!("{}_{interval}", plan.id);
            codes.insert(id.clone(), json!(code));
            plans.push(json!({"id":id,"provider_plan_code":code,"amount_minor":amount,"currency":"USD","interval":interval,"provider_domain":"test","verified":true}));
        }
    }
    report["configured_plan_results"] = json!(plans);
    report["recurring_lifecycle_tested"] = json!(false);
    save(&directory.join("provider-plan-codes.json"), &json!(codes))?;
    save(&directory.join("readiness.json"), &report)?;
    println!(
        "Paystack exact USD test plan preparation completed; sanitized evidence saved. No live collection or entitlement activation."
    );
    Ok(())
}
fn save(path: &Path, value: &Value) -> Result<(), &'static str> {
    std::fs::write(
        path,
        serde_json::to_vec_pretty(value).map_err(|_| "report encoding failed")?,
    )
    .map_err(|_| "report persistence unavailable")
}
