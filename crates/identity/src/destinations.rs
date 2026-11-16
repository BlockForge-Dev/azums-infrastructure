use super::*;
use azums_signer::{
    client::Adapter,
    wallet::{Provision, WalletReceipt},
};

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    wallet_id: Uuid,
    asset_id: String,
    asset_version: String,
    model: String,
}
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    event_id: Uuid,
    provider_wallet_reference: String,
    network_id: String,
    asset_id: String,
    asset_version: String,
    token_identifier: String,
    amount_raw: String,
    account_status: String,
}
fn validate(input: &Observation) -> Result<()> {
    if input.event_id.is_nil()
        || !input
            .provider_wallet_reference
            .strip_prefix("fixture_provisioned_")
            .is_some_and(|s| {
                s.len() == 32
                    && s.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
    {
        return Err(bad(
            "fixture event identity and provider wallet reference required",
        ));
    }
    let asset = azums_registry::asset(&input.asset_id, &input.asset_version).map_err(bad)?;
    if asset.network_id != input.network_id
        || asset.token_identifier != input.token_identifier
        || input.amount_raw == "0"
        || (input.account_status == "fixture_rent_required" && input.network_id != "solana-mainnet")
        || !matches!(
            input.account_status.as_str(),
            "fixture_funded" | "fixture_unfunded" | "fixture_rent_required"
        )
    {
        return Err(bad(
            "exact asset/network/token, positive raw units and explicit fixture account status required",
        ));
    }
    azums_registry::to_decimal(&input.amount_raw, &asset).map_err(bad)?;
    Ok(())
}
pub(super) async fn route(
    conn: &mut PgConnection,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    if !matches!(a.environment, "local" | "sandbox") {
        return Err(denied(
            "fixture attribution is unavailable outside development",
        ));
    }
    if rest == ["deposit-destinations", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"supported_models":["fixture_wallet_asset"],"address_derivation":false,"receiving_address":Value::Null,"token_accounts_created":false,"rent_lamports":Value::Null,"base_account_model":"unverified","live_deposits_enabled":false,"key_control_certified":false,"source_mode":"synthetic_fixture","ledger_credits":false}),
        ));
    }
    if rest == ["deposit-destinations"] && method == Method::POST {
        let input: Assignment = parse(body)?;
        if input.model != "fixture_wallet_asset" {
            return Err(bad(
                "unsupported address derivation/model; certified provider destination required",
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
            .ok_or_else(|| bad("Idempotency-Key of 8-80 safe ASCII characters required"))?;
        let key_hash = crypto::hash(key);
        let digest = crypto::hash(&serde_json::to_string(&input).map_err(|_| internal())?);
        let prior=db::query("SELECT id,input_digest FROM fixture_deposit_destinations WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&key_hash).fetch_optional(&mut *conn).await?;
        if let Some(row) = prior {
            if row.try_get::<String, _>("input_digest")? != digest {
                return Err(conflict("idempotency key binds another assignment"));
            }
            return Ok(ok(
                json!({"destination_id":row.try_get::<Uuid,_>("id")?,"replayed":true,"receiving_address":Value::Null,"live_deposits_enabled":false}),
            ));
        }
        let asset = azums_registry::asset(&input.asset_id, &input.asset_version).map_err(bad)?;
        let row=db::query("SELECT w.customer_reference,w.environment,w.network_id,w.state,w.provider_request::text,w.receipt::text,b.status AS binding_status,b.revision=w.binding_revision AS binding_current FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND w.id=$2").bind(a.org).bind(input.wallet_id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        if row.try_get::<String, _>("state")? != "provisioned_fixture"
            || row.try_get::<String, _>("binding_status")? != "connected"
            || !row.try_get::<bool, _>("binding_current")?
        {
            return Err(denied(
                "verified fixture wallet and current strict customer binding required",
            ));
        }
        if row.try_get::<String, _>("network_id")? != asset.network_id
            || row.try_get::<String, _>("environment")? != a.environment
        {
            return Err(bad("wallet does not match asset network or environment"));
        }
        let request: Provision =
            serde_json::from_str(&row.try_get::<String, _>("provider_request")?)
                .map_err(|_| internal())?;
        let receipt: WalletReceipt =
            serde_json::from_str(&row.try_get::<String, _>("receipt")?).map_err(|_| internal())?;
        let adapter = Adapter::load(a.environment).map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "fixture verification configuration unavailable",
            )
        })?;
        receipt
            .verify(&request, &adapter.public_key, a.environment)
            .map_err(|_| denied("wallet provider evidence cannot be verified"))?;
        let exists:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM fixture_deposit_destinations WHERE organization_id=$1 AND network_id=$2 AND provider_wallet_reference=$3 AND token_identifier=$4)").bind(a.org).bind(&asset.network_id).bind(&receipt.provider_wallet_reference).bind(&asset.token_identifier).fetch_one(&mut *conn).await?;
        if exists {
            return Err(conflict(
                "wallet/token destination already assigned; it cannot be reused or reassigned",
            ));
        }
        let id = Uuid::new_v4();
        billing_meter::admission(conn, a.org, a.environment, "destination", id).await?;
        db::query("INSERT INTO fixture_deposit_destinations(id,organization_id,environment,wallet_id,customer_reference,network_id,asset_id,asset_version,token_identifier,provider_wallet_reference,model,idempotency_hash,input_digest,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)").bind(id).bind(a.org).bind(a.environment).bind(input.wallet_id).bind(row.try_get::<String,_>("customer_reference")?).bind(&asset.network_id).bind(&input.asset_id).bind(&input.asset_version).bind(&asset.token_identifier).bind(&receipt.provider_wallet_reference).bind(&input.model).bind(key_hash).bind(digest).bind(a.user).bind(a.key).bind(a.request).execute(&mut *conn).await?;
        audit(conn,Some(a.org),a.user,"destination.fixture_assigned",id,a.request,json!({"wallet_id":input.wallet_id,"asset_id":input.asset_id,"live_deposits_enabled":false})).await?;
        return Ok(created(
            json!({"destination_id":id,"provider_wallet_reference":receipt.provider_wallet_reference,"receiving_address":Value::Null,"token_accounts_created":false,"rent_lamports":Value::Null,"live_deposits_enabled":false,"mode":"fixture_wallet_asset"}),
        ));
    }
    if rest == ["deposit-destinations", "observations"] && method == Method::POST {
        let input: Observation = parse(body)?;
        validate(&input)?;
        let digest = crypto::hash(&serde_json::to_string(&input).map_err(|_| internal())?);
        let prior=db::query("SELECT id,input_digest FROM fixture_deposit_observations WHERE organization_id=$1 AND event_id=$2").bind(a.org).bind(input.event_id).fetch_optional(&mut *conn).await?;
        if let Some(row) = prior {
            if row.try_get::<String, _>("input_digest")? != digest {
                return Err(conflict(
                    "event identity already binds different attribution evidence",
                ));
            }
            return Ok(ok(
                json!({"observation_id":row.try_get::<Uuid,_>("id")?,"replayed":true,"credited":false,"source_mode":"synthetic_fixture"}),
            ));
        }
        let row=db::query("SELECT id,customer_reference FROM fixture_deposit_destinations WHERE organization_id=$1 AND environment=$2 AND network_id=$3 AND provider_wallet_reference=$4 AND asset_id=$5 AND asset_version=$6 AND token_identifier=$7").bind(a.org).bind(a.environment).bind(&input.network_id).bind(&input.provider_wallet_reference).bind(&input.asset_id).bind(&input.asset_version).bind(&input.token_identifier).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        let destination: Uuid = row.try_get("id")?;
        let id = Uuid::new_v4();
        let status = match input.account_status.as_str() {
            "fixture_funded" => "attributed_fixture",
            "fixture_unfunded" => "blocked_fixture_unfunded",
            _ => "blocked_fixture_rent_required",
        };
        db::query("INSERT INTO fixture_deposit_observations(id,organization_id,destination_id,event_id,input_digest,amount_raw,account_status,status,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(id).bind(a.org).bind(destination).bind(input.event_id).bind(digest).bind(&input.amount_raw).bind(&input.account_status).bind(status).bind(a.user).bind(a.key).bind(a.request).execute(&mut *conn).await?;
        audit(conn,Some(a.org),a.user,"destination.fixture_observation",id,a.request,json!({"destination_id":destination,"event_id":input.event_id,"fixture_status":status,"credited":false})).await?;
        return Ok(created(
            json!({"observation_id":id,"destination_id":destination,"customer_reference":row.try_get::<String,_>("customer_reference")?,"status":status,"credited":false,"source_mode":"synthetic_fixture","rent_lamports":Value::Null}),
        ));
    }
    if method == Method::GET
        && rest.get(1) == Some(&"observations")
        && (rest.len() == 2 || rest.len() == 3)
    {
        let id = rest.get(2).map(|v| uid(v)).transpose()?;
        let rows=db::query("SELECT o.id,o.event_id,o.destination_id,o.amount_raw,o.account_status,o.status,d.customer_reference,d.network_id,d.asset_id,d.asset_version,d.provider_wallet_reference FROM fixture_deposit_observations o JOIN fixture_deposit_destinations d ON d.organization_id=o.organization_id AND d.id=o.destination_id WHERE o.organization_id=$1 AND ($2::uuid IS NULL OR o.id=$2) ORDER BY o.created_at DESC,o.id DESC LIMIT 200").bind(a.org).bind(id).fetch_all(conn).await?;
        if id.is_some() && rows.is_empty() {
            return Err(missing());
        }
        let mut records = vec![];
        for row in rows {
            records.push(json!({"id":row.try_get::<Uuid,_>("id")?,"event_id":row.try_get::<Uuid,_>("event_id")?,"destination_id":row.try_get::<Uuid,_>("destination_id")?,"customer_reference":row.try_get::<String,_>("customer_reference")?,"network_id":row.try_get::<String,_>("network_id")?,"asset_id":row.try_get::<String,_>("asset_id")?,"asset_version":row.try_get::<String,_>("asset_version")?,"provider_wallet_reference":row.try_get::<String,_>("provider_wallet_reference")?,"amount_raw":row.try_get::<String,_>("amount_raw")?,"account_status":row.try_get::<String,_>("account_status")?,"status":row.try_get::<String,_>("status")?,"credited":false,"source_mode":"synthetic_fixture","rent_lamports":Value::Null}));
        }
        return Ok(ok(
            json!({"observations":records,"limit":200,"live_deposits_enabled":false}),
        ));
    }
    if method == Method::GET && (rest.len() == 1 || rest.len() == 2) {
        let id = rest.get(1).map(|v| uid(v)).transpose()?;
        let rows=db::query("SELECT d.id,d.wallet_id,d.customer_reference,d.network_id,d.asset_id,d.asset_version,d.token_identifier,d.provider_wallet_reference,b.status='connected' AND b.revision=w.binding_revision AS binding_current FROM fixture_deposit_destinations d JOIN customer_wallets w ON w.organization_id=d.organization_id AND w.id=d.wallet_id JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE d.organization_id=$1 AND ($2::uuid IS NULL OR d.id=$2) ORDER BY d.created_at DESC,d.id DESC LIMIT 200").bind(a.org).bind(id).fetch_all(conn).await?;
        if id.is_some() && rows.is_empty() {
            return Err(missing());
        }
        let mut records = vec![];
        for row in rows {
            records.push(json!({"id":row.try_get::<Uuid,_>("id")?,"wallet_id":row.try_get::<Uuid,_>("wallet_id")?,"customer_reference":row.try_get::<String,_>("customer_reference")?,"network_id":row.try_get::<String,_>("network_id")?,"asset_id":row.try_get::<String,_>("asset_id")?,"asset_version":row.try_get::<String,_>("asset_version")?,"token_identifier":row.try_get::<String,_>("token_identifier")?,"provider_wallet_reference":row.try_get::<String,_>("provider_wallet_reference")?,"fixture_binding_current":row.try_get::<bool,_>("binding_current")?,"model":"fixture_wallet_asset","receiving_address":Value::Null,"token_accounts_created":false,"rent_lamports":Value::Null,"live_deposits_enabled":false,"key_control_certified":false}));
        }
        return Ok(ok(
            json!({"destinations":records,"limit":200,"source_mode":"synthetic_fixture","live_deposits_enabled":false}),
        ));
    }
    Err(missing())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixture_observations_require_exact_asset_identity_and_integer_amounts() {
        let asset = azums_registry::asset("USDT_SOL", "2026-11-12.1")
            .unwrap_or_else(|_| panic!("fixture registry unavailable"));
        let mut value = Observation {
            event_id: Uuid::new_v4(),
            provider_wallet_reference: format!("fixture_provisioned_{}", Uuid::new_v4().simple()),
            network_id: asset.network_id.clone(),
            asset_id: "USDT_SOL".into(),
            asset_version: "2026-11-12.1".into(),
            token_identifier: asset.token_identifier.clone(),
            amount_raw: "18446744073709551615".into(),
            account_status: "fixture_funded".into(),
        };
        assert!(validate(&value).is_ok());
        for amount in ["0", "1.2", "1e3", "18446744073709551616", "-1"] {
            value.amount_raw = amount.into();
            assert!(validate(&value).is_err());
        }
        value.amount_raw = "1".into();
        value.token_identifier = "spoofed_mint".into();
        assert!(validate(&value).is_err());
        value.token_identifier = asset.token_identifier;
        value.network_id = "base-mainnet".into();
        assert!(validate(&value).is_err());
    }
    #[test]
    fn addresses_private_keys_and_customer_reassignment_are_not_inputs() {
        let request = json!({"wallet_id":Uuid::new_v4(),"asset_id":"USDC_BASE","asset_version":"2026-11-12.1","model":"fixture_wallet_asset","customer_reference":"another_customer"});
        assert!(serde_json::from_value::<Assignment>(request).is_err());
        assert!(serde_json::from_value::<Observation>(json!({"event_id":Uuid::new_v4(),"private_key":"rejected","transaction_signature":"not_chain_evidence"})).is_err());
    }
}
