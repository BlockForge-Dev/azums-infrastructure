//! Two-leg retained CCTP fixtures. No native burn, Circle attestation or native mint.
use super::*;
use azums_platform::db::Row as _;
use azums_signer::{
    cctp as protocol,
    payout::{Signed, Template},
};
use serde::{Deserialize, Serialize};
type Row = db::postgres::PgRow;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}
const SCENARIOS: &[&str] = &[
    "success",
    "source_commit_then_timeout",
    "source_pending",
    "source_failed",
    "attestation_delayed",
    "attestation_missing",
    "attestation_malformed",
    "attestation_wrong_context",
    "mint_pending",
    "mint_failed",
    "mint_commit_then_timeout",
    "mint_unavailable_before_submit",
    "crash_after_mint_dispatch",
];
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuoteInput {
    source_wallet_id: Uuid,
    destination_wallet_id: Uuid,
    asset: String,
    amount_raw: String,
    max_protocol_fee_raw: String,
    destination_fee_ceiling_raw: String,
    mode: String,
    valid_for_seconds: i64,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Quote {
    protocol: String,
    register_version: String,
    environment: String,
    organization_id: Uuid,
    source_wallet_id: Uuid,
    destination_wallet_id: Uuid,
    source_binding_id: Uuid,
    source_binding_revision: i64,
    destination_binding_id: Uuid,
    destination_binding_revision: i64,
    destination_customer_public_key: String,
    source_network_id: String,
    destination_network_id: String,
    source_domain: u32,
    destination_domain: u32,
    source_asset_id: String,
    source_asset_version: String,
    destination_asset_id: String,
    destination_asset_version: String,
    recipient_reference: String,
    amount_raw: String,
    protocol_fee_raw: String,
    max_protocol_fee_raw: String,
    expected_received_raw: String,
    source_fee_unit: String,
    source_native_fee_raw: String,
    destination_fee_unit: String,
    destination_fee_ceiling_raw: String,
    expires_at: i64,
    mode: String,
    forwarder: String,
    native_fee_quote_verified: bool,
    actual_protocol_fee_verified: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    quote_id: Uuid,
    merchant_reference: String,
    scenario: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    expected_revision: i64,
    paused: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approve {
    expected_revision: i64,
    ttl_seconds: i64,
}
fn encode<T: Serialize>(v: &T) -> Result<String> {
    serde_json::to_string(v).map_err(|_| internal())
}
fn decode<T: serde::de::DeserializeOwned>(r: &Row, name: &str) -> Result<T> {
    serde_json::from_str(&r.try_get::<String, _>(name)?).map_err(|_| internal())
}
async fn now(c: &mut PgConnection) -> Result<i64> {
    Ok(
        db::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp()))::bigint")
            .fetch_one(c)
            .await?,
    )
}
async fn control(c: &mut PgConnection, org: Uuid) -> Result<(bool, i64)> {
    Ok(
        db::query_as("SELECT paused,revision FROM fixture_cctp_controls WHERE organization_id=$1")
            .bind(org)
            .fetch_optional(c)
            .await?
            .unwrap_or((true, 0)),
    )
}
async fn transfer(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<Row> {
    db::query("SELECT * FROM fixture_cctp_transfers WHERE organization_id=$1 AND id=$2")
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(missing)
}
async fn quote_row(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<Row> {
    db::query("SELECT * FROM fixture_cctp_quotes WHERE organization_id=$1 AND id=$2")
        .bind(org)
        .bind(id)
        .fetch_optional(c)
        .await?
        .ok_or_else(missing)
}
async fn wallet(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<Row> {
    db::query("SELECT w.id,w.network_id,w.binding_id,w.binding_revision,b.customer_public_key FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND w.id=$2 AND w.state='provisioned_fixture' AND b.status='connected' AND b.mode='fixture_protocol_signing' AND w.binding_revision=b.revision").bind(org).bind(id).fetch_optional(c).await?.ok_or_else(missing)
}
async fn current(c: &mut PgConnection, org: Uuid, q: &Quote) -> Result<bool> {
    let rows:Vec<(Uuid,Uuid,i64)>=db::query_as("SELECT w.id,w.binding_id,w.binding_revision FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND w.id=ANY($2) AND w.state='provisioned_fixture' AND b.status='connected' AND b.mode='fixture_protocol_signing' AND b.revision=w.binding_revision").bind(org).bind(vec![q.source_wallet_id,q.destination_wallet_id]).fetch_all(c).await?;
    Ok(rows.contains(&(
        q.source_wallet_id,
        q.source_binding_id,
        q.source_binding_revision,
    )) && rows.contains(&(
        q.destination_wallet_id,
        q.destination_binding_id,
        q.destination_binding_revision,
    )))
}
async fn risks(c: &mut PgConnection, org: Uuid, q: &Quote) -> Result<Option<(String, String)>> {
    if !current(c, org, q).await? {
        return Ok(None);
    }
    let s = risk::snapshot(
        c,
        org,
        Some(q.source_wallet_id),
        q.source_binding_id,
        &q.source_network_id,
        Some(&q.recipient_reference),
    )
    .await?;
    let d = risk::snapshot(
        c,
        org,
        Some(q.destination_wallet_id),
        q.destination_binding_id,
        &q.destination_network_id,
        Some(&q.recipient_reference),
    )
    .await?;
    match (s, d) {
        (Some(s), Some(d)) if s != "monitor_only" && d != "monitor_only" => {
            Ok(Some((crypto::hash(&s), crypto::hash(&d))))
        }
        _ => Ok(None),
    }
}
async fn gates(c: &mut PgConnection, org: Uuid, q: &Quote) -> Result<(i64, String, String)> {
    let (paused, revision) = control(c, org).await?;
    let financial:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM financial_controls WHERE organization_id=$1 AND enabled AND NOT halted)").bind(org).fetch_one(&mut *c).await?;
    if paused || !financial {
        return Err(denied(
            "unpaused CCTP and enabled principal policy required",
        ));
    }
    let (s, d) = risks(c, org, q).await?.ok_or_else(|| {
        denied(
            "current source and destination risk screening required; monitor-only is insufficient",
        )
    })?;
    Ok((revision, s, d))
}
fn burn(
    q: &Quote,
    r: &Row,
    qr: &Row,
    revision: i64,
    s: String,
    d: String,
) -> Result<protocol::Burn> {
    Ok(protocol::Burn {
        protocol: protocol::PROTOCOL.into(),
        transfer_id: r.try_get("id")?,
        quote_id: r.try_get("quote_id")?,
        quote_sha256: qr.try_get("document_sha256")?,
        quote_expires_at: q.expires_at,
        control_revision: revision,
        destination_wallet_id: q.destination_wallet_id,
        destination_binding_id: q.destination_binding_id,
        destination_binding_revision: q.destination_binding_revision,
        destination_customer_public_key: q.destination_customer_public_key.clone(),
        destination_network_id: q.destination_network_id.clone(),
        destination_asset_id: q.destination_asset_id.clone(),
        destination_asset_version: q.destination_asset_version.clone(),
        source_domain: q.source_domain,
        destination_domain: q.destination_domain,
        mint_recipient: q.recipient_reference.clone(),
        protocol_fee_raw: q.protocol_fee_raw.clone(),
        max_protocol_fee_raw: q.max_protocol_fee_raw.clone(),
        expected_received_raw: q.expected_received_raw.clone(),
        destination_fee_unit: q.destination_fee_unit.clone(),
        destination_fee_ceiling_raw: q.destination_fee_ceiling_raw.clone(),
        source_risk_sha256: s,
        destination_risk_sha256: d,
    })
}
/// Same organization transaction as all principal/fee reservations and approval.
pub(super) async fn prepare(c: &mut PgConnection, org: Uuid, t: &mut Template) -> Result<()> {
    let r = db::query(
        "SELECT * FROM fixture_cctp_transfers WHERE organization_id=$1 AND source_payout_id=$2",
    )
    .bind(org)
    .bind(t.payout_id)
    .fetch_optional(&mut *c)
    .await?;
    let Some(r) = r else { return Ok(()) };
    let qr = quote_row(c, org, r.try_get("quote_id")?).await?;
    let q: Quote = decode(&qr, "document")?;
    if r.try_get::<String, _>("phase")? == "CANCELLED" || q.expires_at <= now(c).await? {
        return Err(denied("CCTP quote expired or intent cancelled"));
    }
    let requested:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM sponsor_requests WHERE organization_id=$1 AND payout_id=$2) OR EXISTS(SELECT 1 FROM base_sponsor_requests WHERE organization_id=$1 AND payout_id=$2)").bind(org).bind(t.payout_id).fetch_one(&mut *c).await?;
    if requested {
        return Err(denied(
            "CCTP source sponsorship is not certified; customer-funded native fees required",
        ));
    }
    let (rev, s, d) = gates(c, org, &q).await?;
    t.expires_at = t.expires_at.min(q.expires_at);
    t.crosschain_authorization = Some(burn(&q, &r, &qr, rev, s, d)?);
    Ok(())
}
pub(super) async fn permitted(c: &mut PgConnection, org: Uuid, payout: Uuid) -> Result<bool> {
    let row = db::query(
        "SELECT * FROM fixture_cctp_transfers WHERE organization_id=$1 AND source_payout_id=$2",
    )
    .bind(org)
    .bind(payout)
    .fetch_optional(&mut *c)
    .await?;
    let raw: Option<String> =
        db::query_scalar("SELECT template FROM payouts WHERE organization_id=$1 AND id=$2")
            .bind(org)
            .bind(payout)
            .fetch_one(&mut *c)
            .await?;
    let Some(row) = row else {
        return Ok(raw
            .map(|v| {
                serde_json::from_str::<Template>(&v)
                    .map(|t| t.crosschain_authorization.is_none())
                    .unwrap_or(false)
            })
            .unwrap_or(true));
    };
    let Some(raw) = raw else { return Ok(false) };
    let t: Template = serde_json::from_str(&raw).map_err(|_| internal())?;
    let qr = quote_row(c, org, row.try_get("quote_id")?).await?;
    let q: Quote = decode(&qr, "document")?;
    if q.expires_at <= now(c).await?
        || row.try_get::<String, _>("phase")? == "CANCELLED"
        || !current(c, org, &q).await?
    {
        return Ok(false);
    }
    let (paused, rev) = control(c, org).await?;
    if paused {
        return Ok(false);
    };
    let Some((s, d)) = risks(c, org, &q).await? else {
        return Ok(false);
    };
    Ok(t.wallet_id == q.source_wallet_id
        && t.recipient_reference == q.recipient_reference
        && t.amount_raw == q.amount_raw
        && t.crosschain_authorization == Some(burn(&q, &row, &qr, rev, s, d)?))
}
async fn event(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<()> {
    let payload:String=db::query_scalar("SELECT (to_jsonb(t)-'lease_owner'-'lease_until'-'next_due_at')::text FROM fixture_cctp_transfers t WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *c).await?;
    db::query("INSERT INTO fixture_cctp_events(id,organization_id,transfer_id,revision,payload,payload_sha256) SELECT $1,organization_id,id,revision,$2,$3 FROM fixture_cctp_transfers WHERE organization_id=$4 AND id=$5").bind(Uuid::new_v4()).bind(&payload).bind(crypto::hash(&payload)).bind(org).bind(id).execute(c).await?;
    Ok(())
}
async fn phase(c: &mut PgConnection, org: Uuid, id: Uuid, state: &str, code: &str) -> Result<()> {
    let changed=db::query("UPDATE fixture_cctp_transfers SET phase=$1,result_code=$2,revision=revision+1,next_due_at=clock_timestamp()+interval '2 seconds' WHERE organization_id=$3 AND id=$4 AND (phase<>$1 OR result_code<>$2)").bind(state).bind(code).bind(org).bind(id).execute(&mut *c).await?.rows_affected();
    if changed > 0 {
        event(c, org, id).await?;
    } else {
        db::query("UPDATE fixture_cctp_transfers SET next_due_at=clock_timestamp()+interval '2 seconds' WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(c).await?;
    }
    Ok(())
}
async fn source(c: &mut PgConnection, org: Uuid, r: &Row) -> Result<Value> {
    let id: Uuid = r.try_get("source_payout_id")?;
    let v = db::query(&format!(
        "{} WHERE p.organization_id=$1 AND p.id=$2",
        payouts::SELECT
    ))
    .bind(org)
    .bind(id)
    .fetch_one(c)
    .await?;
    payouts::view(&v)
}
async fn model(c: &mut PgConnection, org: Uuid, id: Uuid) -> Result<Value> {
    let row = transfer(c, org, id).await?;
    view(c, org, &row).await
}
async fn view(c: &mut PgConnection, org: Uuid, r: &Row) -> Result<Value> {
    let raw:String=db::query_scalar("SELECT (to_jsonb(t)-'lease_owner'-'lease_until'-'next_due_at')::text FROM fixture_cctp_transfers t WHERE organization_id=$1 AND id=$2").bind(org).bind(r.try_get::<Uuid,_>("id")?).fetch_one(&mut *c).await?;
    let mut v: Value = serde_json::from_str(&raw).map_err(|_| internal())?;
    let p = source(c, org, r).await?;
    let ph = r.try_get::<String, _>("phase")?;
    let dispatched = p["dispatch_attempts"].as_i64().unwrap_or(1) > 0;
    let verified = ph == "DESTINATION_VERIFIED"
        && p["state"] == "chain_finalized_fixture"
        && r.try_get::<Option<String>, _>("mint_evidence")?.is_some();
    v["status"] = json!(if verified {
        "DESTINATION_VERIFIED_FIXTURE"
    } else if ph == "CANCELLED" {
        "CANCELLED"
    } else if dispatched {
        "IN_TRANSIT"
    } else {
        "SOURCE_BURN_PENDING"
    });
    v["source"] = p;
    v["quote"] = serde_json::from_str::<Value>(
        &quote_row(c, org, r.try_get("quote_id")?)
            .await?
            .try_get::<String, _>("document")?,
    )
    .map_err(|_| internal())?;
    v["fixture_only"] = json!(true);
    v["native_burn_verified"] = json!(false);
    v["circle_attestation_verified"] = json!(false);
    v["native_mint_verified"] = json!(false);
    v["production_enabled"] = json!(false);
    v["financial_credit_created"] = json!(false);
    Ok(v)
}
async fn accept(
    c: &mut PgConnection,
    org: Uuid,
    id: Uuid,
    a: &protocol::Attestation,
) -> Result<()> {
    let r = transfer(c, org, id).await?;
    let p = source(c, org, &r).await?;
    if p["state"] != "chain_finalized_fixture" {
        return Err(denied(
            "finalized retained source fixture required before attestation",
        ));
    }
    let signed: Signed =
        serde_json::from_value(p["signed_envelope"].clone()).map_err(|_| internal())?;
    let adapter =
        azums_signer::client::Adapter::load(r.try_get::<String, _>("environment")?.as_str())
            .map_err(bad)?;
    a.verify(&signed, &adapter.public_key).map_err(bad)?;
    let raw = encode(a)?;
    if let Some(prior) = r.try_get::<Option<String>, _>("attestation")? {
        if prior != raw {
            return Err(conflict("CCTP attestation already pinned"));
        }
        return Ok(());
    }
    db::query("UPDATE fixture_cctp_transfers SET attestation=$1,attestation_sha256=$2,phase='DESTINATION_MINT_PENDING',result_code='destination_customer_approval_required',lease_owner=NULL,lease_until=NULL,revision=revision+1 WHERE organization_id=$3 AND id=$4").bind(&raw).bind(crypto::hash(&raw)).bind(org).bind(id).execute(&mut *c).await?;
    event(c, org, id).await
}
fn human(a: &signers::Actor<'_>, management: bool) -> Result<()> {
    if a.key.is_some()
        || !matches!(a.role, "owner" | "admin" | "approver")
        || management && a.role == "approver"
    {
        return Err(denied("authorized CCTP MFA human required"));
    }
    Ok(())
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
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied("CCTP fixtures only"));
    }
    if rest == ["crosschain-intents", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"protocol":protocol::PROTOCOL,"reference_register":protocol::REGISTER,"routes":[[5,6],[6,5]],"asset":"USDC","mode":"standard_fixture_only","physical_network":"none","fast_transfer":false,"forwarder":false,"source_sponsorship":false,"destination_customer_approval_required":true,"circle_connected":false,"native_transaction_encoding":false,"native_burn_verified":false,"native_mint_verified":false,"production_enabled":false}),
        ));
    }
    if rest == ["crosschain-intents", "control"] {
        let (paused, rev) = control(c, a.org).await?;
        if method == Method::GET {
            return Ok(ok(
                json!({"control":{"paused":paused,"revision":rev,"production_enabled":false}}),
            ));
        }
        if method == Method::PATCH {
            human(&a, true)?;
            let v: Change = parse(body)?;
            if v.expected_revision != rev {
                return Err(conflict("CCTP control revision changed"));
            }
            db::query("INSERT INTO fixture_cctp_controls(organization_id,paused,revision) VALUES($1,$2,1) ON CONFLICT(organization_id) DO UPDATE SET paused=$2,revision=fixture_cctp_controls.revision+1").bind(a.org).bind(v.paused).execute(&mut *c).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "cctp.fixture_control_updated",
                a.org,
                a.request,
                json!({"paused":v.paused,"revision":rev+1}),
            )
            .await?;
            return Ok(ok(
                json!({"control":{"paused":v.paused,"revision":rev+1,"production_enabled":false}}),
            ));
        }
    }
    if rest == ["crosschain-intents", "quotes"] && method == Method::POST {
        let v: QuoteInput = parse(body)?;
        let n = protocol::amount(&v.amount_raw).map_err(bad)?;
        let max = protocol::amount(&v.max_protocol_fee_raw).map_err(bad)?;
        if v.asset != "USDC"
            || v.mode != "standard"
            || n == 0
            || max >= n
            || !(10..=300).contains(&v.valid_for_seconds)
        {
            return Err(bad(
                "USDC standard-only, positive bounded units, fee below principal and 10-300 second quote required",
            ));
        }
        let s = wallet(c, a.org, v.source_wallet_id).await?;
        let d = wallet(c, a.org, v.destination_wallet_id).await?;
        let sn: String = s.try_get("network_id")?;
        let dn: String = d.try_get("network_id")?;
        if sn == dn {
            return Err(bad("CCTP requires opposite Solana/Base networks"));
        }
        let fee = azums_signer::payout::fee(&dn).map_err(bad)?;
        if protocol::amount(&v.destination_fee_ceiling_raw).map_err(bad)? < fee.1 {
            return Err(bad("separate destination native fee ceiling insufficient"));
        }
        let sa = azums_registry::asset(
            if sn == "solana-mainnet" {
                "USDC_SOL"
            } else {
                "USDC_BASE"
            },
            "2026-11-12.1",
        )
        .map_err(bad)?;
        let da = azums_registry::asset(
            if dn == "solana-mainnet" {
                "USDC_SOL"
            } else {
                "USDC_BASE"
            },
            "2026-11-12.1",
        )
        .map_err(bad)?;
        let sf = azums_signer::payout::fee(&sn).map_err(bad)?;
        let id = Uuid::new_v4();
        let q = Quote {
            protocol: protocol::PROTOCOL.into(),
            register_version: protocol::REGISTER.into(),
            environment: a.environment.into(),
            organization_id: a.org,
            source_wallet_id: v.source_wallet_id,
            destination_wallet_id: v.destination_wallet_id,
            source_binding_id: s.try_get("binding_id")?,
            source_binding_revision: s.try_get("binding_revision")?,
            destination_binding_id: d.try_get("binding_id")?,
            destination_binding_revision: d.try_get("binding_revision")?,
            destination_customer_public_key: d.try_get("customer_public_key")?,
            source_network_id: sn.clone(),
            destination_network_id: dn.clone(),
            source_domain: protocol::domain(&sn).map_err(bad)?,
            destination_domain: protocol::domain(&dn).map_err(bad)?,
            source_asset_id: sa.asset_id,
            source_asset_version: sa.asset_version,
            destination_asset_id: da.asset_id,
            destination_asset_version: da.asset_version,
            recipient_reference: format!(
                "fixture_wallet_cctp_{}",
                v.destination_wallet_id.simple()
            ),
            amount_raw: v.amount_raw.clone(),
            protocol_fee_raw: "0".into(),
            max_protocol_fee_raw: v.max_protocol_fee_raw,
            expected_received_raw: v.amount_raw,
            source_fee_unit: sf.0.into(),
            source_native_fee_raw: sf.1.to_string(),
            destination_fee_unit: fee.0.into(),
            destination_fee_ceiling_raw: v.destination_fee_ceiling_raw,
            expires_at: now(c).await? + v.valid_for_seconds,
            mode: "standard_fixture_only".into(),
            forwarder: "unsupported".into(),
            native_fee_quote_verified: false,
            actual_protocol_fee_verified: false,
        };
        let raw = encode(&q)?;
        db::query("INSERT INTO fixture_cctp_quotes(id,organization_id,environment,document,document_sha256,expires_at) VALUES($1,$2,$3,$4,$5,$6)").bind(id).bind(a.org).bind(a.environment).bind(&raw).bind(crypto::hash(&raw)).bind(q.expires_at).execute(c).await?;
        return Ok(created(
            json!({"quote_id":id,"quote":q,"document":raw,"document_sha256":crypto::hash(&raw),"fixture_only":true}),
        ));
    }
    if rest == ["crosschain-intents"] && method == Method::POST {
        let v: Create = parse(body)?;
        if !azums_signer::wallet::customer_reference(&v.merchant_reference)
            || !SCENARIOS.contains(&v.scenario.as_str())
        {
            return Err(bad(
                "bounded reference and supported CCTP fixture scenario required",
            ));
        }
        let key = headers
            .get("idempotency-key")
            .and_then(|v| v.to_str().ok())
            .filter(|v| {
                (8..=80).contains(&v.len())
                    && v.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            })
            .ok_or_else(|| bad("safe Idempotency-Key required"))?;
        let digest = crypto::hash(&encode(&json!([
            v.quote_id,
            v.merchant_reference,
            v.scenario
        ]))?);
        if let Some(r) = db::query(
            "SELECT * FROM fixture_cctp_transfers WHERE organization_id=$1 AND idempotency_hash=$2",
        )
        .bind(a.org)
        .bind(crypto::hash(key))
        .fetch_optional(&mut *c)
        .await?
        {
            if r.try_get::<String, _>("input_digest")? != digest {
                return Err(conflict("CCTP idempotency binds different economics"));
            }
            return Ok(ok(
                json!({"transfer":view(c,a.org,&r).await?,"replayed":true}),
            ));
        }
        if db::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM fixture_cctp_transfers WHERE organization_id=$1 AND merchant_reference=$2)").bind(a.org).bind(&v.merchant_reference).fetch_one(&mut *c).await?{return Err(conflict("CCTP merchant reference retained"));}
        let qr = quote_row(c, a.org, v.quote_id).await?;
        let q: Quote = decode(&qr, "document")?;
        if q.expires_at <= now(c).await? {
            return Err(denied("CCTP quote expired"));
        }
        gates(c, a.org, &q).await?;
        let id = Uuid::new_v4();
        db::query("INSERT INTO fixture_cctp_transfers(id,organization_id,environment,quote_id,merchant_reference,idempotency_hash,input_digest,scenario,created_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)").bind(id).bind(a.org).bind(a.environment).bind(v.quote_id).bind(v.merchant_reference).bind(crypto::hash(key)).bind(digest).bind(&v.scenario).bind(a.user).execute(&mut *c).await?;
        let mut h = HeaderMap::new();
        h.insert(
            "idempotency-key",
            format!("cctp_{}", id.simple())
                .parse()
                .map_err(|_| internal())?,
        );
        let scenario = match v.scenario.as_str() {
            "source_commit_then_timeout" => "commit_then_timeout",
            "source_pending" => "pending",
            "source_failed" => "failed",
            _ => "success",
        };
        let response=payouts::route(c,config,signers::Actor{org:a.org,user:a.user,key:a.key,role:a.role,request:a.request,environment:a.environment},&Method::POST,&["payouts"],&h,json!({"wallet_id":q.source_wallet_id,"merchant_reference":format!("cctp_{}",id.simple()),"asset_id":q.source_asset_id,"asset_version":q.source_asset_version,"recipient_reference":q.recipient_reference,"amount_raw":q.amount_raw,"max_fee_raw":q.source_native_fee_raw,"scenario":scenario})).await?;
        let source_id = uid(response.body["payout"]["id"]
            .as_str()
            .ok_or_else(internal)?)?;
        db::query("UPDATE fixture_cctp_transfers SET source_payout_id=$1 WHERE organization_id=$2 AND id=$3").bind(source_id).bind(a.org).bind(id).execute(&mut *c).await?;
        event(c, a.org, id).await?;
        audit(
            c,
            Some(a.org),
            a.user,
            "cctp.fixture_intent_created",
            id,
            a.request,
            json!({"source_payout_id":source_id,"native_burn":false}),
        )
        .await?;
        return Ok(created(json!({"transfer":model(c,a.org,id).await?})));
    }
    if rest == ["crosschain-intents"] && method == Method::GET {
        let rows=db::query("SELECT * FROM fixture_cctp_transfers WHERE organization_id=$1 ORDER BY created_at DESC,id LIMIT 200").bind(a.org).fetch_all(&mut *c).await?;
        let mut vs = vec![];
        for r in rows {
            vs.push(view(c, a.org, &r).await?);
        }
        return Ok(ok(json!({"transfers":vs,"limit":200})));
    }
    if rest.len() < 2 {
        return Err(missing());
    }
    let id = uid(rest[1])?;
    let r = transfer(c, a.org, id).await?;
    if rest.len() == 2 && method == Method::GET {
        return Ok(ok(json!({"transfer":view(c,a.org,&r).await?})));
    }
    if rest.len() != 3 {
        return Err(missing());
    }
    if rest[2] == "events" && method == Method::GET {
        let rows:Vec<String>=db::query_scalar("SELECT to_jsonb(e)::text FROM fixture_cctp_events e WHERE organization_id=$1 AND transfer_id=$2 ORDER BY revision DESC LIMIT 200").bind(a.org).bind(id).fetch_all(c).await?;
        let events = rows
            .into_iter()
            .map(|s| serde_json::from_str::<Value>(&s).map_err(|_| internal()))
            .collect::<Result<Vec<_>>>()?;
        return Ok(ok(json!({"events":events,"limit":200})));
    }
    if method != Method::POST {
        return Err(missing());
    }
    match rest[2] {
        "attestation" => {
            let att: protocol::Attestation = parse(body)?;
            accept(c, a.org, id, &att).await?;
            Ok(ok(json!({"transfer":model(c,a.org,id).await?})))
        }
        "cancel" => {
            human(&a, true)?;
            let _: Empty = parse(body)?;
            let p = source(c, a.org, &r).await?;
            if p["state"] != "received_fixture"
                || p["reservation_held"] == true
                || !p["signed_envelope"].is_null()
                || p["dispatch_attempts"] != 0
            {
                return Err(denied(
                    "only unapproved unsigned undispatched CCTP intent may cancel",
                ));
            }
            phase(
                c,
                a.org,
                id,
                "CANCELLED",
                "cancelled_before_source_approval",
            )
            .await?;
            Ok(ok(json!({"transfer":model(c,a.org,id).await?})))
        }
        "mint-approve" => {
            human(&a, false)?;
            let v: Approve = parse(body)?;
            if r.try_get::<i64, _>("revision")? != v.expected_revision {
                return Err(conflict("CCTP revision changed"));
            }
            if !(1..=300).contains(&v.ttl_seconds)
                || r.try_get::<Option<String>, _>("mint_proof")?.is_some()
                || r.try_get::<i32, _>("mint_dispatches")? > 0
            {
                return Err(denied(
                    "CCTP destination already signed/dispatched or invalid TTL",
                ));
            }
            if r.try_get::<Option<String>, _>("attestation")?.is_none() {
                return Err(denied("CCTP attestation required"));
            }
            let att: protocol::Attestation = decode(&r, "attestation")?;
            let p = source(c, a.org, &r).await?;
            if p["state"] != "chain_finalized_fixture" {
                return Err(denied("source finality required before mint approval"));
            }
            let qr = quote_row(c, a.org, r.try_get("quote_id")?).await?;
            let q: Quote = decode(&qr, "document")?;
            let (rev, s, d) = gates(c, a.org, &q).await?;
            let t = protocol::Mint {
                protocol: protocol::PROTOCOL.into(),
                environment: a.environment.into(),
                organization_id: a.org,
                transfer_id: id,
                source_payout_id: r.try_get("source_payout_id")?,
                approval_id: Uuid::new_v4(),
                message_sha256: protocol::digest(&att.message).map_err(bad)?,
                nonce: att.message.nonce.clone(),
                destination_domain: q.destination_domain,
                wallet_id: q.destination_wallet_id,
                binding_id: q.destination_binding_id,
                binding_revision: q.destination_binding_revision,
                customer_public_key: q.destination_customer_public_key.clone(),
                recipient_reference: q.recipient_reference.clone(),
                amount_raw: q.expected_received_raw.clone(),
                native_fee_unit: q.destination_fee_unit.clone(),
                max_fee_raw: q.destination_fee_ceiling_raw.clone(),
                control_revision: rev,
                financial_control_revision: db::query_scalar(
                    "SELECT revision FROM financial_controls WHERE organization_id=$1",
                )
                .bind(a.org)
                .fetch_one(&mut *c)
                .await?,
                source_risk_sha256: s,
                destination_risk_sha256: d,
                expires_at: now(c).await? + v.ttl_seconds,
            };
            t.validate(a.environment, now(c).await?).map_err(bad)?;
            db::query("UPDATE fixture_cctp_transfers SET mint_approval=$1,mint_approved_by=$2,revision=revision+1,phase='DESTINATION_MINT_PENDING',result_code='destination_customer_signature_required' WHERE organization_id=$3 AND id=$4").bind(encode(&t)?).bind(a.user).bind(a.org).bind(id).execute(&mut *c).await?;
            event(c, a.org, id).await?;
            audit(
                c,
                Some(a.org),
                a.user,
                "cctp.fixture_mint_approved",
                id,
                a.request,
                json!({"approval_id":t.approval_id}),
            )
            .await?;
            Ok(ok(
                json!({"template":t,"transfer":model(c,a.org,id).await?}),
            ))
        }
        "mint-signed" => {
            human(&a, false)?;
            let p: protocol::MintProof = parse(body)?;
            let raw = encode(&p)?;
            if let Some(prior) = r.try_get::<Option<String>, _>("mint_proof")? {
                if prior != raw {
                    return Err(conflict("CCTP destination proof already retained"));
                }
                return Ok(ok(
                    json!({"transfer":view(c,a.org,&r).await?,"replayed":true}),
                ));
            }
            p.verify(a.environment, now(c).await?).map_err(bad)?;
            if r.try_get::<Option<String>, _>("mint_approval")?.as_deref()
                != Some(encode(&p.template)?.as_str())
                || !mint_authorized(c, a.org, &r, &p).await?
            {
                return Err(denied(
                    "CCTP destination authority or exact template changed",
                ));
            }
            db::query("UPDATE fixture_cctp_transfers SET mint_proof=$1,phase='DESTINATION_MINT_PENDING',result_code='mint_queued_fixture',revision=revision+1,next_due_at=clock_timestamp() WHERE organization_id=$2 AND id=$3").bind(raw).bind(a.org).bind(id).execute(&mut *c).await?;
            event(c, a.org, id).await?;
            Ok(ok(json!({"transfer":model(c,a.org,id).await?})))
        }
        "reconcile" => {
            let _: Empty = parse(body)?;
            let p = source(c, a.org, &r).await?;
            if matches!(
                p["state"].as_str(),
                Some(
                    "unknown_outcome"
                        | "submitted_fixture"
                        | "chain_confirmed_fixture"
                        | "chain_finalized_fixture"
                        | "action_required_fixture"
                )
            ) {
                let src = p["id"].as_str().ok_or_else(internal)?;
                payouts::route(
                    c,
                    config,
                    signers::Actor {
                        org: a.org,
                        user: a.user,
                        key: a.key,
                        role: a.role,
                        request: a.request,
                        environment: a.environment,
                    },
                    &Method::POST,
                    &["payouts", src, "reconcile"],
                    headers,
                    json!({}),
                )
                .await?;
            }
            db::query("UPDATE fixture_cctp_transfers SET lookup_requested=true,next_due_at=clock_timestamp() WHERE organization_id=$1 AND id=$2").bind(a.org).bind(id).execute(c).await?;
            Ok(Reply {
                status: StatusCode::ACCEPTED,
                body: json!({"transfer_id":id,"lookup":"original identities only; never a source reburn"}),
                cookie: None,
            })
        }
        _ => Err(missing()),
    }
}
async fn mint_authorized(
    c: &mut PgConnection,
    org: Uuid,
    r: &Row,
    p: &protocol::MintProof,
) -> Result<bool> {
    let q: Quote = decode(
        &quote_row(c, org, r.try_get("quote_id")?).await?,
        "document",
    )?;
    let (paused, revision) = control(c, org).await?;
    let financial:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM financial_controls WHERE organization_id=$1 AND enabled AND NOT halted AND revision=$2)").bind(org).bind(p.template.financial_control_revision).fetch_one(&mut *c).await?;
    if !financial {
        return Ok(false);
    }

    if paused || revision != p.template.control_revision || !current(c, org, &q).await? {
        return Ok(false);
    }
    let Some((s, d)) = risks(c, org, &q).await? else {
        return Ok(false);
    };
    let approved:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=$1 AND m.user_id=$2 AND m.active AND m.role IN ('owner','admin','approver') AND u.email_verified AND u.mfa_cipher IS NOT NULL)").bind(org).bind(r.try_get::<Uuid,_>("mint_approved_by")?).fetch_one(&mut *c).await?;
    let att: protocol::Attestation = decode(r, "attestation")?;
    Ok(approved
        && s == p.template.source_risk_sha256
        && d == p.template.destination_risk_sha256
        && p.template.transfer_id == r.try_get::<Uuid, _>("id")?
        && p.template.source_payout_id == r.try_get::<Uuid, _>("source_payout_id")?
        && p.template.wallet_id == q.destination_wallet_id
        && p.template.binding_id == q.destination_binding_id
        && p.template.binding_revision == q.destination_binding_revision
        && p.template.customer_public_key == q.destination_customer_public_key
        && p.template.recipient_reference == q.recipient_reference
        && p.template.amount_raw == q.expected_received_raw
        && p.template.message_sha256 == protocol::digest(&att.message).map_err(bad)?
        && p.template.nonce == att.message.nonce
        && p.template.destination_domain == q.destination_domain
        && p.template.native_fee_unit == q.destination_fee_unit
        && p.template.max_fee_raw == q.destination_fee_ceiling_raw)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct MintFact {
    protocol: String,
    environment: String,
    organization_id: Uuid,
    transfer_id: Uuid,
    source_payout_id: Uuid,
    mint_identity: String,
    nonce: String,
    destination_domain: u32,
    recipient_reference: String,
    amount_raw: String,
    native_fee_unit: String,
    native_fee_raw: String,
    state: String,
    native_mint_verified: bool,
}
fn fact(p: &protocol::MintProof, identity: &str, scenario: &str) -> Result<MintFact> {
    let t = &p.template;
    let fee = azums_signer::payout::fee(if t.destination_domain == 5 {
        "solana-mainnet"
    } else {
        "base-mainnet"
    })
    .map_err(bad)?;
    Ok(MintFact {
        protocol: protocol::PROTOCOL.into(),
        environment: t.environment.clone(),
        organization_id: t.organization_id,
        transfer_id: t.transfer_id,
        source_payout_id: t.source_payout_id,
        mint_identity: identity.into(),
        nonce: t.nonce.clone(),
        destination_domain: t.destination_domain,
        recipient_reference: t.recipient_reference.clone(),
        amount_raw: t.amount_raw.clone(),
        native_fee_unit: t.native_fee_unit.clone(),
        native_fee_raw: fee.1.to_string(),
        state: match scenario {
            "mint_pending" => "pending_fixture",
            "mint_failed" => "failed_fixture",
            _ => "finalized_fixture",
        }
        .into(),
        native_mint_verified: false,
    })
}
async fn lookup_mint(c: &mut PgConnection, org: Uuid, r: &Row) -> Result<()> {
    let id: Uuid = r.try_get("id")?;
    let p: protocol::MintProof = decode(r, "mint_proof")?;
    let identity: String = r.try_get("mint_identity")?;
    let row=db::query("SELECT payload,payload_sha256 FROM fixture_cctp_network_mints WHERE organization_id=$1 AND transfer_id=$2 AND mint_identity=$3").bind(org).bind(id).bind(&identity).fetch_optional(&mut *c).await?;
    let Some(row) = row else {
        phase(
            c,
            org,
            id,
            "IN_TRANSIT",
            "original_mint_identity_not_observed",
        )
        .await?;
        return Ok(());
    };
    let raw: String = row.try_get("payload")?;
    let observed: MintFact = serde_json::from_str(&raw).map_err(|_| internal())?;
    let expected = fact(&p, &identity, &r.try_get::<String, _>("scenario")?)?;
    if observed != expected || crypto::hash(&raw) != row.try_get::<String, _>("payload_sha256")? {
        phase(c, org, id, "IN_TRANSIT", "destination_evidence_conflict").await?;
        return Ok(());
    }
    let finalized = observed.state == "finalized_fixture";
    db::query("UPDATE fixture_cctp_transfers SET mint_evidence=$1,mint_evidence_sha256=$2,lookup_requested=false,lease_owner=NULL,lease_until=NULL WHERE organization_id=$3 AND id=$4 AND mint_evidence IS NULL").bind(&raw).bind(crypto::hash(&raw)).bind(org).bind(id).execute(&mut *c).await?;
    phase(
        c,
        org,
        id,
        if finalized {
            "DESTINATION_VERIFIED"
        } else {
            "IN_TRANSIT"
        },
        if finalized {
            "destination_fixture_verified"
        } else {
            "mint_pending_or_failed_no_source_reburn"
        },
    )
    .await
}
async fn run(pool: &PgPool, config: &Config, owner: Uuid) -> Result<()> {
    let candidate:Option<(Uuid,Uuid)>=db::query_as("SELECT t.organization_id,t.id FROM fixture_cctp_transfers t JOIN payouts p ON p.organization_id=t.organization_id AND p.id=t.source_payout_id WHERE t.environment=$1 AND t.phase<>'CANCELLED' AND (t.next_due_at<=clock_timestamp() OR t.lookup_requested) AND (t.phase<>'DESTINATION_VERIFIED' OR p.state<>'chain_finalized_fixture' OR t.lookup_requested) ORDER BY t.next_due_at,t.id LIMIT 1").bind(&config.environment).fetch_optional(pool).await?;
    let Some((org, id)) = candidate else {
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
    let r = transfer(&mut tx, org, id).await?;
    let due:bool=db::query_scalar("SELECT next_due_at<=clock_timestamp() OR lookup_requested FROM fixture_cctp_transfers WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
    if !due {
        tx.commit().await?;
        return Ok(());
    }
    db::query("UPDATE fixture_cctp_transfers SET lookup_requested=false WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;

    let ph: String = r.try_get("phase")?;
    if ph == "CANCELLED" {
        tx.commit().await?;
        return Ok(());
    }
    let p = source(&mut tx, org, &r).await?;
    let source_final = p["state"] == "chain_finalized_fixture";
    if r.try_get::<i32, _>("mint_dispatches")? > 0 {
        if ph == "MINT_DISPATCHING" {
            let live:bool=db::query_scalar("SELECT lease_until>clock_timestamp() FROM fixture_cctp_transfers WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
            if !live {
                db::query("UPDATE fixture_cctp_transfers SET lease_owner=NULL,lease_until=NULL WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
                phase(
                    &mut tx,
                    org,
                    id,
                    "IN_TRANSIT",
                    "mint_dispatch_lease_expired_unknown",
                )
                .await?;
            }
        } else if !source_final {
            phase(
                &mut tx,
                org,
                id,
                "IN_TRANSIT",
                "source_finality_requires_review",
            )
            .await?;
        } else if r.try_get::<bool, _>("lookup_requested")? {
            lookup_mint(&mut tx, org, &r).await?;
        }
        db::query("UPDATE fixture_cctp_transfers SET lookup_requested=false,next_due_at=clock_timestamp()+interval '5 seconds' WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        return Ok(());
    }
    if !source_final {
        let code = match p["state"].as_str() {
            Some("unknown_outcome") => "source_burn_unknown_original_lookup_only",
            Some("failed_confirmed_fixture") => "source_failed_no_automatic_reburn",
            Some("expired_fixture") => "source_expired_no_replacement",
            Some("action_required_fixture") => "source_requires_review",
            _ => "source_approval_or_finality_pending",
        };
        phase(
            &mut tx,
            org,
            id,
            if p["dispatch_attempts"].as_i64().unwrap_or(0) > 0 {
                "IN_TRANSIT"
            } else {
                "SOURCE_BURN_PENDING"
            },
            code,
        )
        .await?;
        tx.commit().await?;
        return Ok(());
    }
    let scenario: String = r.try_get("scenario")?;
    if r.try_get::<Option<String>, _>("attestation")?.is_none() {
        let delay:bool=db::query_scalar("SELECT created_at+interval '15 seconds'>clock_timestamp() FROM fixture_cctp_transfers WHERE organization_id=$1 AND id=$2").bind(org).bind(id).fetch_one(&mut *tx).await?;
        if scenario == "attestation_missing" || scenario == "attestation_delayed" && delay {
            phase(
                &mut tx,
                org,
                id,
                "ATTESTATION_PENDING",
                "attestation_not_yet_available_no_source_reburn",
            )
            .await?;
            tx.commit().await?;
            return Ok(());
        }
        let signed: Signed =
            serde_json::from_value(p["signed_envelope"].clone()).map_err(|_| internal())?;
        db::query("UPDATE fixture_cctp_transfers SET lease_owner=$1,lease_until=clock_timestamp()+interval '10 seconds',next_due_at=clock_timestamp()+interval '10 seconds' WHERE organization_id=$2 AND id=$3").bind(owner).bind(org).bind(id).execute(&mut *tx).await?;
        phase(
            &mut tx,
            org,
            id,
            "ATTESTATION_PENDING",
            "internal_fixture_attestation_requested",
        )
        .await?;
        // Override phase scheduling while the bounded external read is in flight.
        db::query("UPDATE fixture_cctp_transfers SET next_due_at=clock_timestamp()+interval '10 seconds' WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        let adapter = azums_signer::client::Adapter::load(&config.environment).map_err(bad)?;
        let result = adapter.attest_cctp(&signed).await;
        let mut tx = pool.begin().await?;
        db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .execute(&mut *tx)
            .await?;
        let fenced:bool=db::query_scalar("SELECT lease_owner=$1 AND lease_until>clock_timestamp() FROM fixture_cctp_transfers WHERE organization_id=$2 AND id=$3").bind(owner).bind(org).bind(id).fetch_one(&mut *tx).await?;
        if !fenced {
            tx.commit().await?;
            return Ok(());
        }
        let accepted = match result {
            Ok(mut att) => {
                if scenario == "attestation_malformed" {
                    att.provider_signature = "00".repeat(64);
                }
                if scenario == "attestation_wrong_context" {
                    att.message.destination_domain = att.message.source_domain;
                }
                accept(&mut tx, org, id, &att).await.is_ok()
            }
            Err(_) => false,
        };
        if !accepted {
            phase(
                &mut tx,
                org,
                id,
                "ATTESTATION_PENDING",
                "unavailable_or_invalid_attestation_held",
            )
            .await?;
        }
        db::query("UPDATE fixture_cctp_transfers SET lease_owner=NULL,lease_until=NULL WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        return Ok(());
    }
    let Some(raw) = r.try_get::<Option<String>, _>("mint_proof")? else {
        phase(
            &mut tx,
            org,
            id,
            "DESTINATION_MINT_PENDING",
            if r.try_get::<Option<String>, _>("mint_approval")?.is_some() {
                "destination_customer_signature_required"
            } else {
                "destination_customer_approval_required"
            },
        )
        .await?;
        tx.commit().await?;
        return Ok(());
    };
    let proof: protocol::MintProof = serde_json::from_str(&raw).map_err(|_| internal())?;
    if !active
        || proof
            .verify(&config.environment, now(&mut tx).await?)
            .is_err()
        || !mint_authorized(&mut tx, org, &r, &proof).await?
    {
        phase(
            &mut tx,
            org,
            id,
            "IN_TRANSIT",
            "destination_authority_changed_signed_hold",
        )
        .await?;
        tx.commit().await?;
        return Ok(());
    }
    let identity = format!(
        "fixture_cctp_mint_{}",
        protocol::digest(&proof).map_err(bad)?
    );
    db::query("INSERT INTO fixture_cctp_mint_dispatches(id,organization_id,transfer_id,proof_sha256,mint_identity) VALUES($1,$2,$3,$4,$5)").bind(Uuid::new_v4()).bind(org).bind(id).bind(crypto::hash(&raw)).bind(&identity).execute(&mut *tx).await?;
    db::query("UPDATE fixture_cctp_transfers SET mint_dispatches=1,mint_identity=$1,phase='MINT_DISPATCHING',result_code='mint_dispatch_committed',lease_owner=$2,lease_until=clock_timestamp()+interval '10 seconds',revision=revision+1,next_due_at=clock_timestamp()+interval '10 seconds' WHERE organization_id=$3 AND id=$4").bind(&identity).bind(owner).bind(org).bind(id).execute(&mut *tx).await?;
    event(&mut tx, org, id).await?;
    tx.commit().await?;
    if scenario == "crash_after_mint_dispatch" && config.faults_enabled {
        tracing::error!(event="cctp_fixture_crash_after_mint_dispatch",transfer_id=%id,alert=true);
        std::process::exit(78);
    }
    // Internal destination network adapter: independently committed effect, then ack.
    if scenario != "mint_unavailable_before_submit" {
        let observed = fact(&proof, &identity, &scenario)?;
        let payload = encode(&observed)?;
        let mut effect = pool.begin().await?;
        let durable:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM fixture_cctp_mint_dispatches WHERE organization_id=$1 AND transfer_id=$2 AND mint_identity=$3 AND proof_sha256=$4)").bind(org).bind(id).bind(&identity).bind(crypto::hash(&raw)).fetch_one(&mut *effect).await?;
        if !durable {
            return Err(denied("durable CCTP mint dispatch required"));
        }
        db::query("INSERT INTO fixture_cctp_network_mints(organization_id,transfer_id,environment,destination_domain,nonce,mint_identity,payload,payload_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING").bind(org).bind(id).bind(&config.environment).bind(proof.template.destination_domain as i32).bind(&proof.template.nonce).bind(&identity).bind(&payload).bind(crypto::hash(&payload)).execute(&mut *effect).await?;
        let actual:String=db::query_scalar("SELECT payload_sha256 FROM fixture_cctp_network_mints WHERE environment=$1 AND destination_domain=$2 AND nonce=$3").bind(&config.environment).bind(proof.template.destination_domain as i32).bind(&proof.template.nonce).fetch_one(&mut *effect).await?;
        if actual != crypto::hash(&payload) {
            return Err(conflict(
                "CCTP fixture nonce already binds different effect",
            ));
        }
        effect.commit().await?;
    }
    let mut tx = pool.begin().await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let fenced:bool=db::query_scalar("SELECT lease_owner=$1 AND lease_until>clock_timestamp() AND phase='MINT_DISPATCHING' FROM fixture_cctp_transfers WHERE organization_id=$2 AND id=$3").bind(owner).bind(org).bind(id).fetch_one(&mut *tx).await?;
    if fenced {
        db::query("UPDATE fixture_cctp_transfers SET lease_owner=NULL,lease_until=NULL WHERE organization_id=$1 AND id=$2").bind(org).bind(id).execute(&mut *tx).await?;
        if matches!(
            scenario.as_str(),
            "mint_commit_then_timeout" | "mint_unavailable_before_submit"
        ) {
            phase(
                &mut tx,
                org,
                id,
                "IN_TRANSIT",
                "mint_submission_unknown_original_lookup_only",
            )
            .await?;
        } else {
            let r = transfer(&mut tx, org, id).await?;
            lookup_mint(&mut tx, org, &r).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
pub async fn tick(
    pool: &PgPool,
    config: &Config,
    owner: Uuid,
) -> std::result::Result<(), &'static str> {
    run(pool, config, owner)
        .await
        .map_err(|_| "CCTP fixture tick failed")
}
