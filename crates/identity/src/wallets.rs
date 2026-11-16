use super::*;
use azums_signer::{client::Adapter, wallet::Provision};

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Create {
    customer_reference: String,
    network_id: String,
    binding_id: Uuid,
    #[serde(default = "success")]
    fixture_scenario: String,
}
fn success() -> String {
    "success".into()
}
pub(super) async fn route(
    conn: &mut PgConnection,
    a: signers::Actor<'_>,
    method: &Method,
    rest: &[&str],
    headers: &HeaderMap,
    body: Value,
) -> Result<Reply> {
    if rest == ["wallets", "capabilities"] && method == Method::GET {
        return Ok(ok(
            json!({"mode":"fixture_only","networks":["solana-mainnet","base-mainnet"],"live_wallet_creation":false,"deposit_addresses":false,"key_control_certified":false,"token_accounts_created":false,"recovery":"read-only lookup by original operation ID; unknown outcomes are not retried","owner":"simulated customer mapping; not proof of on-chain ownership","signer":"verified M11 customer protocol binding, not an asset signer","custody":"no customer asset key generated; development host controls fixture records"}),
        ));
    }
    if rest == ["wallets"] && method == Method::POST {
        let input: Create = parse(body)?;
        let key = headers
            .get("idempotency-key")
            .and_then(|v| v.to_str().ok())
            .filter(|v| {
                (8..=80).contains(&v.len())
                    && v.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
            })
            .ok_or_else(|| {
                bad("Idempotency-Key of 8-80 ASCII letters, digits, underscore or dash required")
            })?;
        let key_hash = crypto::hash(key);
        let encoded = serde_json::to_string(&input).map_err(|_| internal())?;
        let digest = crypto::hash(&encoded);
        let prior=db::query("SELECT id,input_digest FROM customer_wallets WHERE organization_id=$1 AND idempotency_hash=$2").bind(a.org).bind(&key_hash).fetch_optional(&mut *conn).await?;
        if let Some(prior) = prior {
            if prior.try_get::<String, _>("input_digest")? != digest {
                return Err(conflict(
                    "idempotency key already binds a different wallet request",
                ));
            }
            return Ok(ok(
                json!({"wallet_id":prior.try_get::<Uuid,_>("id")?,"replayed":true,"fixture_only":true}),
            ));
        }
        let binding=db::query("SELECT customer_public_key,status,revision,mode,network_id,environment FROM signer_bindings WHERE organization_id=$1 AND id=$2").bind(a.org).bind(input.binding_id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        if binding.try_get::<String, _>("status")? != "connected"
            || binding.try_get::<String, _>("mode")? != "fixture_protocol_signing"
        {
            return Err(denied(
                "connected strict customer protocol binding required",
            ));
        }
        if binding.try_get::<String, _>("network_id")? != input.network_id
            || binding.try_get::<String, _>("environment")? != a.environment
        {
            return Err(bad("wallet network or environment does not match binding"));
        }
        if !risk::wallet_permitted(
            conn,
            a.org,
            input.binding_id,
            &binding.try_get::<String, _>("network_id")?,
        )
        .await?
        {
            return Err(denied("risk hold before wallet provisioning"));
        }
        let request = Provision {
            protocol: "azums-fixture-wallet-v1".into(),
            environment: a.environment.into(),
            organization_id: a.org,
            wallet_id: Uuid::new_v4(),
            customer_reference: input.customer_reference,
            binding_id: input.binding_id,
            binding_revision: binding.try_get("revision")?,
            network_id: input.network_id,
            customer_public_key: binding.try_get("customer_public_key")?,
            fixture_scenario: input.fixture_scenario,
        };
        request.validate(a.environment).map_err(bad)?;
        let exists:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM customer_wallets WHERE organization_id=$1 AND network_id=$2 AND customer_reference=$3)").bind(a.org).bind(&request.network_id).bind(&request.customer_reference).fetch_one(&mut *conn).await?;
        if exists {
            return Err(conflict(
                "customer already mapped on this network; inspect original request",
            ));
        }
        billing_meter::admission(conn, a.org, a.environment, "wallet", request.wallet_id).await?;
        db::query("INSERT INTO customer_wallets(id,organization_id,environment,customer_reference,network_id,binding_id,binding_revision,idempotency_hash,input_digest,provider_request,created_by,actor_key_id,request_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::jsonb,$11,$12,$13)").bind(request.wallet_id).bind(a.org).bind(a.environment).bind(&request.customer_reference).bind(&request.network_id).bind(request.binding_id).bind(request.binding_revision).bind(key_hash).bind(digest).bind(serde_json::to_string(&request).map_err(|_|internal())?).bind(a.user).bind(a.key).bind(a.request).execute(&mut *conn).await?;
        audit(conn,Some(a.org),a.user,"wallet.fixture_provisioning_queued",request.wallet_id,a.request,json!({"actor_key_id":a.key,"network_id":request.network_id,"binding_id":request.binding_id,"fixture_only":true})).await?;
        return Ok(Reply {
            status: StatusCode::ACCEPTED,
            body: json!({"wallet_id":request.wallet_id,"state":"queued","fixture_only":true,"live_deposits_enabled":false}),
            cookie: None,
        });
    }
    if rest.len() == 3 && rest[2] == "reconcile" && method == Method::POST {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Empty {}
        let _: Empty = parse(body)?;
        let id = uid(rest[1])?;
        let row=db::query("SELECT state,provider_request::text FROM customer_wallets WHERE organization_id=$1 AND id=$2 FOR UPDATE").bind(a.org).bind(id).fetch_optional(&mut *conn).await?.ok_or_else(missing)?;
        let state: String = row.try_get("state")?;
        if state == "provisioned_fixture" {
            return Ok(ok(json!({"wallet_id":id,"state":state,"replayed":true})));
        }
        if state != "unknown_outcome" {
            return Err(conflict(
                "only unknown outcomes can be reconciled; wait for dispatch lease recovery",
            ));
        }
        let request: Provision =
            serde_json::from_str(&row.try_get::<String, _>("provider_request")?)
                .map_err(|_| internal())?;
        let receipt = Adapter::load(a.environment)
            .map_err(|_| {
                Error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "fixture provider unavailable",
                )
            })?
            .lookup_wallet(&request)
            .await;
        let found = receipt.is_ok();
        if let Ok(receipt) = receipt {
            db::query("UPDATE customer_wallets SET state='provisioned_fixture',receipt=$1::jsonb,result_code='verified_provider_lookup',updated_at=now() WHERE organization_id=$2 AND id=$3").bind(serde_json::to_string(&receipt).map_err(|_|internal())?).bind(a.org).bind(id).execute(&mut *conn).await?;
        }
        audit(
            conn,
            Some(a.org),
            a.user,
            "wallet.fixture_reconciled",
            id,
            a.request,
            json!({"provider_receipt_verified":found,"external_create_retried":false}),
        )
        .await?;
        return Ok(ok(
            json!({"wallet_id":id,"state":if found{"provisioned_fixture"}else{"unknown_outcome"},"provider_receipt_verified":found,"external_create_retried":false}),
        ));
    }
    if method == Method::GET && (rest.len() == 1 || rest.len() == 2) {
        let target = rest.get(1).map(|v| uid(v)).transpose()?;
        let rows=db::query("SELECT w.id,w.customer_reference,w.network_id,w.binding_id,w.state,w.dispatch_attempts,w.result_code,w.receipt::text,b.status AS signer_status,b.revision=w.binding_revision AS binding_current FROM customer_wallets w JOIN signer_bindings b ON b.organization_id=w.organization_id AND b.id=w.binding_id WHERE w.organization_id=$1 AND ($2::uuid IS NULL OR w.id=$2) ORDER BY w.created_at DESC,w.id DESC LIMIT 200").bind(a.org).bind(target).fetch_all(conn).await?;
        if target.is_some() && rows.is_empty() {
            return Err(missing());
        }
        let mut wallets = vec![];
        for r in rows {
            let state: String = r.try_get("state")?;
            let receipt: Option<String> = r.try_get("receipt")?;
            let evidence: Option<Value> = receipt
                .map(|s| serde_json::from_str(&s))
                .transpose()
                .map_err(|_| internal())?;
            wallets.push(json!({"id":r.try_get::<Uuid,_>("id")?,"customer_reference":r.try_get::<String,_>("customer_reference")?,"network_id":r.try_get::<String,_>("network_id")?,"binding_id":r.try_get::<Uuid,_>("binding_id")?,"state":state,"dispatch_attempts":r.try_get::<i32,_>("dispatch_attempts")?,"result_code":r.try_get::<String,_>("result_code")?,"fixture_binding_current":r.try_get::<String,_>("signer_status")?=="connected" && r.try_get::<bool,_>("binding_current")?,"receipt":evidence,"address":Value::Null,"token_accounts_created":false,"live_deposits_enabled":false,"key_control_certified":false,"fixture_only":true}));
        }
        return Ok(ok(
            json!({"wallets":wallets,"limit":200,"fixture_only":true}),
        ));
    }
    Err(missing())
}

/// Dispatch is committed before contacting the provider. Expired claims become
/// unknown; they are never reclaimed for another create call.
pub async fn tick(
    pool: &PgPool,
    environment: &str,
    owner: Uuid,
) -> std::result::Result<(), &'static str> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "wallet recovery transaction")?;
    db::query("UPDATE customer_wallets SET state='unknown_outcome',lease_owner=NULL,lease_until=NULL,result_code='dispatch_lease_expired',updated_at=now() WHERE environment=$1 AND state='dispatching' AND lease_until<now()").bind(environment).execute(&mut *tx).await.map_err(|_|"wallet recovery")?;
    tx.commit().await.map_err(|_| "wallet recovery commit")?;
    let org:Option<Uuid>=db::query_scalar("SELECT organization_id FROM customer_wallets WHERE environment=$1 AND state='queued' ORDER BY created_at LIMIT 1").bind(environment).fetch_optional(pool).await.map_err(|_|"wallet candidate")?;
    let Some(org) = org else { return Ok(()) };
    let mut tx = pool.begin().await.map_err(|_| "wallet claim transaction")?;
    let active: bool =
        db::query_scalar("SELECT status='active' FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(org)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| "wallet organization")?;
    let row=db::query("SELECT w.id,w.provider_request::text,EXISTS(SELECT 1 FROM iam_memberships m JOIN iam_users u ON u.id=m.user_id WHERE m.organization_id=w.organization_id AND m.user_id=w.created_by AND m.active AND m.role IN ('owner','admin','developer','operator') AND u.email_verified AND u.mfa_cipher IS NOT NULL) AND (w.actor_key_id IS NULL OR EXISTS(SELECT 1 FROM iam_api_keys k WHERE k.id=w.actor_key_id AND k.organization_id=w.organization_id AND k.created_by=w.created_by AND k.revoked_at IS NULL AND k.expires_at>now() AND k.scopes @> ARRAY['organization:read','wallets:read','wallets:write'])) AND b.status='connected' AND b.mode='fixture_protocol_signing' AND b.revision=w.binding_revision AS authorized FROM customer_wallets w JOIN signer_bindings b ON b.id=w.binding_id AND b.organization_id=w.organization_id WHERE w.organization_id=$1 AND w.state='queued' ORDER BY w.created_at FOR UPDATE OF w SKIP LOCKED LIMIT 1").bind(org).fetch_optional(&mut *tx).await.map_err(|_|"wallet claim")?;
    let Some(row) = row else {
        tx.commit().await.map_err(|_| "wallet empty claim")?;
        return Ok(());
    };
    let id: Uuid = row.try_get("id").map_err(|_| "wallet id")?;
    if !active
        || !row
            .try_get::<bool, _>("authorized")
            .map_err(|_| "wallet authorization")?
    {
        db::query("UPDATE customer_wallets SET state='cancelled_authorization',result_code='authorization_changed',updated_at=now() WHERE id=$1").bind(id).execute(&mut *tx).await.map_err(|_|"wallet cancellation")?;
        tx.commit()
            .await
            .map_err(|_| "wallet cancellation commit")?;
        return Ok(());
    }
    let request: Provision = serde_json::from_str(
        &row.try_get::<String, _>("provider_request")
            .map_err(|_| "wallet request read")?,
    )
    .map_err(|_| "wallet request invalid")?;
    if !risk::wallet_permitted(&mut tx, org, request.binding_id, &request.network_id)
        .await
        .map_err(|_| "wallet risk gate")?
    {
        db::query("UPDATE customer_wallets SET state='cancelled_authorization',result_code='risk_hold_before_dispatch',updated_at=now() WHERE id=$1").bind(id).execute(&mut *tx).await.map_err(|_|"wallet risk hold")?;
        tx.commit().await.map_err(|_| "wallet risk commit")?;
        return Ok(());
    }
    db::query("UPDATE customer_wallets SET state='dispatching',dispatch_attempts=1,lease_owner=$1,lease_until=now()+interval '10 seconds',result_code='dispatch_started',updated_at=now() WHERE id=$2").bind(owner).bind(id).execute(&mut *tx).await.map_err(|_|"wallet dispatch")?;
    tx.commit().await.map_err(|_| "wallet dispatch commit")?;
    if request.fixture_scenario == "crash_after_dispatch"
        && std::env::var("AZUMS_FAULTS_ENABLED").as_deref() == Ok("true")
    {
        tracing::error!(event="wallet_fixture_crash_after_dispatch",wallet_id=%id,alert=true);
        std::process::exit(76);
    }
    let receipt = match Adapter::load(environment) {
        Ok(adapter) => adapter.provision_wallet(&request).await,
        Err(e) => Err(e),
    };
    let (state, code, evidence) = match receipt {
        Ok(receipt) => (
            "provisioned_fixture",
            "verified_fixture_receipt",
            Some(serde_json::to_string(&receipt).map_err(|_| "wallet receipt encode")?),
        ),
        Err(_) => ("unknown_outcome", "provider_outcome_unconfirmed", None),
    };
    let changed=db::query("UPDATE customer_wallets SET state=$1,result_code=$2,receipt=$3::jsonb,lease_owner=NULL,lease_until=NULL,updated_at=now() WHERE id=$4 AND state='dispatching' AND lease_owner=$5 AND lease_until>now()").bind(state).bind(code).bind(evidence).bind(id).bind(owner).execute(pool).await.map_err(|_|"wallet completion")?;
    if changed.rows_affected() == 0 {
        tracing::warn!(event="wallet_fixture_stale_completion_fenced",wallet_id=%id,organization_id=%org);
    } else {
        tracing::info!(event="wallet_fixture_dispatch_observed",wallet_id=%id,organization_id=%org,outcome=state,mainnet_enabled=false);
    }
    Ok(())
}
