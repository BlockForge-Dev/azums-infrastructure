//! Separate fixture infrastructure receivables; never a customer-principal ledger.
use super::{billing_model as model, *};
use db::postgres::PgRow;
use serde::{Deserialize, Serialize};

pub(super) fn encoded<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
pub(super) fn money(s: &str) -> Result<u128> {
    model::amount(s).ok_or_else(|| bad("canonical bounded currency minor units required"))
}
pub(super) fn note(s: &str) -> Result<()> {
    if s.is_empty() || s.len() > 240 || s.trim() != s || !s.bytes().all(|b| (32..=126).contains(&b))
    {
        return Err(bad("bounded printable reason required"));
    }
    Ok(())
}
pub(super) fn key(h: &HeaderMap) -> Result<String> {
    h.get("idempotency-key")
        .and_then(|s| s.to_str().ok())
        .filter(|s| {
            (8..=80).contains(&s.len())
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .map(crypto::hash)
        .ok_or_else(|| bad("safe Idempotency-Key required"))
}
pub(super) fn manage(a: &signers::Actor<'_>) -> Result<()> {
    if a.key.is_some() || !matches!(a.role, "owner" | "admin" | "finance") {
        return Err(denied(
            "owner/admin/finance MFA human required for billing changes",
        ));
    }
    Ok(())
}
pub(super) async fn clock(c: &mut PgConnection) -> Result<(i64, i64, i64)> {
    Ok(db::query_as("SELECT (extract(epoch FROM clock_timestamp())*1000)::bigint,(extract(epoch FROM date_trunc('month',clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC')*1000)::bigint,(extract(epoch FROM (date_trunc('month',clock_timestamp() AT TIME ZONE 'UTC')+interval '1 month') AT TIME ZONE 'UTC')*1000)::bigint").fetch_one(c).await?)
}
pub(super) async fn ensure(c: &mut PgConnection, org: Uuid, env: &str) -> Result<()> {
    db::query("INSERT INTO billing_accounts(organization_id,environment) VALUES($1,$2) ON CONFLICT DO NOTHING").bind(org).bind(env).execute(&mut *c).await?;
    let p = model::policy("sandbox_free_v1", "fixture_tax_zero_v1").ok_or_else(internal)?;
    let raw = encoded(&p)?;
    db::query("INSERT INTO billing_subscriptions(id,organization_id,revision,effective_at,price_version,tax_version,document,document_sha256) SELECT $1,$2,0,date_trunc('month',clock_timestamp() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC',$3,$4,$5,$6 WHERE NOT EXISTS(SELECT 1 FROM billing_subscriptions WHERE organization_id=$2)").bind(Uuid::new_v4()).bind(org).bind(&p.price_version).bind(&p.tax_version).bind(&raw).bind(crypto::hash(&raw)).execute(c).await?;
    Ok(())
}
pub(super) async fn subscription(
    c: &mut PgConnection,
    org: Uuid,
    at: i64,
) -> Result<(Uuid, model::Policy)> {
    let r=db::query("SELECT id,document FROM billing_subscriptions WHERE organization_id=$1 AND effective_at<=to_timestamp($2::double precision/1000) ORDER BY revision DESC LIMIT 1").bind(org).bind(at).fetch_one(c).await?;
    Ok((
        r.try_get("id")?,
        serde_json::from_str(&r.try_get::<String, _>("document")?).map_err(|_| internal())?,
    ))
}
pub(super) async fn event(
    c: &mut PgConnection,
    org: Uuid,
    id: Uuid,
    kind: &str,
    doc: Value,
) -> Result<()> {
    let raw = encoded(&doc)?;
    db::query("INSERT INTO billing_events(id,organization_id,subject_id,event_type,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(Uuid::new_v4()).bind(org).bind(id).bind(kind).bind(&raw).bind(crypto::hash(&raw)).execute(c).await?;
    Ok(())
}
pub(super) async fn invoice_row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<PgRow> {
    db::query("SELECT *,total_minor::text AS total_text,tax_minor::text AS tax_text FROM billing_invoices WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_optional(c).await?.ok_or_else(missing)
}
pub(super) async fn balance(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<i128> {
    let s:String=db::query_scalar("SELECT COALESCE(sum(CASE WHEN e.direction='DEBIT' THEN e.amount_minor ELSE -e.amount_minor END),0)::text FROM billing_ledger_entries e JOIN billing_journals j ON j.organization_id=e.organization_id AND j.id=e.journal_id WHERE j.organization_id=$1 AND j.invoice_id=$2 AND e.account='accounts_receivable'").bind(org).bind(id).fetch_one(c).await?;
    s.parse().map_err(|_| internal())
}
pub(super) async fn journal(
    c: &mut PgConnection,
    org: Uuid,
    invoice: Uuid,
    kind: &str,
    source: Uuid,
    entries: &[(&str, &str, u128)],
) -> Result<()> {
    let id = Uuid::new_v4();
    let mut debits = 0u128;
    let mut credits = 0u128;
    for (_, d, n) in entries {
        if *d == "DEBIT" {
            debits = debits.checked_add(*n).ok_or_else(internal)?;
        } else {
            credits = credits.checked_add(*n).ok_or_else(internal)?;
        }
    }
    if entries.len() < 2 || debits != credits {
        return Err(internal());
    }
    db::query("INSERT INTO billing_journals(id,organization_id,invoice_id,source_kind,source_id,currency) VALUES($1,$2,$3,$4,$5,'USD')").bind(id).bind(org).bind(invoice).bind(kind).bind(source).execute(&mut *c).await?;
    for (account, direction, n) in entries {
        db::query("INSERT INTO billing_ledger_entries(id,organization_id,journal_id,account,direction,amount_minor) VALUES($1,$2,$3,$4,$5,$6::text::numeric)").bind(Uuid::new_v4()).bind(org).bind(id).bind(account).bind(direction).bind(n.to_string()).execute(&mut *c).await?;
    }
    Ok(())
}
pub(super) async fn dunning(c: &mut PgConnection, org: Uuid) -> Result<String> {
    let state:String=db::query_scalar("SELECT CASE WHEN EXISTS(SELECT 1 FROM billing_invoices i WHERE i.organization_id=$1 AND i.state='OPEN_FIXTURE' AND i.grace_until<clock_timestamp()) THEN 'OVERDUE' WHEN EXISTS(SELECT 1 FROM billing_invoices i WHERE i.organization_id=$1 AND i.state='OPEN_FIXTURE' AND i.due_at<clock_timestamp()) THEN 'GRACE' ELSE 'ACTIVE' END::text").bind(org).fetch_one(&mut *c).await?;
    let old: String =
        db::query_scalar("SELECT dunning_state FROM billing_accounts WHERE organization_id=$1")
            .bind(org)
            .fetch_one(&mut *c)
            .await?;
    if old != state {
        db::query("UPDATE billing_accounts SET dunning_state=$1 WHERE organization_id=$2")
            .bind(&state)
            .bind(org)
            .execute(&mut *c)
            .await?;
        event(
            c,
            org,
            org,
            "billing.dunning",
            json!({"from":old,"to":state,"recovery_and_exports_available":true}),
        )
        .await?;
    }
    Ok(state)
}
pub(super) async fn invoice_view(c: &mut PgConnection, r: &PgRow) -> Result<Value> {
    let org = r.try_get("organization_id")?;
    let id = r.try_get("id")?;
    let notes=db::query("SELECT id,document,document_sha256 FROM billing_credit_notes WHERE organization_id=$1 AND invoice_id=$2 ORDER BY created_at,id").bind(org).bind(id).fetch_all(&mut *c).await?;
    let mut credits = vec![];
    for n in notes {
        credits.push(json!({"id":n.try_get::<Uuid,_>("id")?,"document":n.try_get::<String,_>("document")?,"document_sha256":n.try_get::<String,_>("document_sha256")?}));
    }
    let times:(i64,i64)=db::query_as("SELECT (extract(epoch FROM due_at)*1000)::bigint,(extract(epoch FROM grace_until)*1000)::bigint FROM billing_invoices WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *c).await?;
    let events=db::query("SELECT id,document,document_sha256,signature FROM billing_provider_events WHERE organization_id=$1 AND invoice_id=$2 ORDER BY received_at,id LIMIT 1001").bind(org).bind(id).fetch_all(&mut *c).await?;
    if events.len() > 1000 {
        return Err(bad(
            "complete provider evidence exceeds invoice export bound",
        ));
    }
    let mut provider_events = vec![];
    for e in events {
        provider_events.push(json!({"id":e.try_get::<Uuid,_>("id")?,"document":e.try_get::<String,_>("document")?,"document_sha256":e.try_get::<String,_>("document_sha256")?,"signature":e.try_get::<String,_>("signature")?}));
    }
    let attempts=db::query("SELECT id,state,dispatches,request_sha256,request_document FROM billing_collection_attempts WHERE organization_id=$1 AND invoice_id=$2 ORDER BY created_at").bind(org).bind(id).fetch_all(&mut *c).await?;
    let mut a = vec![];
    for n in attempts {
        a.push(json!({"id":n.try_get::<Uuid,_>("id")?,"state":n.try_get::<String,_>("state")?,"dispatches":n.try_get::<i32,_>("dispatches")?,"request_sha256":n.try_get::<String,_>("request_sha256")?,"request_document":n.try_get::<String,_>("request_document")?}));
    }
    Ok(
        json!({"id":id,"state":r.try_get::<String,_>("state")?,"revision":r.try_get::<i64,_>("revision")?,"document":r.try_get::<String,_>("document")?,"document_sha256":r.try_get::<String,_>("document_sha256")?,"outstanding_minor":balance(c,org,id).await?.to_string(),"credit_notes":credits,"collection_attempts":a,"provider_events":provider_events,"due_at_ms":times.0,"grace_until_ms":times.1,"actual_provider_payment_verified":false,"production_invoice":false,"customer_principal_used":false}),
    )
}
pub(super) async fn preview(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    month: Option<i64>,
) -> Result<Value> {
    super::billing_meter::sync(c, a.org, a.environment).await?;
    let (current, current_start, current_end) = clock(c).await?;
    let (start, end) = if let Some(month) = month {
        if month < 0 || month > current_start {
            return Err(bad("past or current UTC month required"));
        }
        let(start,end):(i64,i64)=db::query_as("SELECT (extract(epoch FROM date_trunc('month',to_timestamp($1::double precision/1000) AT TIME ZONE 'UTC') AT TIME ZONE 'UTC')*1000)::bigint,(extract(epoch FROM (date_trunc('month',to_timestamp($1::double precision/1000) AT TIME ZONE 'UTC')+interval '1 month') AT TIME ZONE 'UTC')*1000)::bigint").bind(month).fetch_one(&mut *c).await?;
        if start != month || month > current_start || month < 0 {
            return Err(bad("past or current UTC calendar month anchor required"));
        }
        (start, end)
    } else {
        (current_start, current_end)
    };
    let now = current.min(end);
    let rows=db::query("SELECT s.id,s.document,(extract(epoch FROM GREATEST(s.effective_at,to_timestamp($2::double precision/1000)))*1000)::bigint AS begins,(extract(epoch FROM LEAST(COALESCE((SELECT min(z.effective_at) FROM billing_subscriptions z WHERE z.organization_id=s.organization_id AND z.revision>s.revision),to_timestamp($3::double precision/1000)),to_timestamp($3::double precision/1000)))*1000)::bigint AS ends FROM billing_subscriptions s WHERE s.organization_id=$1 AND s.effective_at<to_timestamp($3::double precision/1000) ORDER BY s.revision LIMIT 2001").bind(a.org).bind(start).bind(now).fetch_all(&mut *c).await?;
    if rows.len() > 2000 {
        return Err(bad("complete subscription timeline exceeds bound"));
    }
    struct Accrual {
        anchor: Uuid,
        policy: model::Policy,
        segments: Vec<Value>,
        durations: Vec<u128>,
        begins: i64,
        ends: i64,
    }
    let mut buckets = std::collections::BTreeMap::new();
    for r in rows {
        let id: Uuid = r.try_get("id")?;
        let policy: model::Policy =
            serde_json::from_str(&r.try_get::<String, _>("document")?).map_err(|_| internal())?;
        let begins: i64 = r.try_get("begins")?;
        let ends: i64 = r.try_get("ends")?;
        if ends <= begins {
            continue;
        }
        let key = (policy.price_version.clone(), policy.tax_version.clone());
        let v = buckets.entry(key).or_insert_with(|| Accrual {
            anchor: id,
            policy,
            segments: vec![],
            durations: vec![],
            begins,
            ends,
        });
        v.segments
            .push(json!({"subscription_id":id,"start_ms":begins,"end_ms":ends}));
        v.durations.push((ends - begins) as u128);
        v.ends = ends;
    }
    let mut lines = vec![];
    for (_, bucket) in buckets {
        let id = bucket.anchor;
        let p = bucket.policy;
        let begins = bucket.begins;
        let ends = bucket.ends;
        let duration_ms: u128 = bucket.durations.iter().sum();
        let gross = model::prorate(
            money(&p.base_minor)?,
            &bucket.durations,
            (end - start) as u128,
        )
        .ok_or_else(internal)?;
        let (discount, tax, _) =
            model::line(gross, p.discount_bps, p.tax_bps).ok_or_else(internal)?;
        let b=db::query("SELECT COALESCE(sum((x->>'gross_minor')::numeric),0)::text AS gross,COALESCE(sum((x->>'discount_minor')::numeric),0)::text AS discount,COALESCE(sum((x->>'tax_minor')::numeric),0)::text AS tax FROM billing_invoices i CROSS JOIN LATERAL jsonb_array_elements(i.document::jsonb->'lines') x WHERE i.organization_id=$1 AND i.month_start=$2 AND x->>'kind'='subscription' AND x->>'price_version'=$3 AND x->>'tax_version'=$4").bind(a.org).bind(start).bind(&p.price_version).bind(&p.tax_version).fetch_one(&mut *c).await?;
        let g = gross
            .checked_sub(money(&b.try_get::<String, _>("gross")?)?)
            .ok_or_else(internal)?;
        let d = discount
            .checked_sub(money(&b.try_get::<String, _>("discount")?)?)
            .ok_or_else(internal)?;
        let t = tax
            .checked_sub(money(&b.try_get::<String, _>("tax")?)?)
            .ok_or_else(internal)?;
        if g > 0 {
            lines.push(json!({"kind":"subscription","subscription_id":id,"source_kind":"subscription_policy_accrual","source_id":id,"price_version":p.price_version,"tax_version":p.tax_version,"quantity":"1","unit_minor":p.base_minor,"gross_minor":g.to_string(),"discount_minor":d.to_string(),"tax_minor":t.to_string(),"total_minor":(g-d+t).to_string(),"proration":{"start_ms":begins,"end_ms":ends,"month_duration_ms":end-start,"duration_ms":duration_ms,"segments":bucket.segments},"policy":p}));
        }
    }
    let rows=db::query("SELECT u.id,u.document,u.document_sha256 FROM billing_usage_events u WHERE u.organization_id=$1 AND u.month_start=$2 AND NOT EXISTS(SELECT 1 FROM billing_invoice_usage x WHERE x.organization_id=u.organization_id AND x.usage_id=u.id) ORDER BY u.ordinal LIMIT 2001").bind(a.org).bind(start).fetch_all(&mut *c).await?;
    if rows.len() > 2000 {
        return Err(bad(
            "complete test invoice exceeds 2000 unique usage lines; no truncation",
        ));
    }
    for r in rows {
        let v: Value =
            serde_json::from_str(&r.try_get::<String, _>("document")?).map_err(|_| internal())?;
        let p: model::Policy =
            serde_json::from_value(v["policy"].clone()).map_err(|_| internal())?;
        let gross = money(v["unit_minor"].as_str().ok_or_else(internal)?)?
            * u128::from(v["included_quantity"] != 1);
        let (d, t, total) = model::line(gross, p.discount_bps, p.tax_bps).ok_or_else(internal)?;
        lines.push(json!({"kind":"usage","usage_event_id":r.try_get::<Uuid,_>("id")?,"usage_sha256":r.try_get::<String,_>("document_sha256")?,"subscription_id":v["subscription_id"],"source_kind":v["source_kind"],"source_id":v["source_id"],"meter":v["meter"],"source":v["source"],"price_version":p.price_version,"tax_version":p.tax_version,"quantity":"1","included_quantity":v["included_quantity"],"unit_minor":v["unit_minor"],"gross_minor":gross.to_string(),"discount_minor":d.to_string(),"tax_minor":t.to_string(),"total_minor":total.to_string(),"policy":p}));
    }
    let mut gross = 0u128;
    let mut discount = 0u128;
    let mut tax = 0u128;
    let mut total = 0u128;
    for l in &lines {
        gross = gross
            .checked_add(money(l["gross_minor"].as_str().ok_or_else(internal)?)?)
            .ok_or_else(internal)?;
        discount = discount
            .checked_add(money(l["discount_minor"].as_str().ok_or_else(internal)?)?)
            .ok_or_else(internal)?;
        tax = tax
            .checked_add(money(l["tax_minor"].as_str().ok_or_else(internal)?)?)
            .ok_or_else(internal)?;
        total = total
            .checked_add(money(l["total_minor"].as_str().ok_or_else(internal)?)?)
            .ok_or_else(internal)?;
    }
    if total > model::LIMIT {
        return Err(bad("invoice currency bound exceeded"));
    }
    Ok(
        json!({"protocol":"azums-fixture-invoice-v1","environment":a.environment,"organization_id":a.org,"currency":"USD","currency_exponent":2,"month_start_ms":start,"month_end_ms":end,"as_of_ms":now,"lines":lines,"gross_minor":gross.to_string(),"discount_minor":discount.to_string(),"tax_minor":tax.to_string(),"total_minor":total.to_string(),"pass_through_minor":"0","network_cost_conversion":"NOT_APPROVED","pricing_status":"ILLUSTRATIVE_FIXTURE_ONLY","production_invoice":false,"customer_principal_used":false,"finance_approved":false}),
    )
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Change {
    expected_revision: i64,
    price_version: String,
    tax_version: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Close {
    expected_revision: i64,
    month_start_ms: Option<i64>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Credit {
    expected_revision: i64,
    amount_minor: String,
    tax_minor: String,
    reason: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replay {
    usage_event_id: Uuid,
    replay_count: i32,
}
pub(super) async fn route(
    c: &mut PgConnection,
    config: &Config,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    ensure(c, a.org, a.environment).await?;
    if rest == ["billing", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"fixture_infrastructure_billing","currency":"USD","currency_exponent":2,"canonical_product_meters":model::METERS,"authenticated_fixture_psp":true,"production_invoices":false,"actual_provider_connected":false,"customer_principal_used":false,"finance_approved":false,"recovery_and_exports_during_delinquency":true}),
        ));
    }
    if rest == ["billing", "catalog"] && method == Method::GET {
        let plans: Vec<_> = [
            "sandbox_free_v1",
            "fixture_standard_v1",
            "fixture_standard_v2",
        ]
        .iter()
        .filter_map(|p| model::policy(p, "fixture_tax_zero_v1"))
        .collect();
        return Ok(ok(
            json!({"catalog_version":"fixture-billing-v1","plans":plans,"tax_versions":["fixture_tax_zero_v1","fixture_tax_750_v1"],"commercial_prices_approved":false,"allowance_policy":"First priced recognition locks each meter allowance for the UTC month; free informational events do not consume it. Plan changes never reset admission counts or this allowance.","pass_through_policy":"Raw modeled native costs retained separately; no unapproved FX conversion or deduction from token principal."}),
        ));
    }
    if rest == ["billing", "subscription"] {
        if method == Method::PUT {
            manage(&a)?;
            let v: Change = parse(body.clone())?;
            let revision: i64 =
                db::query_scalar("SELECT revision FROM billing_accounts WHERE organization_id=$1")
                    .bind(a.org)
                    .fetch_one(&mut *c)
                    .await?;
            if revision != v.expected_revision {
                return Err(conflict("subscription changed"));
            }
            let p = model::policy(&v.price_version, &v.tax_version)
                .ok_or_else(|| bad("known fixture price/tax versions required"))?;
            let raw = encoded(&p)?;
            let id = Uuid::new_v4();
            db::query("INSERT INTO billing_subscriptions(id,organization_id,revision,price_version,tax_version,document,document_sha256,created_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(id).bind(a.org).bind(revision+1).bind(p.price_version).bind(p.tax_version).bind(&raw).bind(crypto::hash(&raw)).bind(a.user).bind(a.request).execute(&mut *c).await?;
            db::query("UPDATE billing_accounts SET revision=revision+1 WHERE organization_id=$1")
                .bind(a.org)
                .execute(&mut *c)
                .await?;
            event(
                c,
                a.org,
                id,
                "billing.subscription_changed",
                json!({"actor_id":a.user,"request_id":a.request,"revision":revision+1}),
            )
            .await?;
        }
        if method == Method::GET || method == Method::PUT {
            let (now, start, _) = clock(c).await?;
            let (id, p) = subscription(c, a.org, now).await?;
            let revision: i64 =
                db::query_scalar("SELECT revision FROM billing_accounts WHERE organization_id=$1")
                    .bind(a.org)
                    .fetch_one(&mut *c)
                    .await?;
            let used:i64=db::query_scalar("SELECT count(*) FROM billing_admissions WHERE organization_id=$1 AND month_start=$2").bind(a.org).bind(start).fetch_one(&mut *c).await?;
            return Ok(ok(
                json!({"subscription_id":id,"revision":revision,"policy":p,"month_start_ms":start,"admitted_new_intents":used,"dunning_state":dunning(c,a.org).await?,"production_eligible":false}),
            ));
        }
    }
    if rest == ["billing", "reconcile"] && method == Method::POST {
        manage(&a)?;
        let _: Empty = parse(body)?;
        let inserted = super::billing_meter::sync(c, a.org, a.environment).await?;
        return Ok(ok(
            json!({"new_usage_events":inserted,"dunning_state":dunning(c,a.org).await?}),
        ));
    }
    if rest == ["billing", "replay"] && method == Method::POST {
        manage(&a)?;
        let v: Replay = parse(body)?;
        if !(1..=10000).contains(&v.replay_count) {
            return Err(bad("bounded replay count required"));
        }
        let inserted=db::query("INSERT INTO billing_usage_events(id,organization_id,environment,meter,source_kind,source_id,source_at,month_start,subscription_id,quantity,included_quantity,document,document_sha256) SELECT u.id,u.organization_id,u.environment,u.meter,u.source_kind,u.source_id,u.source_at,u.month_start,u.subscription_id,u.quantity,u.included_quantity,u.document,u.document_sha256 FROM billing_usage_events u CROSS JOIN generate_series(1,$3) WHERE u.organization_id=$1 AND u.id=$2 ON CONFLICT DO NOTHING").bind(a.org).bind(v.usage_event_id).bind(v.replay_count).execute(&mut *c).await?.rows_affected();
        let exists: bool = db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM billing_usage_events WHERE organization_id=$1 AND id=$2)",
        )
        .bind(a.org)
        .bind(v.usage_event_id)
        .fetch_one(&mut *c)
        .await?;
        if !exists {
            return Err(missing());
        }
        return Ok(ok(
            json!({"replayed":v.replay_count,"inserted":inserted,"original_identity_retained":true}),
        ));
    }
    if rest.len() == 3 && rest[..2] == ["billing", "preview"] && method == Method::GET {
        let month = rest[2]
            .parse::<i64>()
            .map_err(|_| bad("UTC month anchor required"))?;
        return Ok(ok(json!({"preview":preview(c,&a,Some(month)).await?})));
    }
    if rest == ["billing", "preview"] && method == Method::GET {
        return Ok(ok(json!({"preview":preview(c,&a,None).await?})));
    }
    if rest == ["billing", "invoices"] && method == Method::POST {
        manage(&a)?;
        let v: Close = parse(body)?;
        let hash = key(headers)?;
        let digest = crypto::hash(&encoded(&v)?);
        if let Some(r)=db::query("SELECT *,total_minor::text AS total_text,tax_minor::text AS tax_text FROM billing_invoices WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&hash).fetch_optional(&mut *c).await?{if r.try_get::<String,_>("input_sha256")?!=digest{return Err(conflict("invoice key binds another request"));}return Ok(ok(json!({"invoice":invoice_view(c,&r).await?,"replayed":true})));}
        let revision: i64 =
            db::query_scalar("SELECT revision FROM billing_accounts WHERE organization_id=$1")
                .bind(a.org)
                .fetch_one(&mut *c)
                .await?;
        if revision != v.expected_revision {
            return Err(conflict("subscription changed"));
        }
        let mut doc = preview(c, &a, v.month_start_ms).await?;
        let id = Uuid::new_v4();
        doc["invoice_id"] = json!(id);
        let total = money(doc["total_minor"].as_str().ok_or_else(internal)?)?;
        let tax = money(doc["tax_minor"].as_str().ok_or_else(internal)?)?;
        let raw = encoded(&doc)?;
        db::query("INSERT INTO billing_invoices(id,organization_id,environment,idempotency_hash,input_sha256,month_start,document,document_sha256,total_minor,tax_minor,currency,due_at,grace_until,state,created_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::text::numeric,$10::text::numeric,'USD',clock_timestamp(),clock_timestamp()+interval '5 seconds',$11,$12,$13)").bind(id).bind(a.org).bind(a.environment).bind(hash).bind(digest).bind(doc["month_start_ms"].as_i64().ok_or_else(internal)?).bind(&raw).bind(crypto::hash(&raw)).bind(total.to_string()).bind(tax.to_string()).bind(if total==0{"NO_PAYMENT_DUE"}else{"OPEN_FIXTURE"}).bind(a.user).bind(a.request).execute(&mut *c).await?;
        for l in doc["lines"].as_array().ok_or_else(internal)? {
            if let Some(u) = l["usage_event_id"].as_str() {
                db::query("INSERT INTO billing_invoice_usage(organization_id,invoice_id,usage_id) VALUES($1,$2,$3)").bind(a.org).bind(id).bind(uid(u)?).execute(&mut *c).await?;
            }
        }
        journal(
            c,
            a.org,
            id,
            "invoice",
            id,
            &[
                ("accounts_receivable", "DEBIT", total),
                ("product_revenue", "CREDIT", total - tax),
                ("tax_payable", "CREDIT", tax),
            ],
        )
        .await?;
        event(
            c,
            a.org,
            id,
            "billing.invoice_issued",
            json!({"document_sha256":crypto::hash(&raw),"actor_id":a.user,"test_invoice":true}),
        )
        .await?;
        let issued = invoice_row(c, a.org, id).await?;
        return Ok(created(
            json!({"invoice":invoice_view(c,&issued).await?,"replayed":false}),
        ));
    }
    if rest.len() >= 3 && rest[..2] == ["billing", "invoices"] {
        let id = uid(rest[2])?;
        let r = invoice_row(c, a.org, id).await?;
        if method == Method::GET && rest.len() == 3 {
            return Ok(ok(json!({"invoice":invoice_view(c,&r).await?})));
        }
        if method == Method::POST && rest.len() == 4 && rest[3] == "disputes" {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Dispute {
                expected_revision: i64,
                reason: String,
                resolved: bool,
            }
            manage(&a)?;
            let v: Dispute = parse(body)?;
            note(&v.reason)?;
            if r.try_get::<i64, _>("revision")? != v.expected_revision {
                return Err(conflict("invoice changed"));
            }
            db::query("UPDATE billing_invoices SET revision=revision+1 WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(&mut *c).await?;
            event(c,a.org,id,"billing.dispute",json!({"reason":v.reason,"resolved":v.resolved,"actor_id":a.user,"balance_changed":false})).await?;
            let r = invoice_row(c, a.org, id).await?;
            return Ok(ok(json!({"invoice":invoice_view(c,&r).await?})));
        }
        if method == Method::POST && rest.len() == 4 && rest[3] == "credits" {
            manage(&a)?;
            let v: Credit = parse(body)?;
            note(&v.reason)?;
            let hash = key(headers)?;
            let input = crypto::hash(&encoded(&v)?);
            if let Some(p)=db::query("SELECT invoice_id,input_sha256,document FROM billing_credit_notes WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&hash).fetch_optional(&mut *c).await?{if p.try_get::<Uuid,_>("invoice_id")?!=id||p.try_get::<String,_>("input_sha256")?!=input{return Err(conflict("credit key conflict"));}return Ok(ok(json!({"credit_note":serde_json::from_str::<Value>(&p.try_get::<String,_>("document")?).map_err(|_|internal())?,"replayed":true})));}
            if r.try_get::<i64, _>("revision")? != v.expected_revision {
                return Err(conflict("invoice changed"));
            }
            let active:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM billing_collection_attempts WHERE organization_id=$1 AND invoice_id=$2 AND state IN ('QUEUED','DISPATCHING','UNKNOWN'))").bind(a.org).bind(id).fetch_one(&mut *c).await?;
            if active {
                return Err(conflict(
                    "retain original uncertain collection before crediting this invoice",
                ));
            }
            let amount = money(&v.amount_minor)?;
            let tax = money(&v.tax_minor)?;
            let credited=db::query("SELECT COALESCE(sum(amount_minor),0)::text AS amount,COALESCE(sum(tax_minor),0)::text AS tax FROM billing_credit_notes WHERE organization_id=$1 AND invoice_id=$2").bind(a.org).bind(id).fetch_one(&mut *c).await?;
            let max = money(&r.try_get::<String, _>("total_text")?)?
                .checked_sub(money(&credited.try_get::<String, _>("amount")?)?)
                .ok_or_else(internal)?;
            let maxtax = money(&r.try_get::<String, _>("tax_text")?)?
                .checked_sub(money(&credited.try_get::<String, _>("tax")?)?)
                .ok_or_else(internal)?;
            if amount == 0
                || amount > max
                || tax > amount
                || tax > maxtax
                || amount - tax > max - maxtax
            {
                return Err(bad(
                    "credit must preserve original invoice net and tax bounds",
                ));
            }
            let cid = Uuid::new_v4();
            let doc = json!({"id":cid,"invoice_id":id,"invoice_sha256":r.try_get::<String,_>("document_sha256")?,"amount_minor":v.amount_minor,"tax_minor":v.tax_minor,"currency":"USD","reason":v.reason,"actor_id":a.user,"customer_principal_refunded":false,"production_credit":false});
            let raw = encoded(&doc)?;
            db::query("INSERT INTO billing_credit_notes(id,organization_id,invoice_id,idempotency_hash,input_sha256,amount_minor,tax_minor,document,document_sha256,created_by) VALUES($1,$2,$3,$4,$5,$6::text::numeric,$7::text::numeric,$8,$9,$10)").bind(cid).bind(a.org).bind(id).bind(hash).bind(input).bind(amount.to_string()).bind(tax.to_string()).bind(&raw).bind(crypto::hash(&raw)).bind(a.user).execute(&mut *c).await?;
            journal(
                c,
                a.org,
                id,
                "credit_note",
                cid,
                &[
                    ("product_revenue", "DEBIT", amount - tax),
                    ("tax_payable", "DEBIT", tax),
                    ("accounts_receivable", "CREDIT", amount),
                ],
            )
            .await?;
            let due = balance(c, a.org, id).await?;
            db::query("UPDATE billing_invoices SET revision=revision+1,state=CASE WHEN state='PAID_FIXTURE' THEN state WHEN $1 THEN 'CREDITED_FIXTURE' ELSE state END WHERE organization_id=$2 AND id=$3").bind(due<=0).bind(a.org).bind(id).execute(&mut *c).await?;
            event(c, a.org, id, "billing.credit_created", doc.clone()).await?;
            return Ok(created(json!({"credit_note":doc,"replayed":false})));
        }
        if rest.len() == 4 && rest[3] == "collections" && method == Method::POST {
            return super::billing_psp::collect(c, config, &a, &r, headers, body).await;
        }
    }
    if rest.len() == 4
        && rest[..2] == ["billing", "collections"]
        && rest[3] == "lookup"
        && method == Method::POST
    {
        manage(&a)?;
        let _: Empty = parse(body)?;
        return super::billing_psp::lookup(c, &a, uid(rest[2])?).await;
    }
    if rest == ["billing", "exports"] && method == Method::GET {
        let rows:Vec<String>=db::query_scalar("SELECT document FROM billing_usage_events WHERE organization_id=$1 ORDER BY ordinal LIMIT 2001").bind(a.org).fetch_all(&mut *c).await?;
        if rows.len() > 2000 {
            return Err(bad("complete usage export exceeds bound"));
        }
        let mut usage="meter,source_kind,source_id,source_at_ms,quantity,included_quantity,unit_minor,price_version,tax_version\r\n".to_owned();
        for raw in rows {
            let v: Value = serde_json::from_str(&raw).map_err(|_| internal())?;
            let values = vec![
                v["meter"].as_str().unwrap_or_default().to_owned(),
                v["source_kind"].as_str().unwrap_or_default().to_owned(),
                v["source_id"].as_str().unwrap_or_default().to_owned(),
                v["source_at_ms"].to_string(),
                v["quantity"].to_string(),
                v["included_quantity"].to_string(),
                v["unit_minor"].as_str().unwrap_or_default().to_owned(),
                v["policy"]["price_version"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                v["policy"]["tax_version"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            ];
            usage.push_str(&csv_row(&values));
        }
        let rows=db::query("SELECT j.id,j.invoice_id,j.source_kind,j.source_id,e.account,e.direction,e.amount_minor::text AS amount FROM billing_ledger_entries e JOIN billing_journals j ON j.organization_id=e.organization_id AND j.id=e.journal_id WHERE e.organization_id=$1 ORDER BY j.created_at,e.id LIMIT 5001").bind(a.org).fetch_all(&mut *c).await?;
        if rows.len() > 5000 {
            return Err(bad("complete ledger export exceeds bound"));
        }
        let mut ledger="journal_id,invoice_id,source_kind,source_id,currency,account,direction,amount_minor\r\n".to_owned();
        for r in rows {
            ledger.push_str(&csv_row(&[
                r.try_get::<Uuid, _>("id")?.to_string(),
                r.try_get::<Uuid, _>("invoice_id")?.to_string(),
                r.try_get("source_kind")?,
                r.try_get::<Uuid, _>("source_id")?.to_string(),
                "USD".into(),
                r.try_get("account")?,
                r.try_get("direction")?,
                r.try_get("amount")?,
            ]));
        }
        return Ok(ok(
            json!({"usage_sha256":crypto::hash(&usage),"ledger_sha256":crypto::hash(&ledger),"usage_csv":usage,"ledger_csv":ledger,"complete":true,"production_billing":false}),
        ));
    }
    if method == Method::GET && rest.len() == 2 {
        let (query, field) = match rest[1] {
            "invoices" => (
                "SELECT jsonb_build_object('id',id,'state',state,'revision',revision,'total_minor',total_minor::text,'document_sha256',document_sha256)::text FROM billing_invoices WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 201",
                "invoices",
            ),
            "usage" => (
                "SELECT jsonb_build_object('id',id,'ordinal',ordinal,'document',document,'document_sha256',document_sha256)::text FROM billing_usage_events WHERE organization_id=$1 ORDER BY ordinal LIMIT 2001",
                "usage",
            ),
            "costs" => (
                "SELECT jsonb_build_object('id',id,'document',document,'document_sha256',document_sha256)::text FROM billing_cost_events WHERE organization_id=$1 ORDER BY created_at,id LIMIT 2001",
                "costs",
            ),
            "ledger" => (
                "SELECT jsonb_build_object('id',e.id,'journal_id',e.journal_id,'invoice_id',j.invoice_id,'source_kind',j.source_kind,'source_id',j.source_id,'currency',j.currency,'account',e.account,'direction',e.direction,'amount_minor',e.amount_minor::text)::text FROM billing_ledger_entries e JOIN billing_journals j ON j.organization_id=e.organization_id AND j.id=e.journal_id WHERE e.organization_id=$1 ORDER BY j.created_at,e.id LIMIT 5001",
                "entries",
            ),
            "events" => (
                "SELECT jsonb_build_object('id',id,'subject_id',subject_id,'event_type',event_type,'document',document,'document_sha256',document_sha256)::text FROM billing_events WHERE organization_id=$1 ORDER BY created_at,id LIMIT 2001",
                "events",
            ),
            _ => return Err(missing()),
        };
        let rows: Vec<String> = db::query_scalar(query).bind(a.org).fetch_all(c).await?;
        let bound = if field == "invoices" {
            200
        } else if field == "entries" {
            5000
        } else {
            2000
        };
        if rows.len() > bound {
            return Err(bad("complete billing export exceeds bound; no truncation"));
        }
        let data: Vec<Value> = rows
            .iter()
            .map(|s| serde_json::from_str(s).map_err(|_| internal()))
            .collect::<Result<_>>()?;
        let mut out = json!({"complete":true,"production_billing":false});
        out[field] = json!(data);
        return Ok(ok(out));
    }
    Err(missing())
}

fn csv_row(values: &[String]) -> String {
    let cells: Vec<_> = values
        .iter()
        .map(|s| {
            let v = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
                format!("'{s}")
            } else {
                s.clone()
            };
            format!("\"{}\"", v.replace('"', "\"\""))
        })
        .collect();
    cells.join(",") + "\r\n"
}
