//! Separate company fee liability for the opt-in Solana development path.
use super::*;
use azums_signer::payout::{Sponsorship, Template};
use serde::{Deserialize, Serialize};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    expected_revision: i64,
    halted: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    expected_revision: i64,
    assets: Vec<String>,
    daily_fee_budget_lamports: String,
    modeled_balance_lamports: String,
    low_water_lamports: String,
    fee_ceiling_lamports: u64,
    max_authorizations_per_minute: i64,
    authorization_ttl_seconds: i64,
    valid_for_seconds: i64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    payout_id: Uuid,
    expected_revision: i64,
    quote_scenario: String,
}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn public() -> Result<String> {
    let p = std::env::var("AZUMS_SPONSOR_PUBLIC_KEY_FILE").map_err(|_| internal())?;
    let value = std::fs::read_to_string(p)
        .map_err(|_| internal())?
        .trim()
        .to_owned();
    azums_signer::decode(&value, 32).map_err(bad)?;
    Ok(value)
}
async fn clock(c: &mut PgConnection) -> Result<i64> {
    Ok(
        db::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
            .fetch_one(c)
            .await?,
    )
}
async fn control(c: &mut PgConnection, o: Uuid) -> Result<(bool, i64)> {
    Ok(
        db::query_as("SELECT halted,revision FROM sponsor_controls WHERE organization_id=$1")
            .bind(o)
            .fetch_optional(c)
            .await?
            .unwrap_or((true, 0)),
    )
}
async fn latest(c: &mut PgConnection, o: Uuid) -> Result<Option<db::postgres::PgRow>> {
    Ok(db::query(
        "SELECT * FROM sponsor_policies WHERE organization_id=$1 ORDER BY revision DESC LIMIT 1",
    )
    .bind(o)
    .fetch_optional(c)
    .await?)
}
fn rules(p: &db::postgres::PgRow) -> Result<Policy> {
    let v: Value =
        serde_json::from_str(&p.try_get::<String, _>("document")?).map_err(|_| internal())?;
    serde_json::from_value(v["rules"].clone()).map_err(|_| internal())
}
fn native(v: &str) -> Result<u64> {
    let n = v
        .parse::<u64>()
        .map_err(|_| bad("bounded lamport string required"))?;
    if n.to_string() != v || n > 1_000_000_000_000 {
        return Err(bad("canonical fixture lamport allowance required"));
    }
    Ok(n)
}
async fn requested(c: &mut PgConnection, o: Uuid, p: Uuid) -> Result<Option<db::postgres::PgRow>> {
    Ok(
        db::query("SELECT * FROM sponsor_requests WHERE organization_id=$1 AND payout_id=$2")
            .bind(o)
            .bind(p)
            .fetch_optional(c)
            .await?,
    )
}
async fn requester(c: &mut PgConnection, o: Uuid, p: Uuid) -> Result<bool> {
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM sponsor_requests r JOIN iam_memberships m ON m.organization_id=r.organization_id AND m.user_id=r.created_by WHERE r.organization_id=$1 AND r.payout_id=$2 AND m.active AND m.role IN ('owner','admin','developer','operator') AND (r.actor_key_id IS NULL OR EXISTS(SELECT 1 FROM iam_api_keys k WHERE k.id=r.actor_key_id AND k.organization_id=r.organization_id AND k.created_by=r.created_by AND k.revoked_at IS NULL AND k.expires_at>now() AND k.scopes @> ARRAY['organization:read','payouts:read','payouts:write'])))").bind(o).bind(p).fetch_one(c).await?)
}
async fn event(c: &mut PgConnection, o: Uuid, id: Uuid) -> Result<()> {
    let raw: String = db::query_scalar(
        "SELECT to_jsonb(s)::text FROM sponsor_reservations s WHERE organization_id=$1 AND id=$2",
    )
    .bind(o)
    .bind(id)
    .fetch_one(&mut *c)
    .await?;
    db::query("INSERT INTO sponsor_events(id,organization_id,reservation_id,revision,payload,payload_sha256) SELECT $1,organization_id,id,revision,$2,$3 FROM sponsor_reservations WHERE organization_id=$4 AND id=$5").bind(Uuid::new_v4()).bind(&raw).bind(crypto::hash(&raw)).bind(o).bind(id).execute(c).await?;
    Ok(())
}
/// Runs under the same organization lock/transaction as financial approval.
pub(super) async fn reserve(
    c: &mut PgConnection,
    a: &signers::Actor<'_>,
    t: &mut Template,
) -> Result<()> {
    let Some(request) = requested(c, a.org, t.payout_id).await? else {
        return Ok(());
    };
    if t.network_id != "solana-mainnet" {
        return Err(denied("Solana sponsorship cannot authorize Base"));
    }
    let strict:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM financial_controls WHERE organization_id=$1 AND enabled AND NOT halted)").bind(a.org).fetch_one(&mut *c).await?;
    if !strict {
        return Err(denied(
            "enabled financial policy gate required for sponsorship",
        ));
    }
    let (halted, revision) = control(c, a.org).await?;
    if halted || !requester(c, a.org, t.payout_id).await? {
        return Err(denied("sponsor halt or requester authority changed"));
    }
    let row = latest(c, a.org)
        .await?
        .ok_or_else(|| denied("current sponsor policy required"))?;
    let p = rules(&row)?;
    if !p.assets.contains(&t.asset_id) {
        return Err(denied("asset denied by sponsor policy"));
    }
    match request.try_get::<String, _>("quote_scenario")?.as_str() {
        "standard" => {}
        "fee_spike" => return Err(denied("modeled fee spike exceeds company ceiling")),
        "rent_required" => {
            return Err(denied(
                "native rent quote and token account creation unverified",
            ));
        }
        _ => return Err(denied("sponsor quote unavailable")),
    }
    let time = clock(c).await?;
    let day = time.div_euclid(86400);
    let fee = p
        .fee_ceiling_lamports
        .min(t.max_fee_raw.parse::<u64>().map_err(|_| internal())?);
    if fee < 5000 {
        return Err(denied("sponsor fee ceiling insufficient"));
    }
    let liability = sponsor_model::liability(fee, 0).ok_or_else(internal)?;
    let (daily,balance,rate):(bool,bool,bool)=db::query_as("SELECT coalesce(sum(CASE WHEN state IN ('reserved','consumed') THEN fee_ceiling_lamports+rent_ceiling_lamports WHEN state='spent_fixture' THEN modeled_fee_spent_lamports+modeled_rent_spent_lamports ELSE 0 END) FILTER(WHERE budget_day=$2),0)+$3::numeric<=$4::numeric,coalesce(sum(CASE WHEN state IN ('reserved','consumed') THEN fee_ceiling_lamports+rent_ceiling_lamports WHEN state='spent_fixture' THEN modeled_fee_spent_lamports+modeled_rent_spent_lamports ELSE 0 END),0)+$3::numeric+$5::numeric<=$6::numeric,count(*) FILTER(WHERE created_at>=date_trunc('minute',clock_timestamp()))<$7 FROM sponsor_reservations WHERE organization_id=$1").bind(a.org).bind(day).bind(liability.to_string()).bind(&p.daily_fee_budget_lamports).bind(&p.low_water_lamports).bind(&p.modeled_balance_lamports).bind(p.max_authorizations_per_minute).fetch_one(&mut *c).await?;
    if !daily {
        return Err(denied("daily company fee budget exhausted"));
    }
    if !balance {
        return Err(denied("modeled sponsor balance below low water threshold"));
    }
    if !rate {
        return Err(denied("sponsor authorization rate exhausted"));
    }
    t.expires_at = financial_model::expiry(
        time,
        t.expires_at,
        row.try_get("expires_at")?,
        p.authorization_ttl_seconds,
    )
    .ok_or_else(|| denied("sponsor policy expired"))?;
    let g = Sponsorship {
        id: Uuid::new_v4(),
        policy_id: row.try_get("id")?,
        policy_revision: row.try_get("revision")?,
        policy_sha256: row.try_get("document_sha256")?,
        control_revision: revision,
        fee_payer_public_key: public()?,
        quoted_fee_lamports: 5000,
        fee_ceiling_lamports: fee,
        quoted_rent_lamports: 0,
        rent_ceiling_lamports: 0,
        budget_day: day,
        expires_at: t.expires_at,
    };
    let raw = encode(&g)?;
    db::query("INSERT INTO sponsor_reservations(id,organization_id,payout_id,request_id,policy_id,policy_revision,policy_sha256,control_revision,fee_payer_public_key,grant_payload,grant_sha256,budget_day,expires_at,fee_ceiling_lamports) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)").bind(g.id).bind(a.org).bind(t.payout_id).bind(request.try_get::<Uuid,_>("id")?).bind(g.policy_id).bind(g.policy_revision).bind(&g.policy_sha256).bind(revision).bind(&g.fee_payer_public_key).bind(&raw).bind(crypto::hash(&raw)).bind(day).bind(g.expires_at).bind(fee as i64).execute(&mut *c).await?;
    t.sponsorship = Some(g.clone());
    event(c, a.org, g.id).await?;
    audit(
        c,
        Some(a.org),
        a.user,
        "sponsor.fixture_fee_reserved",
        t.payout_id,
        a.request,
        json!({"reservation_id":g.id,"fee_ceiling_lamports":fee,"actual_sol_reserved":false}),
    )
    .await
}
pub(super) async fn permitted(c: &mut PgConnection, o: Uuid, id: Uuid) -> Result<bool> {
    let Some(_) = requested(c, o, id).await? else {
        return Ok(true);
    };
    let (halted, revision) = control(c, o).await?;
    if halted || !requester(c, o, id).await? {
        return Ok(false);
    }
    let raw: Option<String> =
        db::query_scalar("SELECT template FROM payouts WHERE organization_id=$1 AND id=$2")
            .bind(o)
            .bind(id)
            .fetch_one(&mut *c)
            .await?;
    let Some(raw) = raw else { return Ok(false) };
    let t: Template = serde_json::from_str(&raw).map_err(|_| internal())?;
    let Some(g) = t.sponsorship else {
        return Ok(false);
    };
    let Some(p) = latest(c, o).await? else {
        return Ok(false);
    };
    if g.control_revision != revision
        || g.policy_id != p.try_get::<Uuid, _>("id")?
        || g.policy_sha256 != p.try_get::<String, _>("document_sha256")?
        || g.fee_payer_public_key != public()?
        || g.expires_at <= clock(c).await?
    {
        return Ok(false);
    }
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM sponsor_reservations WHERE organization_id=$1 AND payout_id=$2 AND id=$3 AND state='reserved' AND grant_sha256=$4)").bind(o).bind(id).bind(g.id).bind(crypto::hash(&encode(&g)?)).fetch_one(c).await?)
}
pub(super) async fn consume(c: &mut PgConnection, o: Uuid, id: Uuid) -> Result<()> {
    if !permitted(c, o, id).await? {
        return Err(denied("sponsor authority changed or consumed"));
    }
    let changed:Option<Uuid>=db::query_scalar("UPDATE sponsor_reservations SET state='consumed',revision=revision+1,updated_at=clock_timestamp() WHERE organization_id=$1 AND payout_id=$2 AND state='reserved' RETURNING id").bind(o).bind(id).fetch_optional(&mut *c).await?;
    if let Some(id) = changed {
        event(c, o, id).await?
    }
    Ok(())
}
pub(super) async fn settle(c: &mut PgConnection, o: Uuid, id: Uuid) -> Result<()> {
    let row:Option<(Uuid,String,String,bool,bool)>=db::query_as("SELECT s.id,s.state,p.state,p.signed_envelope IS NOT NULL,p.dispatch_attempts=1 FROM sponsor_reservations s JOIN payouts p ON p.organization_id=s.organization_id AND p.id=s.payout_id WHERE s.organization_id=$1 AND s.payout_id=$2").bind(o).bind(id).fetch_optional(&mut *c).await?;
    let Some((sid, old, state, signed, dispatch)) = row else {
        return Ok(());
    };
    let target = if old == "spent_fixture" && state == "action_required_fixture" {
        Some("consumed")
    } else {
        sponsor_model::terminal(&state, signed, dispatch)
    };
    if let Some(target) = target.filter(|s| *s != old) {
        db::query("UPDATE sponsor_reservations SET state=$1,modeled_fee_spent_lamports=$2,revision=revision+1,updated_at=clock_timestamp() WHERE organization_id=$3 AND id=$4").bind(target).bind(if target=="spent_fixture"{5000i64}else{0}).bind(o).bind(sid).execute(&mut *c).await?;
        event(c, o, sid).await?;
    }
    Ok(())
}
fn human(a: &signers::Actor<'_>) -> Result<()> {
    if a.key.is_some() || !matches!(a.role, "owner" | "admin") {
        Err(denied("owner/admin MFA required for sponsor policy"))
    } else {
        Ok(())
    }
}
fn parse_rows(rows: Vec<String>) -> Result<Vec<Value>> {
    rows.iter()
        .map(|r| serde_json::from_str(r).map_err(|_| internal()))
        .collect()
}
pub(super) async fn route(
    c: &mut PgConnection,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("sponsorship fixture restricted to development"));
    }
    if rest == ["solana-sponsorship", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"fixture_only","assets":["USDC_SOL","USDT_SOL"],"network_id":"solana-mainnet","fee_payer_public_key":public()?,"customer_token_signature_required":true,"separate_company_fee_signature_required":true,"actual_sol_spend_verified":false,"actual_sol_balance_verified":false,"native_transaction_signed":false,"token_account_creation":false,"rent_quote_verified":false,"base_sponsorship":false,"billing_enabled":false}),
        ));
    }
    if rest == ["solana-sponsorship", "control"] {
        let (halted, revision) = control(c, a.org).await?;
        if method == Method::GET {
            return Ok(ok(
                json!({"control":{"halted":halted,"revision":revision,"fixture_only":true,"live_sponsorship_enabled":false}}),
            ));
        }
        if method == Method::PATCH {
            human(&a)?;
            let v: Control = parse(body)?;
            if v.expected_revision != revision {
                return Err(conflict("sponsor control revision changed"));
            }
            if revision == 0 {
                db::query("INSERT INTO sponsor_controls(organization_id,halted,updated_by) VALUES($1,$2,$3)").bind(a.org).bind(v.halted).bind(a.user).execute(&mut *c).await?;
            } else {
                db::query("UPDATE sponsor_controls SET halted=$1,revision=revision+1,updated_by=$2,updated_at=clock_timestamp() WHERE organization_id=$3").bind(v.halted).bind(a.user).bind(a.org).execute(&mut *c).await?;
            }
            audit(
                c,
                Some(a.org),
                a.user,
                "sponsor.fixture_control_changed",
                a.org,
                a.request,
                json!({"halted":v.halted}),
            )
            .await?;
            return Ok(ok(
                json!({"control":{"halted":v.halted,"revision":revision+1,"fixture_only":true,"live_sponsorship_enabled":false}}),
            ));
        }
    }
    if rest == ["solana-sponsorship", "policies"] {
        if method == Method::GET {
            let current = latest(c, a.org).await?;
            let latest=current.map(|p|{let raw=p.try_get::<String,_>("document")?;Ok::<_,Error>(json!({"id":p.try_get::<Uuid,_>("id")?,"revision":p.try_get::<i64,_>("revision")?,"document":raw,"document_sha256":p.try_get::<String,_>("document_sha256")?,"expires_at":p.try_get::<i64,_>("expires_at")?}))}).transpose()?;
            let rows:Vec<String>=db::query_scalar("SELECT to_jsonb(p)::text FROM sponsor_policies p WHERE organization_id=$1 ORDER BY revision DESC LIMIT 100").bind(a.org).fetch_all(c).await?;
            return Ok(ok(
                json!({"current_policy":latest,"policies":parse_rows(rows)?,"limit":100}),
            ));
        }
        if method == Method::POST {
            human(&a)?;
            let mut p: Policy = parse(body)?;
            let balance = native(&p.modeled_balance_lamports)?;
            let low = native(&p.low_water_lamports)?;
            native(&p.daily_fee_budget_lamports)?;
            if p.assets.is_empty()
                || p.assets.len() > 2
                || !p
                    .assets
                    .iter()
                    .all(|s| matches!(s.as_str(), "USDC_SOL" | "USDT_SOL"))
                || !(5000..=1000000).contains(&p.fee_ceiling_lamports)
                || low > balance
                || !(1..=1000).contains(&p.max_authorizations_per_minute)
                || !(1..=300).contains(&p.authorization_ttl_seconds)
                || !(1..=86400).contains(&p.valid_for_seconds)
            {
                return Err(bad("bounded Solana-only sponsor policy required"));
            }
            let revision = latest(c, a.org)
                .await?
                .map(|p| p.try_get::<i64, _>("revision"))
                .transpose()?
                .unwrap_or(0);
            if p.expected_revision != revision {
                return Err(conflict("sponsor policy revision changed"));
            }
            p.assets.sort();
            p.assets.dedup();
            let id = Uuid::new_v4();
            let end = clock(c).await? + p.valid_for_seconds;
            let raw = encode(
                &json!({"id":id,"organization_id":a.org,"environment":a.environment,"network_id":"solana-mainnet","revision":revision+1,"expires_at":end,"rules":p,"modeled_allocation_only":true}),
            )?;
            let sha = crypto::hash(&raw);
            db::query("INSERT INTO sponsor_policies(id,organization_id,revision,document,document_sha256,expires_at,created_by) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(id).bind(a.org).bind(revision+1).bind(&raw).bind(&sha).bind(end).bind(a.user).execute(&mut *c).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "sponsor.fixture_policy_created",
                id,
                a.request,
                json!({"policy_sha256":sha}),
            )
            .await?;
            return Ok(created(
                json!({"policy_id":id,"revision":revision+1,"document_sha256":sha,"expires_at":end}),
            ));
        }
    }
    if rest == ["solana-sponsorship", "requests"] {
        if method == Method::GET {
            let rows:Vec<String>=db::query_scalar("SELECT to_jsonb(r)::text FROM sponsor_requests r WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 100").bind(a.org).fetch_all(c).await?;
            return Ok(ok(json!({"requests":parse_rows(rows)?,"limit":100})));
        }
        if method == Method::POST {
            let v: Request = parse(body)?;
            if ![
                "standard",
                "fee_spike",
                "rent_required",
                "quote_unavailable",
            ]
            .contains(&v.quote_scenario.as_str())
            {
                return Err(bad("known fixture quote scenario required"));
            }
            if let Some(old) = requested(c, a.org, v.payout_id).await? {
                if old.try_get::<String, _>("quote_scenario")? != v.quote_scenario {
                    return Err(conflict("sponsor request economics immutable"));
                }
                return Ok(ok(
                    json!({"sponsor_request_id":old.try_get::<Uuid,_>("id")?,"payout_id":v.payout_id,"replayed":true}),
                ));
            }
            let p=db::query("SELECT network_id,asset_id,state,revision FROM payouts WHERE organization_id=$1 AND id=$2").bind(a.org).bind(v.payout_id).fetch_optional(&mut *c).await?.ok_or_else(missing)?;
            if p.try_get::<String, _>("network_id")? != "solana-mainnet" {
                return Err(denied("Base sponsored path is not supported here"));
            }
            if p.try_get::<String, _>("state")? != "received_fixture"
                || p.try_get::<i64, _>("revision")? != v.expected_revision
            {
                return Err(conflict(
                    "sponsorship must be selected before payout approval",
                ));
            }
            let id = Uuid::new_v4();
            db::query("INSERT INTO sponsor_requests(id,organization_id,payout_id,quote_scenario,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(id).bind(a.org).bind(v.payout_id).bind(v.quote_scenario).bind(a.user).bind(a.key).bind(a.request).execute(&mut *c).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "sponsor.fixture_requested",
                v.payout_id,
                a.request,
                json!({"sponsor_request_id":id,"funds_reserved":false}),
            )
            .await?;
            return Ok(created(
                json!({"sponsor_request_id":id,"payout_id":v.payout_id,"replayed":false}),
            ));
        }
    }
    if rest == ["solana-sponsorship", "usage"] && method == Method::GET {
        let day = clock(c).await?.div_euclid(86400);
        let raw:String=db::query_scalar("SELECT json_build_object('budget_day',$2::bigint,'held_lamports',coalesce(sum(fee_ceiling_lamports+rent_ceiling_lamports) FILTER(WHERE state IN ('reserved','consumed')),0)::text,'modeled_fee_spent_lamports',coalesce(sum(modeled_fee_spent_lamports) FILTER(WHERE state='spent_fixture'),0)::text,'modeled_rent_spent_lamports','0','daily_committed_lamports',coalesce(sum(CASE WHEN state IN ('reserved','consumed') THEN fee_ceiling_lamports+rent_ceiling_lamports WHEN state='spent_fixture' THEN modeled_fee_spent_lamports ELSE 0 END) FILTER(WHERE budget_day=$2),0)::text,'issued_today',count(*) FILTER(WHERE budget_day=$2))::text FROM sponsor_reservations WHERE organization_id=$1").bind(a.org).bind(day).fetch_one(c).await?;
        return Ok(ok(
            json!({"usage":serde_json::from_str::<Value>(&raw).map_err(|_|internal())?,"source":"canonical_sponsor_reservations","actual_sol_spend_verified":false,"actual_sol_balance_verified":false,"actual_rent_verified":false,"customer_principal_charged":false,"billing_enabled":false}),
        ));
    }
    if rest.get(1) == Some(&"reservations") && method == Method::GET {
        let id = rest.get(2).map(|s| uid(s)).transpose()?;
        if rest.len() == 4 && rest[3] == "events" {
            let exists:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM sponsor_reservations WHERE organization_id=$1 AND id=$2)").bind(a.org).bind(id).fetch_one(&mut *c).await?;
            if !exists {
                return Err(missing());
            }
            let rows:Vec<String>=db::query_scalar("SELECT to_jsonb(e)::text FROM sponsor_events e WHERE organization_id=$1 AND reservation_id=$2 ORDER BY revision").bind(a.org).bind(id).fetch_all(c).await?;
            return Ok(ok(json!({"events":parse_rows(rows)?})));
        }
        let rows:Vec<String>=db::query_scalar("SELECT to_jsonb(s)::text FROM sponsor_reservations s WHERE organization_id=$1 AND ($2::uuid IS NULL OR id=$2) ORDER BY created_at DESC,id LIMIT 100").bind(a.org).bind(id).fetch_all(c).await?;
        if id.is_some() && rows.is_empty() {
            return Err(missing());
        }
        return Ok(ok(json!({"reservations":parse_rows(rows)?,"limit":100})));
    }
    Err(missing())
}
