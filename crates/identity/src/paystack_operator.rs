//! Private test configuration diagnostics; no entitlement or live collection path.
use super::paystack_client::Paystack;
use serde_json::{Value, json};
use std::{fs::OpenOptions, io::Write, path::Path};
pub async fn run(args: Vec<String>) -> Result<(), &'static str> {
    if args.first().map(String::as_str) == Some("subscription-probe") {
        return super::paystack_probe::run(&args[1..]).await;
    }
    if args.len() == 4 && args[0] == "prepare-currency" {
        return prepare_currency(Path::new(&args[1]), Path::new(&args[2]), &args[3]).await;
    }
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
async fn prepare_currency(
    settings: &Path,
    directory: &Path,
    currency: &str,
) -> Result<(), &'static str> {
    // Nigerian merchant context. Other market currencies are metadata only until
    // a corresponding merchant integration has been independently approved.
    if !matches!(currency, "NGN" | "USD") {
        return Err("this Nigerian test merchant requires NGN or explicitly enabled USD");
    }
    let provider = Paystack::test_operator(settings)?;
    std::fs::create_dir_all(directory).map_err(|_| "private report directory unavailable")?;
    let prior = provider.operator_get("/plan?perPage=50").await?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "clock unavailable")?
        .as_secs();
    let (rate, epoch) = if currency == "USD" {
        (
            azums_providers::fx::Rate {
                numerator: 1,
                denominator: 1,
            },
            None,
        )
    } else {
        let (rates, _) = azums_providers::fx::fetch_reference_rates(now).await?;
        (rates.rate(currency)?, Some(rates.time_last_update_unix))
    };
    let catalog = super::pricing::catalog()?;
    let mut results = vec![];
    for plan in catalog
        .plans
        .iter()
        .filter(|v| matches!(v.id.as_str(), "launch" | "growth" | "scale"))
    {
        for (interval, price) in [
            ("monthly", &plan.monthly_minor),
            ("annually", &plan.annual_minor),
        ] {
            let usd = price.as_ref().ok_or("proposed price missing")?;
            let amount = rate
                .paystack_amount(usd.parse().map_err(|_| "invalid catalog cents")?, currency)?
                .to_string();
            let name = format!(
                "AZUMS {} {} {interval} {currency} {amount} TEST REFERENCE ONLY",
                catalog.version, plan.id
            );
            let existing = prior["data"]
                .as_array()
                .ok_or("provider plan list missing")?
                .iter()
                .find(|v| v["name"] == name);
            let value = if let Some(data) = existing {
                json!({"status":true,"data":data})
            } else {
                let dispatch =
                    directory.join(format!("{}-{interval}-{currency}.dispatch.json", plan.id));
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(dispatch)
                    .map_err(
                        |_| "original currency plan dispatched; reconcile instead of retrying",
                    )?;
                file.write_all(json!({"operation":"create_proposed_currency_test_plan","name":name,"amount_minor":amount,"currency":currency,"catalog_amount_minor":usd,"interval":interval,"state":"dispatch_persisted"}).to_string().as_bytes()).map_err(|_|"test dispatch write failed")?;
                file.sync_all()
                    .map_err(|_| "test dispatch durability failed")?;
                provider
                    .create_test_plan_currency(&name, &amount, interval, currency)
                    .await?
            };
            let data = &value["data"];
            if value["status"] != true
                || data["currency"] != currency
                || data["domain"] != "test"
                || data["interval"] != interval
                || data["amount"].as_u64().map(|n| n.to_string()).as_deref()
                    != Some(amount.as_str())
            {
                save(
                    &directory.join("readiness.json"),
                    &json!({"status":"BLOCKED","currency":currency,"mode":"test","verified_plans":results,"live_collections_enabled":false,"reason":"provider did not confirm the exact requested test configuration"}),
                )?;
                return Err(
                    "exact test currency plan not verified; no checkout or entitlement enabled",
                );
            }
            let code = data["plan_code"]
                .as_str()
                .filter(|v| v.starts_with("PLN_") && v.len() < 80)
                .ok_or("verified plan code missing")?;
            results.push(json!({"plan_id":plan.id,"interval":interval,"catalog_amount_minor":usd,"amount_minor":amount,"currency":currency,"provider_plan_code":code,"provider_domain":"test","configuration_verified":true}));
            save(
                &directory.join("readiness.json"),
                &json!({"status":"IN_PROGRESS","verified_plans":results,"live_collections_enabled":false}),
            )?;
        }
    }
    save(
        &directory.join("readiness.json"),
        &json!({"status":"PASS","scope":"GENUINE_PAYSTACK_TEST_PLAN_CONFIGURATION_ONLY","mode":"test","currency":currency,"catalog_version":catalog.version,"catalog_currency":"USD","reference_source":"https://www.exchangerate-api.com","reference_epoch":epoch,"rate_numerator":rate.numerator.to_string(),"rate_denominator":rate.denominator.to_string(),"verified_plans":results,"customer_quote_accepted":false,"checkout_demonstrated":false,"renewals_demonstrated":false,"production_currency_approved":false,"live_collections_enabled":false}),
    )?;
    println!(
        "Exact proposed test currency plans verified; no customer checkout, renewal or live collection enabled."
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
