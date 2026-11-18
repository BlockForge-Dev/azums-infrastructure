//! Merchant capability is distinct from a provider's currency list and card FX.
use super::*;
use azums_providers::fx::{Rate, ReferenceRates};
use serde::Deserialize;

pub fn catalog() -> std::result::Result<Value, &'static str> {
    let mut value: Value =
        serde_json::from_str(include_str!("../config/payment-currencies-v1.json"))
            .map_err(|_| "payment currency metadata unavailable")?;
    // No merchant eligibility is inferred from this global reference list.
    for entry in value["currencies"]
        .as_array_mut()
        .ok_or("currency list missing")?
    {
        entry["merchant_verified"] = json!(false);
        entry["checkout_enabled"] = json!(false);
        entry["status"] = json!("merchant_enablement_not_verified");
    }
    value["merchant_country"] = json!("NG");
    value["production_collections_enabled"] = json!(false);
    Ok(value)
}
fn supported(code: &str) -> bool {
    matches!(code, "USD" | "NGN" | "GHS" | "ZAR" | "KES" | "XOF")
}
fn now() -> Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| internal())
}
async fn rates(state: &IdentityState) -> Result<(Uuid, ReferenceRates)> {
    let mut tx = state.pool.begin().await?;
    // Cross-process serialization and bounded transport avoid a request storm.
    db::query("SELECT pg_advisory_xact_lock(6169202601180030)")
        .execute(&mut *tx)
        .await?;
    let epoch = now()?;
    if let Some((id, doc)) = db::query_as::<_,(Uuid,String)>("SELECT id,document FROM commercial_fx_observations WHERE observed_at>now()-interval '1 hour' ORDER BY observed_at DESC LIMIT 1").fetch_optional(&mut *tx).await? {
        let rates: ReferenceRates = serde_json::from_str(&doc).map_err(|_| internal())?;
        rates.validate(epoch).map_err(|_| Error(StatusCode::SERVICE_UNAVAILABLE,"reference FX is stale"))?;
        tx.commit().await?;
        return Ok((id,rates));
    }
    let (rates, doc) = azums_providers::fx::fetch_reference_rates(epoch)
        .await
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "reference FX unavailable; no substituted conversion",
            )
        })?;
    let id = Uuid::new_v4();
    db::query("INSERT INTO commercial_fx_observations(id,source,source_epoch,document,document_sha256) VALUES($1,'exchangerate-api-open-usd',$2,$3,$4)").bind(id).bind(i64::try_from(rates.time_last_update_unix).map_err(|_|internal())?).bind(&doc).bind(crypto::hash(&doc)).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok((id, rates))
}
async fn read(state: &IdentityState, org: Uuid, id: Uuid) -> Result<Value> {
    let row=db::query("SELECT document,expires_at>now() AS unexpired FROM commercial_currency_quotes WHERE organization_id=$1 AND environment=$2 AND id=$3").bind(org).bind(&state.config.environment).bind(id).fetch_optional(&state.pool).await?.ok_or_else(missing)?;
    let mut result: Value =
        serde_json::from_str(&row.try_get::<String, _>("document")?).map_err(|_| internal())?;
    result["unexpired"] = json!(row.try_get::<bool, _>("unexpired")?);
    Ok(result)
}
pub(super) async fn route(
    state: &IdentityState,
    org: Uuid,
    parts: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Value> {
    if let ["billing", "quotes", id] = parts {
        return read(state, org, uid(id)?).await;
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        plan_id: String,
        interval: String,
        currency: String,
        catalog_version: String,
    }
    let input: Input = parse(body)?;
    if !supported(&input.currency)
        || !matches!(input.interval.as_str(), "monthly" | "annually")
        || !matches!(input.plan_id.as_str(), "launch" | "growth" | "scale")
    {
        return Err(bad("choose a supported currency, paid plan and interval"));
    }
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            (8..=80).contains(&v.len())
                && v.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
        .ok_or_else(|| bad("original Idempotency-Key required"))?;
    let key = crypto::hash(key);
    let sha = crypto::hash(&format!(
        "{}:{}:{}:{}",
        input.catalog_version, input.plan_id, input.interval, input.currency
    ));
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM commercial_currency_quotes WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3").bind(org).bind(&state.config.environment).bind(&key).fetch_optional(&state.pool).await? {
        if original!=sha{return Err(conflict("idempotency key identifies another currency quote"));}
        return read(state,org,id).await;
    }
    let c = super::pricing::catalog().map_err(|_| internal())?;
    if input.catalog_version != c.version {
        return Err(conflict("catalog changed; review current terms"));
    }
    let p = c
        .plans
        .iter()
        .find(|p| p.id == input.plan_id)
        .ok_or_else(missing)?;
    let price = if input.interval == "monthly" {
        &p.monthly_minor
    } else {
        &p.annual_minor
    };
    let price = price.as_ref().ok_or_else(internal)?;
    let usd = price.parse::<u64>().map_err(|_| internal())?;
    let (observation, rate, source_epoch) = if input.currency == "USD" {
        (
            None,
            Rate {
                numerator: 1,
                denominator: 1,
            },
            None,
        )
    } else {
        let (id, rates) = rates(state).await?;
        (
            Some(id),
            rates.rate(&input.currency).map_err(|_| {
                Error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "requested FX pair unavailable",
                )
            })?,
            Some(rates.time_last_update_unix),
        )
    };
    let amount = rate
        .paystack_amount(usd, &input.currency)
        .map_err(|_| bad("currency quote exceeds exact amount bounds"))?;
    let mut tx = state.pool.begin().await?;
    // Recheck tenant permission after the external read, under the tenant lock.
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
    if !active {
        return Err(denied("organization is suspended"));
    }
    let principal =
        super::operations::authenticate_org(&mut tx, headers, org, &state.config).await?;
    super::operations::require(&principal, "billing:read", false)?;
    super::operations::require(&principal, "billing:write", true)?;
    let user = session(&mut tx, headers, true, &state.config)
        .await?
        .user_id;
    if let Some((id,original))=db::query_as::<_,(Uuid,String)>("SELECT id,request_sha256 FROM commercial_currency_quotes WHERE organization_id=$1 AND environment=$2 AND idempotency_hash=$3").bind(org).bind(&state.config.environment).bind(&key).fetch_optional(&mut *tx).await?{
        if original!=sha{return Err(conflict("idempotency key identifies another quote"));}
        tx.commit().await?;return read(state,org,id).await;
    }
    let id = Uuid::new_v4();
    let created: i64 =
        db::query_scalar("SELECT extract(epoch FROM transaction_timestamp())::bigint")
            .fetch_one(&mut *tx)
            .await?;
    let doc = json!({"id":id,"environment":state.config.environment,"catalog_version":c.version,"plan_id":input.plan_id,"interval":input.interval,"catalog_currency":"USD","catalog_amount_minor":price,"currency":input.currency,"provider_amount_minor":amount.to_string(),"provider_decimals":2,"currency_decimals":if input.currency=="XOF"{0}else{2},"rate_numerator":rate.numerator.to_string(),"rate_denominator":rate.denominator.to_string(),"fx_source":if observation.is_some(){"ExchangeRate-API daily reference"}else{"USD catalog"},"fx_attribution":if observation.is_some(){Some("https://www.exchangerate-api.com")}else{None},"fx_source_epoch":source_epoch,"created_epoch":created,"expires_epoch":created+600,"rounding":if input.currency=="XOF"{"up_to_whole_currency_unit"}else{"up_to_provider_minor_unit"},"quote_kind":"reference_preview","merchant_verified":false,"checkout_enabled":false,"renewal_authorized":false,"variable_usage_collection_authorized":false,"production_collections_enabled":false});
    let encoded = serde_json::to_string(&doc).map_err(|_| internal())?;
    db::query("INSERT INTO commercial_currency_quotes(id,organization_id,created_by,environment,idempotency_hash,request_sha256,catalog_version,plan_id,interval,catalog_currency,catalog_amount_minor,currency,provider_amount_minor,rate_numerator,rate_denominator,fx_observation_id,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,'USD',$10::text::numeric,$11,$12::text::numeric,$13,$14,$15,$16,$17)").bind(id).bind(org).bind(user).bind(&state.config.environment).bind(key).bind(sha).bind(&c.version).bind(&input.plan_id).bind(&input.interval).bind(price).bind(&input.currency).bind(amount.to_string()).bind(rate.numerator.to_string()).bind(rate.denominator.to_string()).bind(observation).bind(&encoded).bind(crypto::hash(&encoded)).execute(&mut *tx).await?;
    tx.commit().await?;
    read(state, org, id).await
}

#[cfg(test)]
pub(super) async fn assert_quote_boundaries(state: &IdentityState, org: Uuid, buyer: Uuid) {
    fn need<T, E>(v: std::result::Result<T, E>) -> T {
        v.unwrap_or_else(|_| panic!("isolated quote boundary"))
    }
    let pool = &state.pool;
    need(
        db::query("UPDATE iam_users SET email_verified=true,mfa_cipher=$2 WHERE id=$1")
            .bind(buyer)
            .bind(vec![1_u8])
            .execute(pool)
            .await,
    );
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(org)
        .bind(buyer)
        .execute(pool)
        .await,
    );
    let token = "a".repeat(64);
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(buyer)
        .bind(crypto::hash(&token))
        .execute(pool)
        .await,
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        "cookie",
        need(HeaderValue::from_str(&format!(
            "__Host-azums_session={token}"
        ))),
    );
    headers.insert(
        "idempotency-key",
        HeaderValue::from_static("original-local-quote"),
    );
    let body = json!({"plan_id":"launch","interval":"monthly","currency":"USD","catalog_version":need(super::pricing::catalog()).version});
    let quote = need(
        super::paystack::route(
            state,
            &Method::POST,
            org,
            &["billing", "quotes"],
            &headers,
            body.clone(),
        )
        .await,
    );
    assert_eq!(quote["catalog_amount_minor"], "9900");
    assert_eq!(quote["provider_amount_minor"], "9900");
    assert_eq!(quote["checkout_enabled"], false);
    assert_eq!(quote["renewal_authorized"], false);
    let duplicate = need(
        super::paystack::route(
            state,
            &Method::POST,
            org,
            &["billing", "quotes"],
            &headers,
            body.clone(),
        )
        .await,
    );
    assert_eq!(quote["id"], duplicate["id"]);
    let mut altered = body.clone();
    altered["currency"] = json!("NGN");
    assert!(
        super::paystack::route(
            state,
            &Method::POST,
            org,
            &["billing", "quotes"],
            &headers,
            altered
        )
        .await
        .is_err()
    );
    let mut unsupported = body.clone();
    unsupported["currency"] = json!("JPY");
    assert!(
        super::paystack::route(
            state,
            &Method::POST,
            org,
            &["billing", "quotes"],
            &headers,
            unsupported
        )
        .await
        .is_err()
    );
    let other: Uuid = need(
        db::query_scalar("SELECT id FROM organizations WHERE id<>$1 LIMIT 1")
            .bind(org)
            .fetch_one(pool)
            .await,
    );
    let id = need(uid(quote["id"].as_str().unwrap_or("")));
    assert!(read(state, other, id).await.is_err());
    assert!(
        super::paystack::route(
            state,
            &Method::GET,
            other,
            &["billing", "quotes", &id.to_string()],
            &headers,
            Value::Null
        )
        .await
        .is_err()
    );
    assert!(
        db::query("UPDATE commercial_currency_quotes SET provider_amount_minor=1 WHERE id=$1")
            .bind(id)
            .execute(pool)
            .await
            .is_err()
    );
    assert!(
        db::query("DELETE FROM commercial_currency_quotes WHERE id=$1")
            .bind(id)
            .execute(pool)
            .await
            .is_err()
    );
    need(
        db::query("UPDATE iam_sessions SET mfa_verified=false WHERE user_id=$1")
            .bind(buyer)
            .execute(pool)
            .await,
    );
    assert!(
        super::paystack::route(
            state,
            &Method::POST,
            org,
            &["billing", "quotes"],
            &headers,
            body
        )
        .await
        .is_err(),
        "MFA cannot be bypassed by a quote request"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn global_support_never_asserts_merchant_enablement() {
        let c = catalog().unwrap_or_else(|_| panic!("catalog"));
        let list = c["currencies"].as_array().unwrap_or_else(|| panic!("list"));
        assert_eq!(list.len(), 6);
        for v in list {
            assert_eq!(v["checkout_enabled"], false);
            assert_eq!(v["merchant_verified"], false);
            assert!(supported(v["code"].as_str().unwrap_or("")));
        }
        for v in ["JPY", "CNY", "INR", "EUR", "BTC", ""] {
            assert!(!supported(v));
        }
        assert_eq!(c["production_collections_enabled"], false);
    }
}
