//! Deterministic internal risk dataset. Never an external vendor or AML clearance.
//! All entry, approval and dispatch calls hold the canonical organization lock.
use super::*;
use azums_signer::payout::Template;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Control {
    expected_revision: i64,
    enabled: bool,
    halted: bool,
    max_age_seconds: i64,
    allowed_country_codes: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Screen {
    subject_type: String,
    subject_ref: String,
    network_id: String,
    scenario: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    disposition: String,
    reason_code: String,
}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn outcome(scenario: &str) -> Result<&'static str> {
    match scenario {
        "low_risk" => Ok("clear_fixture"),
        "ambiguous" => Ok("review"),
        "sanctions_match" | "high_risk" => Ok("blocked"),
        "outage" | "timeout" | "malformed" => Ok("unavailable"),
        _ => Err(bad("unknown internal risk fixture scenario")),
    }
}
fn manage(a: &signers::Actor<'_>) -> Result<()> {
    if a.key.is_some() || !matches!(a.role, "owner" | "admin") {
        return Err(denied(
            "owner/admin MFA session required for risk management",
        ));
    }
    Ok(())
}
async fn control(c: &mut PgConnection, org: Uuid) -> Result<Value> {
    let raw: Option<String> = db::query_scalar(
        "SELECT to_jsonb(r)::text FROM fixture_risk_controls r WHERE organization_id=$1",
    )
    .bind(org)
    .fetch_optional(c)
    .await?;
    let mut v = raw.map(|s| serde_json::from_str::<Value>(&s).map_err(|_| internal())).transpose()?.unwrap_or(json!({"organization_id":org,"enabled":false,"halted":false,"revision":0,"max_age_seconds":3600,"allowed_country_codes":["NG"]}));
    v["mode"] = json!(if v["enabled"] == true {
        "azums_path_fixture_gated"
    } else {
        "monitor_only"
    });
    v["vendor_connected"] = json!(false);
    v["production_cleared"] = json!(false);
    Ok(v)
}
// Context binds screening to the current profile or signer/wallet authority.
async fn context(c: &mut PgConnection, org: Uuid, s: &Screen) -> Result<String> {
    match s.subject_type.as_str() {
        "merchant" if s.subject_ref == org.to_string() && s.network_id == "organization" => {
            let v: Option<String> = db::query_scalar("SELECT jsonb_build_array(o.profile_revision,o.country_code,o.current_submission_id,k.status)::text FROM organization_onboarding o LEFT JOIN iam_kyb_submissions k ON k.organization_id=o.organization_id AND k.id=o.current_submission_id WHERE o.organization_id=$1 AND o.country_code IS NOT NULL AND o.business_name IS NOT NULL").bind(org).fetch_optional(c).await?;
            v.ok_or_else(|| denied("declared merchant profile and jurisdiction required"))
        }
        "signer" => {
            let v: Option<String> = db::query_scalar("SELECT jsonb_build_array(id,revision,status)::text FROM signer_bindings WHERE organization_id=$1 AND id=$2 AND network_id=$3 AND status='connected'").bind(org).bind(uid(&s.subject_ref)?).bind(&s.network_id).fetch_optional(c).await?;
            v.ok_or_else(missing)
        }
        "wallet" => {
            let v: Option<String> = db::query_scalar("SELECT jsonb_build_array(w.id,w.binding_id,w.binding_revision,b.revision,w.state,b.status)::text FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND w.id=$2 AND w.network_id=$3 AND w.state='provisioned_fixture' AND b.status='connected' AND w.binding_revision=b.revision").bind(org).bind(uid(&s.subject_ref)?).bind(&s.network_id).fetch_optional(c).await?;
            v.ok_or_else(missing)
        }
        "recipient"
            if azums_signer::fixture_reference(&s.subject_ref, "fixture_wallet_")
                && matches!(s.network_id.as_str(), "solana-mainnet" | "base-mainnet") =>
        {
            Ok(encode(&json!([s.network_id, s.subject_ref]))?)
        }
        _ => Err(bad("bounded same-tenant risk subject required")),
    }
}
pub(super) async fn snapshot(
    c: &mut PgConnection,
    org: Uuid,
    wallet: Option<Uuid>,
    binding: Uuid,
    network: &str,
    recipient: Option<&str>,
) -> Result<Option<String>> {
    let ctl = control(c, org).await?;
    if ctl["halted"] == true {
        return Ok(None);
    }
    if ctl["enabled"] != true {
        return Ok(Some("monitor_only".into()));
    }
    let country: Option<String> = db::query_scalar(
        "SELECT country_code FROM organization_onboarding WHERE organization_id=$1",
    )
    .bind(org)
    .fetch_optional(&mut *c)
    .await?
    .flatten();
    if !country.is_some_and(|v| {
        ctl["allowed_country_codes"]
            .as_array()
            .is_some_and(|a| a.contains(&json!(v)))
    }) {
        return Ok(None);
    }
    let kyb: bool = db::query_scalar("SELECT EXISTS(SELECT 1 FROM organization_onboarding o JOIN iam_kyb_submissions k ON k.organization_id=o.organization_id AND k.id=o.current_submission_id WHERE o.organization_id=$1 AND k.profile_revision=o.profile_revision AND k.status='fixture_approved')").bind(org).fetch_one(&mut *c).await?;
    if !kyb {
        return Ok(None);
    }
    let mut cases = vec![];
    let mut subjects = vec![
        ("merchant", org.to_string(), "organization"),
        ("signer", binding.to_string(), network),
    ];
    if let (Some(wallet), Some(recipient)) = (wallet, recipient) {
        subjects.push(("wallet", wallet.to_string(), network));
        subjects.push(("recipient", recipient.to_owned(), network));
    }
    for (kind, reference, net) in subjects {
        let s = Screen {
            subject_type: kind.into(),
            subject_ref: reference,
            network_id: net.into(),
            scenario: String::new(),
        };
        let ctx = context(c, org, &s).await?;
        // A blocked signal is sticky, including across profile/binding revisions.
        let blocked: bool = db::query_scalar("SELECT EXISTS(SELECT 1 FROM fixture_risk_cases WHERE organization_id=$1 AND subject_type=$2 AND subject_ref=$3 AND network_id=$4 AND outcome='blocked')").bind(org).bind(kind).bind(&s.subject_ref).bind(net).fetch_one(&mut *c).await?;
        if blocked {
            return Ok(None);
        }
        let row = db::query("SELECT r.id,r.outcome,r.context,v.id AS review_id,v.disposition, r.created_at>clock_timestamp()-make_interval(secs=>$5::bigint::double precision) AS fresh FROM fixture_risk_cases r LEFT JOIN fixture_risk_reviews v ON v.organization_id=r.organization_id AND v.case_id=r.id WHERE r.organization_id=$1 AND r.subject_type=$2 AND r.subject_ref=$3 AND r.network_id=$4 ORDER BY r.sequence DESC LIMIT 1").bind(org).bind(kind).bind(&s.subject_ref).bind(net).bind(ctl["max_age_seconds"].as_i64().ok_or_else(internal)?).fetch_optional(&mut *c).await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let result: String = r.try_get("outcome")?;
        let reviewed: Option<String> = r.try_get("disposition")?;
        if !r.try_get::<bool, _>("fresh")?
            || r.try_get::<String, _>("context")? != ctx
            || !(result == "clear_fixture"
                || result == "review" && reviewed.as_deref() == Some("clear_fixture"))
        {
            return Ok(None);
        }
        cases.push(json!({"case_id":r.try_get::<Uuid,_>("id")?,"review_id":r.try_get::<Option<Uuid>,_>("review_id")?}));
    }
    Ok(Some(encode(
        &json!({"control_revision":ctl["revision"],"cases":cases}),
    )?))
}
pub(super) async fn wallet_permitted(
    c: &mut PgConnection,
    org: Uuid,
    binding: Uuid,
    network: &str,
) -> Result<bool> {
    Ok(snapshot(c, org, None, binding, network, None)
        .await?
        .is_some())
}
pub(super) async fn entry(
    c: &mut PgConnection,
    org: Uuid,
    wallet: Uuid,
    binding: Uuid,
    network: &str,
    recipient: &str,
) -> Result<()> {
    if snapshot(c, org, Some(wallet), binding, network, Some(recipient))
        .await?
        .is_none()
    {
        return Err(denied(
            "risk hold: fresh KYB, signer, wallet and recipient screening required",
        ));
    }
    Ok(())
}
pub(super) async fn authorize(c: &mut PgConnection, org: Uuid, t: &Template) -> Result<()> {
    let snap = snapshot(
        c,
        org,
        Some(t.wallet_id),
        t.binding_id,
        &t.network_id,
        Some(&t.recipient_reference),
    )
    .await?
    .ok_or_else(|| denied("risk hold before payout approval"))?;
    if snap == "monitor_only" {
        return Ok(());
    }
    db::query("INSERT INTO fixture_risk_authorizations(id,organization_id,payout_id,template_sha256,snapshot,snapshot_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(Uuid::new_v4()).bind(org).bind(t.payout_id).bind(crypto::hash(&encode(t)?)).bind(&snap).bind(crypto::hash(&snap)).execute(c).await?;
    Ok(())
}
pub(super) async fn permitted(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<bool> {
    let r = db::query("SELECT wallet_id,binding_id,network_id,recipient_reference,template FROM payouts WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *c).await?;
    let Some(snap) = snapshot(
        c,
        org,
        Some(r.try_get("wallet_id")?),
        r.try_get("binding_id")?,
        &r.try_get::<String, _>("network_id")?,
        Some(&r.try_get::<String, _>("recipient_reference")?),
    )
    .await?
    else {
        return Ok(false);
    };
    if snap == "monitor_only" {
        return Ok(true);
    }
    let raw: Option<String> = r.try_get("template")?;
    let Some(raw) = raw else {
        return Ok(false);
    };
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM fixture_risk_authorizations WHERE organization_id=$1 AND payout_id=$2 AND template_sha256=$3 AND snapshot=$4 AND snapshot_sha256=$5)").bind(org).bind(id).bind(crypto::hash(&raw)).bind(&snap).bind(crypto::hash(&snap)).fetch_one(c).await?)
}
pub(super) async fn route(
    c: &mut PgConnection,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("risk fixtures restricted to development"));
    }
    if rest == ["risk", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"internal_fixture_only","vendor_connected":false,"production_cleared":false,"native_signer_enforcement":false,"external_data_transfer":false,"outage_policy":"hold_no_override","sanctions_override":false,"reviewer_must_differ":true,"scenarios":["low_risk","ambiguous","sanctions_match","high_risk","outage","timeout","malformed"]}),
        ));
    }
    if rest == ["risk", "control"] {
        let old = control(c, a.org).await?;
        if method == Method::GET {
            return Ok(ok(json!({"control":old})));
        }
        if method == Method::PATCH {
            manage(&a)?;
            let v: Control = parse(body)?;
            if old["revision"] != v.expected_revision {
                return Err(conflict("risk control revision changed"));
            }
            if old["enabled"] == true && !v.enabled {
                return Err(denied("risk gate cannot be disabled"));
            }
            if !(10..=86400).contains(&v.max_age_seconds)
                || v.allowed_country_codes.is_empty()
                || v.allowed_country_codes.len() > 50
                || v.allowed_country_codes.iter().any(|v| {
                    !matches!(
                        v.as_str(),
                        "NG" | "US" | "GB" | "KE" | "GH" | "ZA" | "CA" | "DE" | "FR" | "SG" | "AE"
                    )
                })
            {
                return Err(bad("bounded freshness and explicit country codes required"));
            }
            db::query("INSERT INTO fixture_risk_controls(organization_id,enabled,halted,revision,max_age_seconds,allowed_country_codes) VALUES($1,$2,$3,1,$4,$5) ON CONFLICT(organization_id) DO UPDATE SET enabled=EXCLUDED.enabled,halted=EXCLUDED.halted,revision=fixture_risk_controls.revision+1,max_age_seconds=EXCLUDED.max_age_seconds,allowed_country_codes=EXCLUDED.allowed_country_codes").bind(a.org).bind(v.enabled).bind(v.halted).bind(v.max_age_seconds).bind(&v.allowed_country_codes).execute(&mut *c).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "risk.fixture_control_updated",
                a.org,
                a.request,
                json!({"configuration":v}),
            )
            .await?;
            return Ok(ok(json!({"control":control(c,a.org).await?})));
        }
    }
    if rest == ["risk", "screenings"] && method == Method::POST {
        manage(&a)?;
        let v: Screen = parse(body)?;
        let result = outcome(&v.scenario)?;
        let ctx = context(c, a.org, &v).await?;
        let id = Uuid::new_v4();
        // Least-data fixture adapter: only opaque subject hash, kind and network.
        let evidence = encode(
            &json!({"provider":"azums_internal_risk_dataset_v1","fixture_only":true,"vendor_verified":false,"request":{"subject_sha256":crypto::hash(&v.subject_ref),"subject_type":v.subject_type,"network_id":v.network_id},"scenario":v.scenario,"outcome":result,"source_ref":format!("fixture_risk_{id}")}),
        )?;
        db::query("INSERT INTO fixture_risk_cases(id,organization_id,environment,subject_type,subject_ref,network_id,context,scenario,outcome,evidence,evidence_sha256,created_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)").bind(id).bind(a.org).bind(a.environment).bind(v.subject_type).bind(v.subject_ref).bind(v.network_id).bind(ctx).bind(v.scenario).bind(result).bind(&evidence).bind(crypto::hash(&evidence)).bind(a.user).bind(a.request).execute(&mut *c).await?;
        audit(
            c,
            Some(a.org),
            a.user,
            "risk.fixture_screened",
            id,
            a.request,
            json!({"outcome":result,"evidence_sha256":crypto::hash(&evidence)}),
        )
        .await?;
        return Ok(created(
            json!({"case_id":id,"outcome":result,"fixture_only":true}),
        ));
    }
    if rest.len() == 4 && rest[1] == "cases" && rest[3] == "review" && method == Method::POST {
        if a.key.is_some() || !matches!(a.role, "owner" | "admin" | "approver") {
            return Err(denied("risk reviewer MFA session required"));
        }
        let id = uid(rest[2])?;
        let v: Review = parse(body)?;
        if !matches!(
            (v.disposition.as_str(), v.reason_code.as_str()),
            ("clear_fixture", "fixture_false_positive") | ("hold", "fixture_hold")
        ) {
            return Err(bad("bounded fixture review reason required"));
        }
        let r = db::query(
            "SELECT outcome,created_by FROM fixture_risk_cases WHERE organization_id=$1 AND id=$2",
        )
        .bind(a.org)
        .bind(id)
        .fetch_optional(&mut *c)
        .await?
        .ok_or_else(missing)?;
        if r.try_get::<String, _>("outcome")? != "review"
            || r.try_get::<Uuid, _>("created_by")? == a.user
        {
            return Err(denied(
                "only an independent reviewer can resolve ambiguous fixture results; blocked and unavailable results cannot be overridden",
            ));
        }
        let exists:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM fixture_risk_reviews WHERE organization_id=$1 AND case_id=$2)").bind(a.org).bind(id).fetch_one(&mut *c).await?;
        if exists {
            return Err(conflict("risk review already retained"));
        }
        db::query("INSERT INTO fixture_risk_reviews(id,organization_id,case_id,disposition,reason_code,reviewed_by,request_id) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(Uuid::new_v4()).bind(a.org).bind(id).bind(&v.disposition).bind(v.reason_code).bind(a.user).bind(a.request).execute(&mut *c).await?;
        audit(
            c,
            Some(a.org),
            a.user,
            "risk.fixture_reviewed",
            id,
            a.request,
            json!({"disposition":v.disposition}),
        )
        .await?;
        return Ok(ok(
            json!({"case_id":id,"disposition":v.disposition,"production_cleared":false}),
        ));
    }
    if method == Method::GET && rest.len() == 2 {
        let (table, key) = match rest[1] {
            "cases" => ("fixture_risk_cases", "cases"),
            "reviews" => ("fixture_risk_reviews", "reviews"),
            "authorizations" => ("fixture_risk_authorizations", "authorizations"),
            _ => return Err(missing()),
        };
        let rows:Vec<String>=db::query_scalar(&format!("SELECT to_jsonb(r)::text FROM {table} r WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 200")).bind(a.org).fetch_all(c).await?;
        let values: Vec<Value> = rows
            .into_iter()
            .map(|s| serde_json::from_str(&s).map_err(|_| internal()))
            .collect::<Result<_>>()?;
        return Ok(ok(json!({key:values,"limit":200,"fixture_only":true})));
    }
    Err(missing())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_adapter_never_clears_errors_or_sanctions() {
        for s in ["outage", "timeout", "malformed"] {
            assert_eq!(outcome(s).ok(), Some("unavailable"));
        }
        for s in ["sanctions_match", "high_risk"] {
            assert_eq!(outcome(s).ok(), Some("blocked"));
        }
        assert_eq!(outcome("ambiguous").ok(), Some("review"));
        assert!(outcome("vendor_clear").is_err());
    }
    #[test]
    fn callers_cannot_inject_vendor_verdict_or_personal_data() {
        for extra in ["outcome", "vendor_response", "passport", "private_key"] {
            let mut v = json!({"subject_type":"merchant","subject_ref":"test","network_id":"organization","scenario":"low_risk"});
            v[extra] = json!("injected");
            assert!(serde_json::from_value::<Screen>(v).is_err());
        }
    }
}
