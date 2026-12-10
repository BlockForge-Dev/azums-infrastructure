//! Tenant-scoped testnet provisioning admission and holder proof.
//! Provider execution belongs to the isolated provisioner, after durable dispatch.
use super::*;
use azums_providers::browser_key::{self, BrowserProof};
use serde::Deserialize;
use std::collections::HashSet;

pub(super) mod dashboard;

const MAX_ITEMS: usize = 100;

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Ownership {
    BusinessOwned,
    CustomerOwned,
}

impl Ownership {
    fn as_str(&self) -> &'static str {
        match self {
            Self::BusinessOwned => "business_owned",
            Self::CustomerOwned => "customer_owned",
        }
    }
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Item {
    customer_reference: String,
    ownership_kind: Ownership,
    public_key: String,
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    items: Vec<Item>,
}

struct Job {
    id: Uuid,
    batch_id: Uuid,
    actor_id: Uuid,
    customer_reference: String,
    ownership_kind: String,
    public_key: String,
    challenge: String,
    credential_expires_epoch: i64,
    expires_epoch: i64,
    credential_current: bool,
    job_current: bool,
    registered: bool,
    dispatched: bool,
    native_state: Option<String>,
    accounts: String,
}

impl db::FromRow<'_, db::postgres::PgRow> for Job {
    fn from_row(row: &db::postgres::PgRow) -> std::result::Result<Self, db::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            batch_id: row.try_get("batch_id")?,
            actor_id: row.try_get("actor_id")?,
            customer_reference: row.try_get("customer_reference")?,
            ownership_kind: row.try_get("ownership_kind")?,
            public_key: row.try_get("public_key")?,
            challenge: row.try_get("challenge")?,
            credential_expires_epoch: row.try_get("credential_expires_epoch")?,
            expires_epoch: row.try_get("expires_epoch")?,
            credential_current: row.try_get("credential_current")?,
            job_current: row.try_get("job_current")?,
            registered: row.try_get("registered")?,
            dispatched: row.try_get("dispatched")?,
            native_state: row.try_get("native_state")?,
            accounts: row.try_get("accounts")?,
        })
    }
}

const JOB_FIELDS: &str = r#"
SELECT j.id, j.batch_id, b.actor_id, j.customer_reference, j.ownership_kind,
       j.public_key, j.challenge,
       floor(extract(epoch FROM j.credential_expires_at))::bigint AS credential_expires_epoch,
       floor(extract(epoch FROM j.expires_at))::bigint AS expires_epoch,
       j.credential_expires_at > clock_timestamp() AS credential_current,
       j.expires_at > clock_timestamp() AS job_current,
       EXISTS (SELECT 1 FROM native_browser_wallet_registrations r
               WHERE r.organization_id=j.organization_id AND r.enrollment_id=j.id) AS registered,
       EXISTS (SELECT 1 FROM native_wallet_scale_dispatches d
               WHERE d.organization_id=j.organization_id AND d.job_id=j.id) AS dispatched,
       e.state AS native_state,
       COALESCE((SELECT json_agg(json_build_object(
                  'id', a.id, 'network', a.network, 'address', a.address,
                  'last_observed_at', (SELECT max(o.observed_at) FROM native_wallet_observations o
                     WHERE o.organization_id=a.organization_id AND o.wallet_id=a.id))
                  ORDER BY a.network)::text FROM native_wallet_accounts a
                 WHERE a.organization_id=j.organization_id AND a.enrollment_id=j.id), '[]') AS accounts
FROM native_wallet_scale_jobs j
JOIN native_wallet_scale_batches b ON b.organization_id=j.organization_id AND b.id=j.batch_id
LEFT JOIN native_wallet_enrollments e ON e.organization_id=j.organization_id AND e.id=j.id
"#;

impl Job {
    fn challenge_document(&self, org: Uuid) -> String {
        json!({
            "purpose": "AZUMS_WALLET_PROVISIONING_V1",
            "organization_id": org,
            "job_id": self.id,
            "customer_reference": self.customer_reference,
            "ownership_kind": self.ownership_kind,
            "public_key": self.public_key,
            "challenge": self.challenge
        })
        .to_string()
    }

    fn status(&self) -> &'static str {
        match self.native_state.as_deref() {
            Some("connected") => "connected",
            Some("quarantined") => "quarantined",
            _ if self.dispatched => "unknown_outcome",
            _ if !self.job_current => "expired",
            _ if self.registered => "queued",
            _ if !self.credential_current => "expired",
            _ => "awaiting_credential",
        }
    }

    fn response(&self, org: Uuid) -> Result<Value> {
        let status = self.status();
        let accounts: Value = serde_json::from_str(&self.accounts).map_err(|_| internal())?;
        Ok(json!({
            "id": self.id,
            "batch_id": self.batch_id,
            "customer_reference": self.customer_reference,
            "ownership_kind": self.ownership_kind,
            "state": status,
            "original_body": (status == "awaiting_credential").then(|| self.challenge_document(org)),
            "credential_expires_epoch": self.credential_expires_epoch,
            "expires_epoch": self.expires_epoch,
            "holder_key_proven": self.registered,
            "accounts": accounts,
            "testnet": true
        }))
    }
}

fn path_parts(path: &str) -> Option<(Uuid, Vec<&str>)> {
    let segments: Vec<_> = path.trim_matches('/').split('/').collect();
    match segments.as_slice() {
        ["v1", "organizations", org, "wallet-provisioning", rest @ ..]
            if matches!(
                rest,
                ["batches"] | ["batches", _] | ["jobs", _] | ["jobs", _, "credential"]
            ) =>
        {
            Some((Uuid::parse_str(org).ok()?, rest.to_vec()))
        }
        _ => None,
    }
}

pub(super) fn path(path: &str) -> bool {
    path_parts(path).is_some()
}

pub(super) fn is_batch_collection(path: &str) -> bool {
    path_parts(path).is_some_and(|(_, rest)| rest == ["batches"])
}

pub(super) fn enabled(config: &Config) -> bool {
    #[cfg(test)]
    if config.environment == "staging" && local_financial_system::active() {
        return true;
    }
    native_wallets::enabled(config)
        && browser_wallets::enabled(config)
        && std::env::var("AZUMS_WALLET_SCALE_ENABLED").as_deref() == Ok("true")
}

async fn authorize(
    conn: &mut PgConnection,
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    write: bool,
) -> Result<Uuid> {
    let actor = operations::authenticate_org(conn, headers, org, &state.config).await?;
    operations::require(&actor, "organization:read", false)?;
    operations::require(&actor, "wallets:read", false)?;
    if write {
        operations::require(&actor, "wallets:write", false)?;
    }
    Ok(actor.user_id())
}

fn admission_error(error: db::Error) -> Error {
    match error.as_database_error().and_then(|e| e.code()).as_deref() {
        Some("AW001") => conflict("workspace wallet allowance reached"),
        Some("AW002") => Error(
            StatusCode::TOO_MANY_REQUESTS,
            "wallet provider budget reached",
        ),
        Some("AW003") => denied("wallet provisioning allowance is unavailable"),
        Some("AW004" | "23505") => conflict("original wallet reference or key already exists"),
        Some("AW005") => conflict("original wallet provisioning details changed"),
        _ => error.into(),
    }
}

/// Called after authentication and after locking the organization row. Existing
/// idempotent requests return before asking for any additional capacity.
pub(super) async fn check_workspace_capacity(
    conn: &mut PgConnection,
    config: &Config,
    org: Uuid,
    requested: usize,
) -> Result<()> {
    let (workspace_limit, assigned): (Option<i32>, bool) = db::query_as(
        "SELECT (SELECT max_wallets FROM native_wallet_scale_limits
                  WHERE organization_id=$1 AND starts_at<=statement_timestamp()
                    AND expires_at>statement_timestamp()),
                EXISTS(SELECT 1 FROM native_wallet_scale_limits WHERE organization_id=$1)",
    )
    .bind(org)
    .fetch_one(&mut *conn)
    .await?;
    if assigned && workspace_limit.is_none() {
        return Err(denied("wallet provisioning allowance is unavailable"));
    }
    let plan_limit = super::paystack::wallet_plan_limit(conn, config, org).await?;
    let Some(limit) = workspace_limit.into_iter().chain(plan_limit).min() else {
        // Workspaces with neither allocation retain the separately authorized
        // legacy wallet flow. Bulk admission still requires its own allowance.
        return Ok(());
    };
    let occupied: i64 = db::query_scalar(
        "SELECT count(*) FROM (
           SELECT a.enrollment_id FROM native_wallet_accounts a WHERE a.organization_id=$1
           UNION
           SELECT j.id FROM native_wallet_scale_jobs j WHERE j.organization_id=$1 AND (
             EXISTS(SELECT 1 FROM native_wallet_scale_dispatches d
                    WHERE d.organization_id=$1 AND d.job_id=j.id)
             OR (j.expires_at>statement_timestamp() AND (
               j.credential_expires_at>statement_timestamp()
               OR EXISTS(SELECT 1 FROM native_browser_wallet_registrations k
                         WHERE k.organization_id=$1 AND k.enrollment_id=j.id))))
           UNION
           SELECT e.id FROM native_wallet_enrollments e
           WHERE e.organization_id=$1 AND e.browser_provisioning_method<>'scaled_browser' AND (
             e.state IN ('connected','quarantined','dispatching','unknown_outcome','awaiting_manual_approval')
             OR (e.state='awaiting_credential' AND e.expires_at>statement_timestamp())
             OR e.dispatch_attempts<>0 OR e.provider_suborganization IS NOT NULL
             OR (e.manual_attempt_id IS NOT NULL AND e.credential_id IS NOT NULL)
             OR EXISTS(SELECT 1 FROM native_browser_provisioner_dispatches d
                       WHERE d.organization_id=$1 AND d.enrollment_id=e.id)
             OR EXISTS(SELECT 1 FROM native_browser_oneoff_scopes s
                       WHERE s.organization_id=$1 AND s.enrollment_id=e.id AND s.dispatch_attempts<>0))
         ) AS occupied",
    )
    .bind(org)
    .fetch_one(conn)
    .await?;
    let requested = i64::try_from(requested).map_err(|_| internal())?;
    if requested > i64::from(limit) - occupied {
        return Err(conflict("workspace wallet allowance reached"));
    }
    Ok(())
}

fn validate_batch(batch: &Batch) -> Result<()> {
    if !(1..=MAX_ITEMS).contains(&batch.items.len()) {
        return Err(bad("a batch requires 1 to 100 wallet items"));
    }
    let mut references = HashSet::with_capacity(batch.items.len());
    let mut public_keys = HashSet::with_capacity(batch.items.len());
    for item in &batch.items {
        native_wallets::reference(&item.customer_reference)?;
        browser_key::validate_public_key(&item.public_key).map_err(bad)?;
        if !references.insert(&item.customer_reference) || !public_keys.insert(&item.public_key) {
            return Err(bad(
                "wallet references and holder keys must be unique in the batch",
            ));
        }
    }
    Ok(())
}

async fn read_job(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<Job> {
    let query = format!("{JOB_FIELDS} WHERE j.organization_id=$1 AND j.id=$2");
    db::query_as(&query)
        .bind(org)
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(missing)
}

async fn read_batch(conn: &mut PgConnection, org: Uuid, id: Uuid) -> Result<Value> {
    let query = format!(
        "{JOB_FIELDS} WHERE j.organization_id=$1 AND j.batch_id=$2 ORDER BY j.customer_reference"
    );
    let jobs: Vec<Job> = db::query_as(&query)
        .bind(org)
        .bind(id)
        .fetch_all(conn)
        .await?;
    if jobs.is_empty() {
        return Err(missing());
    }
    let items = jobs
        .iter()
        .map(|job| job.response(org))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"id":id,"organization_id":org,"items":items,"testnet":true}))
}

async fn create_batch(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    create_batch_inner(state, headers, org, body, request, None).await
}

async fn create_batch_inner(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    body: Value,
    request: Uuid,
    dashboard_id: Option<Uuid>,
) -> Result<Value> {
    let batch: Batch = parse(body)?;
    validate_batch(&batch)?;
    let idempotency = native_wallets::idempotency(headers)?;
    let digest = if let Some(id) = dashboard_id {
        if id.is_nil()
            || batch.items.len() != 1
            || !matches!(batch.items[0].ownership_kind, Ownership::CustomerOwned)
        {
            return Err(bad("dashboard wallet setup requires one customer-held key"));
        }
        crypto::hash(&json!({"dashboard_enrollment_id":id,"batch":batch}).to_string())
    } else {
        crypto::hash(&serde_json::to_string(&batch).map_err(|_| internal())?)
    };
    let mut tx = state.pool.begin().await?;
    authorize(&mut tx, state, headers, org, true).await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let actor = authorize(&mut tx, state, headers, org, true).await?;
    if dashboard_id.is_some()
        && session(&mut tx, headers, true, &state.config)
            .await?
            .user_id
            != actor
    {
        return Err(denied("original wallet setup owner required"));
    }
    let original: Option<(Uuid, String, Uuid)> = db::query_as(
        "SELECT id, request_sha256, actor_id FROM native_wallet_scale_batches
         WHERE organization_id=$1 AND idempotency_hash=$2",
    )
    .bind(org)
    .bind(&idempotency)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((id, original_digest, original_actor)) = original {
        if original_digest != digest
            || dashboard_id.is_some_and(|enrollment| enrollment != id || original_actor != actor)
        {
            return Err(conflict("original wallet batch intent differs"));
        }
        let response = read_batch(&mut tx, org, id).await?;
        tx.commit().await?;
        return Ok(response);
    }

    if dashboard_id.is_some() && !enabled(&state.config) {
        return Err(denied("wallet provisioning is unavailable"));
    }
    native_financial::new_work(&mut tx, state, org).await?;
    let limits: Option<(Uuid, Uuid)> = db::query_as(
        "SELECT l.id,b.id
         FROM native_wallet_scale_limits l CROSS JOIN native_wallet_scale_provider_budgets b
         WHERE l.organization_id=$1 AND l.starts_at<=clock_timestamp()
           AND l.expires_at>clock_timestamp() AND b.starts_at<=clock_timestamp()
           AND b.expires_at>clock_timestamp()
         ORDER BY l.starts_at DESC,b.starts_at DESC LIMIT 1",
    )
    .bind(org)
    .fetch_optional(&mut *tx)
    .await?;
    let (limit, budget) =
        limits.ok_or_else(|| denied("wallet provisioning allowance is unavailable"))?;
    check_workspace_capacity(&mut tx, &state.config, org, batch.items.len()).await?;
    let batch_id = dashboard_id.unwrap_or_else(Uuid::new_v4);
    db::query(
        "INSERT INTO native_wallet_scale_batches
         (id, organization_id, actor_id, idempotency_hash, request_sha256)
         VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(batch_id)
    .bind(org)
    .bind(actor)
    .bind(&idempotency)
    .bind(&digest)
    .execute(&mut *tx)
    .await
    .map_err(admission_error)?;
    for item in &batch.items {
        db::query(
            "INSERT INTO native_wallet_scale_jobs
             (id,organization_id,batch_id,ownership_kind,customer_reference,public_key,
              challenge,limit_id,provider_budget_id,credential_expires_at,expires_at)
             SELECT $1,$2,$3,$4,$5,$6,$7,l.id,b.id,
              LEAST(clock_timestamp()+interval '15 minutes',l.expires_at,b.expires_at),
              LEAST(l.expires_at,b.expires_at)
             FROM native_wallet_scale_limits l CROSS JOIN native_wallet_scale_provider_budgets b
             WHERE l.id=$8 AND b.id=$9",
        )
        .bind(dashboard_id.unwrap_or_else(Uuid::new_v4))
        .bind(org)
        .bind(batch_id)
        .bind(item.ownership_kind.as_str())
        .bind(&item.customer_reference)
        .bind(&item.public_key)
        .bind(crypto::random_token())
        .bind(limit)
        .bind(budget)
        .execute(&mut *tx)
        .await
        .map_err(admission_error)?;
    }
    audit(
        &mut tx,
        Some(org),
        actor,
        "wallet.provisioning_batch_admitted",
        batch_id,
        request,
        json!({"count":batch.items.len(),"provider_dispatched":false}),
    )
    .await?;
    let response = read_batch(&mut tx, org, batch_id).await?;
    tx.commit().await?;
    Ok(response)
}

async fn register_holder(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let proof: BrowserProof = parse(body)?;
    let mut tx = state.pool.begin().await?;
    authorize(&mut tx, state, headers, org, true).await?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    let actor = authorize(&mut tx, state, headers, org, true).await?;
    let job = read_job(&mut tx, org, id).await?;
    let dashboard = job.id == job.batch_id;
    if dashboard
        && (job.actor_id != actor
            || session(&mut tx, headers, true, &state.config)
                .await?
                .user_id
                != actor)
    {
        return Err(missing());
    }
    let original = job.challenge_document(org);
    browser_key::verify(original.as_bytes(), &job.public_key, &proof).map_err(bad)?;
    if job.registered {
        let response = job.response(org)?;
        tx.commit().await?;
        return Ok(response);
    }
    if job.status() != "awaiting_credential" {
        return Err(conflict("wallet credential challenge is closed"));
    }
    if dashboard && !enabled(&state.config) {
        return Err(denied("wallet provisioning is unavailable"));
    }
    native_financial::new_work(&mut tx, state, org).await?;
    check_workspace_capacity(&mut tx, &state.config, org, 0).await?;
    let compressed = browser_key::validate_public_key(&job.public_key).map_err(bad)?;
    let registration_sha = crypto::hash(&original);
    let proof_sha = crypto::hash(&serde_json::to_string(&proof).map_err(|_| internal())?);
    let encoded = json!({
        "authorization_method":"browser_key",
        "registration_body":original,
        "proof":proof
    })
    .to_string();
    let cipher = crypto::seal(
        &state.config.identity_key,
        &format!("wallet-attestation:{org}:{id}"),
        encoded.as_bytes(),
    )
    .map_err(|_| internal())?;
    db::query(
        "INSERT INTO native_wallet_enrollments
         (id,organization_id,created_by,environment,customer_reference,idempotency_hash,
          request_sha256,challenge,expected_origin,state,authorization_method,browser_public_key,
          browser_provisioning_method,last_code,expires_at)
         SELECT j.id,j.organization_id,b.actor_id,'staging',j.customer_reference,$3,$4,
          j.challenge,$5,'awaiting_credential','browser_key',j.public_key,'scaled_browser',
          'scale_holder_credential_required',j.credential_expires_at
         FROM native_wallet_scale_jobs j
         JOIN native_wallet_scale_batches b ON b.organization_id=j.organization_id AND b.id=j.batch_id
         WHERE j.organization_id=$1 AND j.id=$2",
    )
    .bind(org)
    .bind(id)
    .bind(crypto::hash(&format!("wallet-scale:{id}")))
    .bind(&registration_sha)
    .bind(&state.config.browser_origin)
    .execute(&mut *tx)
    .await
    .map_err(admission_error)?;
    db::query(
        "UPDATE native_wallet_enrollments SET state='awaiting_manual_approval',
          credential_id=$3,attestation_sha256=$4,attestation_cipher=$5,
          last_code='scale_holder_credential_verified',updated_at=clock_timestamp()
         WHERE organization_id=$1 AND id=$2 AND state='awaiting_credential'",
    )
    .bind(org)
    .bind(id)
    .bind(&compressed)
    .bind(&registration_sha)
    .bind(cipher)
    .execute(&mut *tx)
    .await
    .map_err(admission_error)?;
    db::query(
        "INSERT INTO native_browser_wallet_registrations
         (organization_id,enrollment_id,created_by,public_key,public_key_sha256,
          registration_document,registration_sha256,proof_sha256)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(org)
    .bind(id)
    .bind(job.actor_id)
    .bind(&job.public_key)
    .bind(crypto::hash(&job.public_key))
    .bind(&original)
    .bind(&registration_sha)
    .bind(&proof_sha)
    .execute(&mut *tx)
    .await
    .map_err(admission_error)?;
    audit(
        &mut tx,
        Some(org),
        actor,
        "wallet.provisioning_holder_registered",
        id,
        request,
        json!({"ownership_kind":job.ownership_kind,"provider_dispatched":false}),
    )
    .await?;
    let response = read_job(&mut tx, org, id).await?.response(org)?;
    tx.commit().await?;
    Ok(response)
}

pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    if !enabled(&state.config) {
        return Err(missing());
    }
    let (org, parts) = path_parts(path).ok_or_else(missing)?;
    match (method, parts.as_slice()) {
        (&Method::POST, ["batches"]) => create_batch(state, headers, org, body, request).await,
        (&Method::POST, ["jobs", id, "credential"]) => {
            register_holder(state, headers, org, uid(id)?, body, request).await
        }
        (&Method::GET, ["batches", id]) => {
            let mut conn = state.pool.acquire().await?;
            authorize(&mut conn, state, headers, org, false).await?;
            read_batch(&mut conn, org, uid(id)?).await
        }
        (&Method::GET, ["jobs", id]) => {
            let mut conn = state.pool.acquire().await?;
            authorize(&mut conn, state, headers, org, false).await?;
            read_job(&mut conn, org, uid(id)?).await?.response(org)
        }
        _ => Err(missing()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data_encoding::BASE64URL_NOPAD;
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
    };

    fn need<T, E: std::fmt::Debug>(result: std::result::Result<T, E>) -> T {
        result.unwrap_or_else(|e| panic!("wallet provisioning test: {e:?}"))
    }

    fn key() -> EcdsaKeyPair {
        let rng = SystemRandom::new();
        let bytes = need(EcdsaKeyPair::generate_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &rng,
        ));
        need(EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            bytes.as_ref(),
            &rng,
        ))
    }

    fn public(key: &EcdsaKeyPair) -> String {
        azums_providers::native::hex(key.public_key().as_ref())
    }

    fn proof(key: &EcdsaKeyPair, document: &str) -> Value {
        let signature = need(key.sign(&SystemRandom::new(), document.as_bytes()));
        json!({"public_key":public(key),"signature":BASE64URL_NOPAD.encode(signature.as_ref())})
    }

    fn item(reference: &str, ownership: &str, key: &EcdsaKeyPair) -> Value {
        json!({"customer_reference":reference,"ownership_kind":ownership,"public_key":public(key)})
    }

    async fn http(
        state: &IdentityState,
        method: Method,
        path: &str,
        headers: &HeaderMap,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut request = need(
            Request::builder()
                .method(method)
                .uri(path)
                .header("x-azums-client-ip", "192.0.2.123")
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string())),
        );
        request.headers_mut().extend(headers.clone());
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([172, 29, 45, 10], 40000))));
        let id = Uuid::new_v4();
        let response = handle(State(state.clone()), Extension(RequestId(id)), request).await;
        let status = response.status();
        let mut value: Value = need(serde_json::from_slice(&need(
            to_bytes(response.into_body(), 128 * 1024).await,
        )));
        assert_eq!(
            value.as_object_mut().and_then(|v| v.remove("request_id")),
            Some(json!(id))
        );
        (status, value)
    }

    async fn seed_paid_capacity(pool: &PgPool, org: Uuid, buyer: Uuid) -> Uuid {
        let plan = json!({"id":"wallet_qa","name":"Wallet capacity QA","currency":"NGN",
            "amount_minor":"100","interval":"monthly","renewal":"manual",
            "features":["api_keys"],"provisioned_wallet_limit":101});
        let catalog = json!({"version":"wallet_qa_v1","approved":true,"plans":[plan.clone()]});
        let catalog_raw = catalog.to_string();
        let plan_raw = plan.to_string();
        let plan_sha = crypto::hash(&plan_raw);
        let checkout = Uuid::new_v4();
        let receipt = Uuid::new_v4();
        let grant = Uuid::new_v4();
        need(
            db::query(
                "INSERT INTO commercial_catalogs(version,document,document_sha256)
                        VALUES('wallet_qa_v1',$1,$2)",
            )
            .bind(&catalog_raw)
            .bind(crypto::hash(&catalog_raw))
            .execute(pool)
            .await,
        );
        need(db::query("INSERT INTO commercial_checkouts
                        (id,organization_id,buyer_id,environment,catalog_version,plan_id,plan_document,
                         plan_sha256,amount_minor,currency,buyer_email,provider_reference,idempotency_hash,request_sha256,state)
                        VALUES($1,$2,$3,'staging','wallet_qa_v1','wallet_qa',$4,$5,100,'NGN',
                          'wallet-scale@example.test','wallet-qa-payment',$5,$5,'paid')")
            .bind(checkout).bind(org).bind(buyer).bind(&plan_raw).bind(&plan_sha).execute(pool).await);
        need(
            db::query(
                "INSERT INTO commercial_payment_receipts
                        (id,checkout_id,organization_id,provider_transaction_id,provider_reference,
                         amount_minor,currency,evidence_sha256)
                        VALUES($1,$2,$3,'1','wallet-qa-payment',100,'NGN',$4)",
            )
            .bind(receipt)
            .bind(checkout)
            .bind(org)
            .bind(&plan_sha)
            .execute(pool)
            .await,
        );
        need(db::query("INSERT INTO commercial_access_grants
                        (id,organization_id,receipt_id,plan_document,plan_sha256,valid_from,valid_until)
                        VALUES($1,$2,$3,$4,$5,now()-interval '1 minute',now()+interval '1 hour')")
            .bind(grant).bind(org).bind(receipt).bind(&plan_raw).bind(&plan_sha).execute(pool).await);
        grant
    }

    async fn verify_wallet_pagination(
        state: &IdentityState,
        headers: &HeaderMap,
        org: Uuid,
        other: Uuid,
        owner: Uuid,
    ) {
        let wallet_ids: Vec<Uuid> = (1..=201)
            .map(|n| Uuid::from_u128(0xabcd_0000_0000_4000_8000_0000_0000_0000 + n))
            .collect();
        let foreign = [Uuid::from_u128(0xabcd_0000_0000_4000_8000_0000_0000_0201)];
        for (tenant, ids) in [(org, wallet_ids.as_slice()), (other, foreign.as_slice())] {
            let seeded = need(
                db::query(
                    "WITH fixture AS (
                       SELECT input.id, input.ordinal, 'wallet-page-'||input.id::text AS reference,
                              encode(sha256(convert_to(input.id::text,'UTF8')),'hex') AS digest
                       FROM unnest($3::uuid[]) WITH ORDINALITY AS input(id,ordinal)
                     ), enrollments AS (
                       INSERT INTO native_wallet_enrollments
                         (id,organization_id,created_by,environment,customer_reference,idempotency_hash,
                          request_sha256,challenge,expected_origin,state,credential_id,attestation_sha256,
                          attestation_cipher,provider_suborganization,provider_wallet,provider_customer_root)
                       SELECT gen_random_uuid(),$1,$2,'staging',fixture.reference,fixture.digest,
                              fixture.digest,'isolated','https://staging.getazums.com','connected',
                              fixture.reference,fixture.digest,decode('01','hex'),gen_random_uuid(),
                              gen_random_uuid(),gen_random_uuid()
                       FROM fixture RETURNING id,customer_reference
                     )
                     INSERT INTO native_wallet_accounts
                       (id,organization_id,enrollment_id,environment,network,provider_account_id,address,created_at)
                     SELECT fixture.id,$1,enrollments.id,'staging','base_sepolia',gen_random_uuid(),
                            fixture.reference,'2026-11-27T00:00:00Z'::timestamptz
                     FROM fixture JOIN enrollments ON enrollments.customer_reference=fixture.reference
                     ORDER BY fixture.ordinal DESC",
                )
                .bind(tenant)
                .bind(owner)
                .bind(ids)
                .execute(&state.pool)
                .await,
            );
            assert_eq!(seeded.rows_affected(), ids.len() as u64);
        }

        let path = format!("/v1/organizations/{org}/wallets");
        let ids_on_page = |response: &Value| -> Vec<Uuid> {
            response["wallets"]
                .as_array()
                .unwrap_or_else(|| panic!("wallet page missing: {response}"))
                .iter()
                .map(|wallet| need(serde_json::from_value(wallet["id"].clone())))
                .collect()
        };
        let first = http(state, Method::GET, &path, headers, Value::Null).await;
        assert_eq!(first.0, StatusCode::OK, "{}", first.1);
        assert_eq!(first.1["limit"], 200);
        assert_eq!(ids_on_page(&first.1), wallet_ids[..200]);
        assert_eq!(first.1["next_cursor"], json!(wallet_ids[199]));

        let second_path = format!("{path}?cursor={}", wallet_ids[199]);
        let second = http(state, Method::GET, &second_path, headers, Value::Null).await;
        assert_eq!(second.0, StatusCode::OK, "{}", second.1);
        assert_eq!(ids_on_page(&second.1), wallet_ids[200..]);
        assert_eq!(second.1.get("next_cursor"), Some(&Value::Null));

        let small = http(
            state,
            Method::GET,
            &format!("{path}?limit=1"),
            headers,
            Value::Null,
        )
        .await;
        assert_eq!(small.0, StatusCode::OK, "{}", small.1);
        assert_eq!(small.1["limit"], 1);
        assert_eq!(ids_on_page(&small.1), wallet_ids[..1]);
        assert_eq!(small.1["next_cursor"], json!(wallet_ids[0]));

        for query in [
            "limit=0",
            "limit=201",
            "limit=text",
            "limit=1&limit=2",
            "cursor=invalid",
        ] {
            let malformed = http(
                state,
                Method::GET,
                &format!("{path}?{query}"),
                headers,
                Value::Null,
            )
            .await;
            assert_eq!(
                malformed.0,
                StatusCode::BAD_REQUEST,
                "{query}: {}",
                malformed.1
            );
        }
        let missing = http(
            state,
            Method::GET,
            &format!("{path}?cursor={}", Uuid::new_v4()),
            headers,
            Value::Null,
        )
        .await;
        assert_eq!(missing.0, StatusCode::NOT_FOUND);
        for limit in [1, 200] {
            let foreign_page = format!("{path}?cursor={}&limit={limit}", foreign[0]);
            assert_eq!(
                http(state, Method::GET, &foreign_page, headers, Value::Null).await,
                missing
            );
        }
    }

    #[test]
    fn validates_distinct_business_and_customer_keys_and_batch_bound() {
        let business = key();
        let customer = key();
        let a = item("treasury_01", "business_owned", &business);
        let b = item("customer_01", "customer_owned", &customer);
        let batch = need(parse(json!({"items":[a,b]})));
        need(validate_batch(&batch));
        let duplicate = item("customer_02", "customer_owned", &business);
        assert!(validate_batch(&need(parse(json!({"items":[a,duplicate]})))).is_err());
        assert!(validate_batch(&need(parse(json!({"items":vec![a;101]})))).is_err());
        assert!(parse::<Batch>(json!({"items":[],"private_key":"forbidden"})).is_err());
        let document = "purpose-bound original";
        let proof: BrowserProof = need(parse(proof(&customer, document)));
        need(browser_key::verify(
            document.as_bytes(),
            &public(&customer),
            &proof,
        ));
        assert!(browser_key::verify(document.as_bytes(), &public(&business), &proof).is_err());
        assert!(browser_key::verify(b"altered document", &public(&customer), &proof).is_err());
    }

    #[tokio::test]
    #[ignore = "requires a fresh loopback PostgreSQL database azums_wallet_scale_api_qa"]
    async fn scoped_api_batches_and_holder_proofs_are_durable_and_idempotent() {
        let url = need(std::env::var("AZUMS_TEST_DATABASE_URL"));
        let parsed = need(reqwest::Url::parse(&url));
        assert_eq!(parsed.host_str(), Some("127.0.0.1"));
        assert_eq!(parsed.path(), "/azums_wallet_scale_api_qa");
        let pool = need(
            db::postgres::PgPoolOptions::new()
                .max_connections(5)
                .connect(&url)
                .await,
        );
        need(azums_platform::migrator().run(&pool).await);
        let existing: i64 = need(
            db::query_scalar("SELECT count(*) FROM iam_users")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(existing, 0, "use a new disposable database");
        let config = Config {
            environment: "staging".into(),
            database_url: url,
            sandbox_token: "isolated-unused-token".repeat(3),
            api_bind: ([127, 0, 0, 1], 8080).into(),
            faults_enabled: false,
            identity_key: [7; 32],
            browser_origin: "https://staging.getazums.com".into(),
            browser_boundary: need(azums_platform::browser::BrowserBoundary::configure(
                "staging",
                "https://staging.getazums.com",
                Some("https://staging.getazums.com"),
                Some("172.29.45.10"),
            )),
            smtp_delivery: false,
            pilot_emails: vec![],
        };
        let state = IdentityState {
            pool: pool.clone(),
            config: Arc::new(config),
        };
        let worker = Uuid::new_v4();
        let org = Uuid::new_v4();
        let other = Uuid::new_v4();
        let raw = format!("azums_staging_{}", crypto::random_token());
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher)
                        VALUES($1,'wallet-scale@example.test','API QA','unusable-hash',true,$2)")
            .bind(worker).bind(vec![1u8]).execute(&pool).await);
        for tenant in [org, other] {
            need(
                db::query("INSERT INTO organizations(id,name) VALUES($1,'Wallet scale QA')")
                    .bind(tenant)
                    .execute(&pool)
                    .await,
            );
            need(db::query("INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')")
                .bind(tenant).bind(worker).execute(&pool).await);
        }
        need(db::query("INSERT INTO iam_api_keys
                         (id,organization_id,created_by,name,token_hash,prefix,environment,scopes,expires_at)
                         VALUES($1,$2,$3,'Wallet scale QA',$4,'azums_staging_','staging',
                         ARRAY['organization:read','wallets:read','wallets:write'],now()+interval '1 hour')")
            .bind(Uuid::new_v4()).bind(org).bind(worker).bind(crypto::hash(&raw)).execute(&pool).await);
        need(db::query("INSERT INTO native_wallet_scale_limits
                         (id,organization_id,starts_at,expires_at,max_wallets,max_provider_creations)
                         VALUES($1,$2,now()-interval '1 minute',now()+interval '1 hour',200,200)")
            .bind(Uuid::new_v4()).bind(org).execute(&pool).await);
        let paid_grant = seed_paid_capacity(&pool, org, worker).await;
        need(
            db::query(
                "INSERT INTO native_wallet_scale_provider_budgets
                         (id,starts_at,expires_at,max_provider_creations)
                         VALUES($1,now()-interval '1 minute',now()+interval '1 hour',200)",
            )
            .bind(Uuid::new_v4())
            .execute(&pool)
            .await,
        );
        let live_legacy = Uuid::new_v4();
        for (id, reference, seconds) in [
            (Uuid::new_v4(), "legacy_expired", -60),
            (live_legacy, "legacy_live", 600),
        ] {
            need(db::query("INSERT INTO native_wallet_enrollments
                            (id,organization_id,created_by,environment,customer_reference,idempotency_hash,
                             request_sha256,challenge,expected_origin,state,expires_at)
                            VALUES($1,$2,$3,'staging',$4,$5,$6,$5,'https://staging.getazums.com',
                             'awaiting_credential',now()+$7::double precision*interval '1 second')")
                .bind(id).bind(org).bind(worker).bind(reference)
                .bind(crypto::hash(reference)).bind(crypto::hash(&format!("request-{reference}")))
                .bind(f64::from(seconds)).execute(&pool).await);
        }
        let mut h = HeaderMap::new();
        h.insert("authorization", need(format!("Bearer {raw}").parse()));
        h.insert(
            "idempotency-key",
            "qa-original-100"
                .parse()
                .unwrap_or_else(|_| panic!("test header")),
        );
        let keys: Vec<_> = (0..100).map(|_| key()).collect();
        let items: Vec<_> = keys
            .iter()
            .enumerate()
            .map(|(i, key)| {
                let kind = if i == 0 {
                    "business_owned"
                } else {
                    "customer_owned"
                };
                item(&format!("scale_{i:03}"), kind, key)
            })
            .collect();
        let body = json!({"items":items});
        let collection = format!("/v1/organizations/{org}/wallet-provisioning/batches");
        let (first, second) = tokio::join!(
            http(&state, Method::POST, &collection, &h, body.clone()),
            http(&state, Method::POST, &collection, &h, body.clone())
        );
        assert_eq!(first.0, StatusCode::OK, "{}", first.1);
        assert_eq!(first, second);
        let batch = first.1;
        assert_eq!(batch["items"].as_array().map(Vec::len), Some(100));
        let extra = json!({"items":[item("scale_overflow","business_owned",&key())]});
        assert_eq!(
            create_batch(&state, &h, org, extra.clone(), Uuid::new_v4())
                .await
                .err()
                .map(|e| e.0),
            Some(StatusCode::CONFLICT)
        );
        h.insert("idempotency-key", need("qa-capacity-overflow".parse()));
        assert_eq!(
            http(&state, Method::POST, &collection, &h, extra.clone())
                .await
                .0,
            StatusCode::CONFLICT,
            "the active legacy enrollment reserves the final logical wallet slot"
        );
        assert_eq!(
            create_batch(&state, &h, other, extra, Uuid::new_v4())
                .await
                .err()
                .map(|e| e.0),
            Some(StatusCode::NOT_FOUND)
        );
        need(
            db::query(
                "UPDATE native_wallet_enrollments
                         SET state='cancelled_authorization' WHERE organization_id=$1 AND id=$2",
            )
            .bind(org)
            .bind(live_legacy)
            .execute(&pool)
            .await,
        );
        let mut rival_headers = h.clone();
        h.insert("idempotency-key", need("qa-last-slot-a".parse()));
        rival_headers.insert("idempotency-key", need("qa-last-slot-b".parse()));
        let one = json!({"items":[item("last_slot_a","business_owned",&key())]});
        let two = json!({"items":[item("last_slot_b","customer_owned",&key())]});
        let (one, two) = tokio::join!(
            http(&state, Method::POST, &collection, &h, one),
            http(&state, Method::POST, &collection, &rival_headers, two),
        );
        assert!(
            matches!(
                (one.0, two.0),
                (StatusCode::OK, StatusCode::CONFLICT) | (StatusCode::CONFLICT, StatusCode::OK)
            ),
            "exactly one competing request can claim the last slot: {one:?}, {two:?}"
        );
        h.insert("idempotency-key", need("qa-original-100".parse()));
        assert_eq!(
            http(&state, Method::POST, &collection, &h, body.clone()).await,
            (StatusCode::OK, batch.clone()),
            "an exact retry remains read-only once capacity is exhausted"
        );

        for (index, key) in keys.iter().enumerate() {
            let job = &batch["items"][index];
            let original = job["original_body"]
                .as_str()
                .unwrap_or_else(|| panic!("missing proof challenge"));
            let id: Uuid = need(serde_json::from_value(job["id"].clone()));
            if index == 0 {
                let bad_proof = proof(&keys[1], original);
                assert!(
                    register_holder(&state, &h, org, id, bad_proof, Uuid::new_v4())
                        .await
                        .is_err()
                );
            }
            let holder_proof = proof(key, original);
            let accepted = need(
                register_holder(&state, &h, org, id, holder_proof.clone(), Uuid::new_v4()).await,
            );
            assert_eq!(accepted["state"], "queued");
            assert_eq!(accepted["holder_key_proven"], true);
            if index == 0 {
                assert_eq!(
                    need(register_holder(&state, &h, org, id, holder_proof, Uuid::new_v4()).await),
                    accepted
                );
            }
        }
        let totals: (i64, i64, i64, i64) = need(
            db::query_as(
                "SELECT (SELECT count(*) FROM native_wallet_scale_batches),
                    (SELECT count(*) FROM native_wallet_scale_jobs),
                    (SELECT count(*) FROM native_browser_wallet_registrations),
                    (SELECT count(*) FROM native_wallet_scale_dispatches)",
            )
            .fetch_one(&pool)
            .await,
        );
        assert_eq!(totals, (2, 101, 100, 0));
        need(
            db::query(
                "INSERT INTO commercial_access_revocations(grant_id,reason,evidence_sha256)
                        VALUES($1,'provider_payment_reversed',$2)",
            )
            .bind(paid_grant)
            .bind(crypto::hash("isolated-reversal"))
            .execute(&pool)
            .await,
        );
        let previous = http(&state, Method::POST, &collection, &h, body).await;
        assert_eq!(previous.0, StatusCode::OK);
        assert_eq!(previous.1["id"], batch["id"]);
        h.insert("idempotency-key", need("after-reversal".parse()));
        let held = http(
            &state,
            Method::POST,
            &collection,
            &h,
            json!({"items":[item("after_reversal","business_owned",&key())]}),
        )
        .await;
        assert_eq!(held.0, StatusCode::PAYMENT_REQUIRED);
        dashboard::verify_in_fixture(&state, worker).await;
        verify_wallet_pagination(&state, &h, org, other, worker).await;
    }
}
