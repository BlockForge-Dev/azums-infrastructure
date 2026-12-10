//! Private staging reconciliation of one original unaccepted subscription.
//! Provider access is GET only. This never accepts a price mismatch, creates a
//! subscription, cancels another artifact or changes a paid term/receipt.
use super::paystack_model::{Plan, identifier};
use super::*;

fn identity(value: &Value, integration: u64) -> bool {
    value["domain"].as_str() == Some("test") && value["integration"].as_u64() == Some(integration)
}
fn nested_identity(value: &Value, integration: u64) -> bool {
    value.get("domain").is_none_or(|v| v == "test")
        && value
            .get("integration")
            .is_none_or(|v| v.as_u64() == Some(integration))
}
fn validate(
    value: &Value,
    plan: &Plan,
    integration: u64,
    code: &str,
    customer: &str,
    authorization_sha256: &str,
) -> std::result::Result<(String, String), &'static str> {
    let auth = value
        .pointer("/authorization/authorization_code")
        .and_then(Value::as_str)
        .filter(|v| v.starts_with("AUTH_") && identifier(v, 128))
        .ok_or("original provider authorization required")?;
    if !identity(value, integration)
        || !code.starts_with("SUB_")
        || !identifier(code, 128)
        || value["subscription_code"].as_str() != Some(code)
        || value
            .pointer("/customer/customer_code")
            .and_then(Value::as_str)
            != Some(customer)
        || !nested_identity(&value["customer"], integration)
        || crypto::hash(auth) != authorization_sha256
        || value.pointer("/plan/plan_code").and_then(Value::as_str)
            != plan.provider_plan_code.as_deref()
        || !nested_identity(&value["plan"], integration)
        || value.pointer("/plan/currency").and_then(Value::as_str) != Some(&plan.currency)
    {
        return Err("cancellation is not bound to the original test dispatch");
    }
    let status = value["status"]
        .as_str()
        .filter(|v| matches!(*v, "non-renewing" | "cancelled"))
        .ok_or("provider has not confirmed future renewal is disabled")?;
    let observed = value["amount"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("exact observed provider amount required")?;
    // Amount mismatch is retained as evidence, never accepted for collection.
    Ok((status.into(), observed.to_string()))
}

async fn record(
    pool: &PgPool,
    checkout: Uuid,
    code: &str,
    status: &str,
    observed: &str,
    sha: &str,
) -> std::result::Result<(), &'static str> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "closure storage unavailable")?;
    let original:Option<(Uuid,String)>=db::query_as("SELECT organization_id,state FROM commercial_subscription_dispatches WHERE checkout_id=$1 AND provider_subscription_code=$2 FOR UPDATE")
        .bind(checkout).bind(code).fetch_optional(&mut *tx).await.map_err(|_|"original dispatch unavailable")?;
    let (_, state) = original.ok_or("original dispatch differs")?;
    if state == "cancelled_unaccepted" {
        return Ok(());
    }
    if !matches!(state.as_str(), "dispatching" | "unknown") {
        return Err("only an unaccepted original dispatch can close");
    }
    db::query("INSERT INTO commercial_unaccepted_subscription_closures(checkout_id,organization_id,provider_subscription_code,provider_status,accepted_amount_minor,observed_amount_minor,currency,evidence_sha256) SELECT d.checkout_id,d.organization_id,d.provider_subscription_code,$3,c.amount_minor,$4::text::numeric,c.currency,$5 FROM commercial_subscription_dispatches d JOIN commercial_checkouts c ON c.id=d.checkout_id AND c.organization_id=d.organization_id WHERE d.checkout_id=$1 AND d.provider_subscription_code=$2")
        .bind(checkout).bind(code).bind(status).bind(observed).bind(sha).execute(&mut *tx).await.map_err(|e| {
            #[cfg(test)] eprintln!("Isolated closure insert: {e:?}");
            let _ = e;
            "retained closure evidence rejected"
        })?;
    db::query("UPDATE commercial_subscription_dispatches SET state='cancelled_unaccepted' WHERE checkout_id=$1")
        .bind(checkout).execute(&mut *tx).await.map_err(|_|"terminal dispatch closure rejected")?;
    tx.commit()
        .await
        .map_err(|_| "closure outcome uncertain; read original record")
}

pub async fn run(
    pool: &PgPool,
    config: &Config,
    args: Vec<String>,
) -> std::result::Result<(), &'static str> {
    if config.environment != "staging" || args.len() != 1 {
        return Err("subscription-close-unaccepted <original-checkout-id>; staging only");
    }
    let id = Uuid::parse_str(&args[0]).map_err(|_| "original checkout id required")?;
    let row=db::query("SELECT d.*,c.plan_document FROM commercial_subscription_dispatches d JOIN commercial_checkouts c ON c.id=d.checkout_id AND c.organization_id=d.organization_id WHERE d.checkout_id=$1 AND c.environment='staging' AND d.state IN ('dispatching','unknown','cancelled_unaccepted') AND d.provider_subscription_code IS NOT NULL AND NOT EXISTS(SELECT 1 FROM commercial_subscriptions s WHERE s.checkout_id=d.checkout_id)")
        .bind(id).fetch_optional(pool).await.map_err(|_|"original dispatch unavailable")?.ok_or("unaccepted original dispatch required")?;
    if row
        .try_get::<String, _>("state")
        .map_err(|_| "dispatch state unavailable")?
        != "cancelled_unaccepted"
    {
        let p = super::paystack_client::Paystack::load(config)?
            .filter(|p| p.mode == "test")
            .ok_or("test provider unavailable")?;
        let plan: Plan = serde_json::from_str(
            &row.try_get::<String, _>("plan_document")
                .map_err(|_| "original plan unavailable")?,
        )
        .map_err(|_| "original plan invalid")?;
        let integration = row
            .try_get::<i64, _>("provider_integration")
            .map_err(|_| "original account unavailable")? as u64;
        let code: String = row
            .try_get("provider_subscription_code")
            .map_err(|_| "original provider code unavailable")?;
        // Separately authenticated full plan read binds account and accepted terms;
        // missing nested account fields cannot grant subscription acceptance.
        let provider_plan = p
            .resource(
                "plan",
                plan.provider_plan_code
                    .as_deref()
                    .ok_or("original plan code missing")?,
            )
            .await?;
        if super::subscription_model::plan_identity(&provider_plan, &plan)? != integration {
            return Err("provider plan account changed");
        }
        let raw = p.resource("subscription", &code).await?;
        let (status, observed) = validate(
            &raw,
            &plan,
            integration,
            &code,
            &row.try_get::<String, _>("customer_code")
                .map_err(|_| "original customer unavailable")?,
            &row.try_get::<String, _>("authorization_sha256")
                .map_err(|_| "original authorization unavailable")?,
        )?;
        let sha = crypto::hash(
            &serde_json::to_string(&raw).map_err(|_| "evidence encoding unavailable")?,
        );
        record(pool, id, &code, &status, &observed, &sha).await?;
    }
    let report:String=db::query_scalar("SELECT jsonb_build_object('checkout_id',c.checkout_id,'state',d.state,'provider_status',c.provider_status,'accepted_amount_minor',c.accepted_amount_minor::text,'observed_amount_minor',c.observed_amount_minor::text,'currency',c.currency,'evidence_sha256',c.evidence_sha256,'subscription_accepted',false,'new_charge_attempted',false,'paid_term_changed',false)::text FROM commercial_unaccepted_subscription_closures c JOIN commercial_subscription_dispatches d ON d.checkout_id=c.checkout_id WHERE c.checkout_id=$1")
        .bind(id).fetch_one(pool).await.map_err(|_|"retained closure readback unavailable")?;
    println!("{report}");
    Ok(())
}

#[cfg(test)]
pub(super) async fn assert_storage_boundaries(
    pool: &PgPool,
    original: Uuid,
    original_offer: Uuid,
    other: Uuid,
) {
    #[track_caller]
    fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
        match r {
            Ok(v) => v,
            Err(e) => panic!("isolated unaccepted subscription closure regression: {e:?}"),
        }
    }
    let checkout = Uuid::new_v4();
    let offer = Uuid::new_v4();
    // Clone only test-owned immutable inputs into a fresh, unpaid dispatch.
    need(db::query("INSERT INTO commercial_checkouts SELECT (jsonb_populate_record(NULL::commercial_checkouts,to_jsonb(c)||jsonb_build_object('id',$2::text,'provider_reference',$2::text,'idempotency_hash',$2::text,'state','failed','lease_owner',NULL,'lease_until',NULL))).* FROM commercial_checkouts c WHERE id=$1").bind(original).bind(checkout).execute(pool).await);
    need(db::query("INSERT INTO commercial_subscription_offers SELECT (jsonb_populate_record(NULL::commercial_subscription_offers,to_jsonb(o)||jsonb_build_object('id',$2::text,'idempotency_hash',$2::text))).* FROM commercial_subscription_offers o WHERE id=$1").bind(original_offer).bind(offer).execute(pool).await);
    need(db::query("INSERT INTO commercial_renewal_consents SELECT (jsonb_populate_record(NULL::commercial_renewal_consents,to_jsonb(c)||jsonb_build_object('checkout_id',$2::text,'offer_id',$3::text))).* FROM commercial_renewal_consents c WHERE checkout_id=$1").bind(original).bind(checkout).bind(offer).execute(pool).await);
    need(db::query("INSERT INTO commercial_subscription_dispatches SELECT (jsonb_populate_record(NULL::commercial_subscription_dispatches,to_jsonb(d)||jsonb_build_object('checkout_id',$2::text,'provider_subscription_code','SUB_closure','state','unknown'))).* FROM commercial_subscription_dispatches d WHERE checkout_id=$1").bind(original).bind(checkout).execute(pool).await);
    let before:String=need(db::query_scalar("SELECT jsonb_build_array((SELECT count(*) FROM commercial_payment_receipts),(SELECT count(*) FROM commercial_access_grants),(SELECT count(*) FROM commercial_subscriptions),(SELECT count(*) FROM commercial_subscription_invoices),(SELECT count(*) FROM commercial_payment_journals))::text").fetch_one(pool).await);
    let sha = crypto::hash("authenticated original provider cancellation");
    assert!(
        record(pool, checkout, "SUB_other", "non-renewing", "999", &sha)
            .await
            .is_err()
    );
    assert!(db::query("UPDATE commercial_subscription_dispatches SET state='cancelled_unaccepted' WHERE checkout_id=$1").bind(checkout).execute(pool).await.is_err(),"cannot close without evidence");
    assert!(db::query("INSERT INTO commercial_unaccepted_subscription_closures(checkout_id,organization_id,provider_subscription_code,provider_status,accepted_amount_minor,observed_amount_minor,currency,evidence_sha256) VALUES($1,$2,'SUB_closure','non-renewing',1000,999,'NGN',$3)").bind(checkout).bind(other).bind(&sha).execute(pool).await.is_err(),"cross-tenant evidence rejected");
    let (a, b) = tokio::join!(
        record(pool, checkout, "SUB_closure", "non-renewing", "999", &sha),
        record(pool, checkout, "SUB_closure", "non-renewing", "999", &sha)
    );
    need(a);
    need(b);
    let count: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM commercial_unaccepted_subscription_closures WHERE checkout_id=$1",
        )
        .bind(checkout)
        .fetch_one(pool)
        .await,
    );
    assert_eq!(count, 1);
    for query in [
        "UPDATE commercial_subscription_dispatches SET state='dispatching' WHERE checkout_id=$1",
        "UPDATE commercial_subscription_dispatches SET state='connected' WHERE checkout_id=$1",
        "DELETE FROM commercial_unaccepted_subscription_closures WHERE checkout_id=$1",
        "UPDATE commercial_unaccepted_subscription_closures SET observed_amount_minor=1000 WHERE checkout_id=$1",
    ] {
        assert!(
            db::query(query).bind(checkout).execute(pool).await.is_err(),
            "retained terminal closure cannot change"
        );
    }
    assert!(db::query("INSERT INTO commercial_subscriptions SELECT (jsonb_populate_record(NULL::commercial_subscriptions,to_jsonb(s)||jsonb_build_object('id',$2::text,'checkout_id',$3::text,'provider_subscription_code','SUB_closure'))).* FROM commercial_subscriptions s WHERE checkout_id=$1").bind(original).bind(Uuid::new_v4()).bind(checkout).execute(pool).await.is_err(),"cancelled unaccepted dispatch cannot activate later");
    let after:String=need(db::query_scalar("SELECT jsonb_build_array((SELECT count(*) FROM commercial_payment_receipts),(SELECT count(*) FROM commercial_access_grants),(SELECT count(*) FROM commercial_subscriptions),(SELECT count(*) FROM commercial_subscription_invoices),(SELECT count(*) FROM commercial_payment_journals))::text").fetch_one(pool).await);
    assert_eq!(
        before, after,
        "closure creates no financial records or entitlements"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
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
            features: vec![],
        }
    }
    #[test]
    fn cancelled_price_mismatch_can_close_without_becoming_an_accepted_subscription() {
        let plan = plan();
        let sha = crypto::hash("AUTH_original");
        let value = json!({"domain":"test","integration":123,"subscription_code":"SUB_original","status":"non-renewing","amount":13392100,"customer":{"customer_code":"CUS_original"},"authorization":{"authorization_code":"AUTH_original"},"plan":{"plan_code":"PLN_original","currency":"NGN"}});
        assert_eq!(
            validate(&value, &plan, 123, "SUB_original", "CUS_original", &sha),
            Ok(("non-renewing".into(), "13392100".into()))
        );
        assert!(super::super::subscription_model::subscription(&value, &plan, 123).is_err());
        for (pointer, bad) in [
            ("/domain", json!("live")),
            ("/integration", json!(124)),
            ("/subscription_code", json!("SUB_other")),
            ("/status", json!("active")),
            ("/status", json!("attention")),
            ("/amount", json!(13392100.0)),
            ("/customer/customer_code", json!("CUS_other")),
            ("/customer/integration", json!(124)),
            ("/authorization/authorization_code", json!("AUTH_other")),
            ("/plan/plan_code", json!("PLN_other")),
            ("/plan/currency", json!("USD")),
            ("/plan/domain", json!("live")),
        ] {
            let mut changed = value.clone();
            let (parent, key) = pointer.rsplit_once('/').unwrap_or(("", pointer));
            changed.pointer_mut(parent).unwrap_or(&mut Value::Null)[key] = bad;
            assert!(
                validate(&changed, &plan, 123, "SUB_original", "CUS_original", &sha).is_err(),
                "{pointer}"
            );
        }
    }
}
