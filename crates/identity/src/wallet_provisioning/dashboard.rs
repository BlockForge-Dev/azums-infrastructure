//! Session-owned bridge from the wallet setup wizard to the staging queue.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Setup {
    customer_reference: String,
    authorization_method: String,
    browser_public_key: String,
    enrollment_id: Uuid,
    provisioning_method: String,
}

fn wizard_state(job: &str) -> &str {
    if job == "queued" {
        "awaiting_manual_approval"
    } else {
        job
    }
}

pub(crate) async fn available(state: &IdentityState, org: Uuid) -> Result<bool> {
    if !enabled(&state.config) {
        return Ok(false);
    }
    Ok(db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM native_wallet_scale_limits
                        WHERE organization_id=$1 AND starts_at<=statement_timestamp()
                         AND expires_at>statement_timestamp())
            AND EXISTS(SELECT 1 FROM native_wallet_scale_provider_budgets
                       WHERE starts_at<=statement_timestamp() AND expires_at>statement_timestamp())",
    )
    .bind(org)
    .fetch_one(&state.pool)
    .await?)
}

pub(crate) async fn begin(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    body: Value,
    request: Uuid,
) -> Result<Value> {
    let setup: Setup = parse(body)?;
    if setup.authorization_method != "browser_key"
        || setup.provisioning_method != "scaled_browser"
        || setup.enrollment_id.is_nil()
    {
        return Err(bad("original browser wallet enrollment is required"));
    }
    let id = setup.enrollment_id;
    let batch = json!({"items":[{
        "customer_reference":setup.customer_reference,
        "ownership_kind":"customer_owned",
        "public_key":setup.browser_public_key
    }]});
    create_batch_inner(state, headers, org, batch, request, Some(id)).await?;
    enrollment(state, headers, org, id)
        .await?
        .ok_or_else(missing)
}

async fn owned_row(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
) -> Result<Option<(Job, db::postgres::PgRow)>> {
    let mut conn = state.pool.acquire().await?;
    let sql = format!(
        "SELECT original.*, legacy.credential_id, legacy.provider_suborganization, legacy.provider_wallet,
                 to_char(to_timestamp(CASE WHEN original.registered OR original.dispatched
                   THEN original.expires_epoch ELSE original.credential_expires_epoch END)
                   AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at
           FROM ({JOB_FIELDS} WHERE j.organization_id=$1 AND j.id=$2 AND j.batch_id=j.id) original
           LEFT JOIN native_wallet_enrollments legacy
            ON legacy.organization_id=$1 AND legacy.id=original.id",
    );
    let Some(row) = db::query(&sql)
        .bind(org)
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
    else {
        return Ok(None);
    };
    let owner = session(&mut conn, headers, true, &state.config).await?;
    let original = <Job as db::FromRow<'_, _>>::from_row(&row)?;
    if original.actor_id != owner.user_id {
        return Err(missing());
    }
    Ok(Some((original, row)))
}

pub(crate) async fn enrollment(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
) -> Result<Option<Value>> {
    let Some((job, row)) = owned_row(state, headers, org, id).await? else {
        return Ok(None);
    };
    let status = job.status();
    Ok(Some(json!({
        "id":job.id,
        "customer_reference":job.customer_reference,
        "state":wizard_state(status),
        "credential_id":row.try_get::<Option<String>,_>("credential_id")?,
        "provider_suborganization":row.try_get::<Option<Uuid>,_>("provider_suborganization")?,
        "provider_wallet":row.try_get::<Option<Uuid>,_>("provider_wallet")?,
        "dispatch_attempts":u8::from(job.dispatched),
        "last_code":"wallet_provisioning_job",
        "expires_at":row.try_get::<String,_>("expires_at")?,
        "unexpired":job.job_current && (job.registered || job.credential_current),
        "authorization_method":"browser_key",
        "browser_public_key":job.public_key,
        "registration_body":(status=="awaiting_credential").then(|| job.challenge_document(org)),
        "creation_options":Value::Null,
        "provisioning_method":"scaled_browser",
        "testnet":true,
        "mainnet_enabled":false
    })))
}

pub(crate) async fn submit_credential(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    id: Uuid,
    body: &Value,
    request: Uuid,
) -> Result<Option<Value>> {
    let Some((job, _)) = owned_row(state, headers, org, id).await? else {
        return Ok(None);
    };
    if !job.registered && !enabled(&state.config) {
        return Err(denied("browser wallet provisioning is unavailable"));
    }
    register_holder(state, headers, org, id, body.clone(), request).await?;
    enrollment(state, headers, org, id).await
}

pub(crate) async fn pending(
    conn: &mut PgConnection,
    org: Uuid,
    owner: Uuid,
    environment: &str,
) -> Result<Value> {
    let rows: Vec<(Uuid, String, String, String, bool, bool)> = db::query_as(
        r#"SELECT id,customer_reference,state,to_char(expires_at AT TIME ZONE 'UTC',
          'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),expires_at>statement_timestamp(),scaled
          FROM (
            SELECT e.id,e.customer_reference,e.created_at,e.expires_at,false AS scaled,
             CASE WHEN e.state='awaiting_manual_approval' AND EXISTS(
              SELECT 1 FROM native_browser_provisioner_dispatches d
               WHERE d.enrollment_id=e.id AND d.organization_id=e.organization_id)
               THEN 'unknown_outcome' ELSE e.state END AS state
            FROM native_wallet_enrollments e
            WHERE e.organization_id=$1 AND e.created_by=$2 AND e.environment=$3
             AND e.browser_provisioning_method<>'scaled_browser'
             AND e.state IN ('awaiting_credential','awaiting_manual_approval','dispatching','unknown_outcome')
            UNION ALL
            SELECT j.id,j.customer_reference,j.created_at,
             CASE WHEN r.enrollment_id IS NULL AND d.job_id IS NULL
              THEN j.credential_expires_at ELSE j.expires_at END,true,
             CASE WHEN d.job_id IS NOT NULL THEN 'unknown_outcome'
                  WHEN r.enrollment_id IS NOT NULL THEN 'awaiting_manual_approval'
                  ELSE 'awaiting_credential' END
            FROM native_wallet_scale_jobs j
            JOIN native_wallet_scale_batches b ON b.organization_id=j.organization_id AND b.id=j.batch_id
            LEFT JOIN native_wallet_enrollments e ON e.organization_id=j.organization_id AND e.id=j.id
            LEFT JOIN native_browser_wallet_registrations r ON r.organization_id=j.organization_id AND r.enrollment_id=j.id
            LEFT JOIN native_wallet_scale_dispatches d ON d.organization_id=j.organization_id AND d.job_id=j.id
            WHERE j.organization_id=$1 AND b.actor_id=$2 AND $3='staging' AND j.batch_id=j.id
             AND (e.state IS NULL OR e.state NOT IN ('connected','quarantined'))
             AND (d.job_id IS NOT NULL OR (j.expires_at>statement_timestamp()
              AND (r.enrollment_id IS NOT NULL OR j.credential_expires_at>statement_timestamp())))
          ) results ORDER BY created_at DESC,id DESC LIMIT 20"#,
    )
    .bind(org)
    .bind(owner)
    .bind(environment)
    .fetch_all(conn)
    .await?;
    Ok(json!(
        rows.into_iter()
            .map(|(id, reference, state, expires_at, unexpired, scaled)| {
                let mut record = json!({"id":id,"customer_reference":reference,"state":state,
                "expires_at":expires_at,"unexpired":unexpired});
                if scaled {
                    record["provisioning_method"] = json!("scaled_browser");
                }
                record
            })
            .collect::<Vec<_>>()
    ))
}

#[cfg(test)]
pub(super) async fn verify_in_fixture(state: &IdentityState, actor: Uuid) {
    use data_encoding::BASE64URL_NOPAD;
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
    };

    let require_ok = |value: Result<Value>| {
        value.unwrap_or_else(|error| panic!("dashboard wallet route: {} {}", error.0, error.1))
    };
    let org = Uuid::new_v4();
    let viewer = Uuid::new_v4();
    let mut conn = state
        .pool
        .acquire()
        .await
        .unwrap_or_else(|error| panic!("dashboard database: {error}"));
    db::query("INSERT INTO organizations(id,name) VALUES($1,'Dashboard wallet QA')")
        .bind(org)
        .execute(&mut *conn)
        .await
        .unwrap_or_else(|error| panic!("dashboard organization: {error}"));
    db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,'dashboard-viewer@example.test','Dashboard QA','unusable-hash',true,$2)")
        .bind(viewer).bind(vec![1u8]).execute(&mut *conn).await.unwrap_or_else(|error| panic!("second dashboard user: {error}"));
    for (user, role) in [(actor, "owner"), (viewer, "admin")] {
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,$3)",
        )
        .bind(org)
        .bind(user)
        .bind(role)
        .execute(&mut *conn)
        .await
        .unwrap_or_else(|error| panic!("dashboard membership: {error}"));
    }
    db::query("INSERT INTO native_wallet_scale_limits(id,organization_id,starts_at,expires_at,max_wallets,max_provider_creations) VALUES($1,$2,now()-interval '1 minute',now()+interval '1 hour',2,2)")
        .bind(Uuid::new_v4()).bind(org).execute(&mut *conn).await.unwrap_or_else(|error| panic!("dashboard capacity: {error}"));
    let original_token = new_session(&mut conn, actor, true)
        .await
        .unwrap_or_else(|error| panic!("owner session: {error:?}"));
    let viewer_token = new_session(&mut conn, viewer, true)
        .await
        .unwrap_or_else(|error| panic!("viewer session: {error:?}"));
    drop(conn);
    let headers_for = |token: &str, id: Uuid| {
        let mut headers = HeaderMap::new();
        let cookie = session_cookie_name(
            &state.config.environment,
            state.config.browser_boundary.hosted,
        );
        headers.insert(
            "cookie",
            format!("{cookie}={token}")
                .parse()
                .unwrap_or_else(|error| panic!("fixture cookie: {error}")),
        );
        headers.insert(
            "idempotency-key",
            format!("browser_wallet_{}", id.simple())
                .parse()
                .unwrap_or_else(|error| panic!("fixture idempotency key: {error}")),
        );
        headers
    };
    let rng = SystemRandom::new();
    let setup = |label: &str| {
        let id = Uuid::new_v4();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
            .unwrap_or_else(|error| panic!("isolated browser key: {error}"));
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap_or_else(|error| panic!("isolated browser key decoding: {error}"));
        let public = azums_providers::native::hex(key.public_key().as_ref());
        let body = json!({"customer_reference":label,"authorization_method":"browser_key", "browser_public_key":public,
            "enrollment_id":id,"provisioning_method":"scaled_browser"});
        (id, key, body)
    };
    let (id, wallet_key, body) = setup("dashboard_wallet_original");
    let id_string = id.to_string();
    let headers = headers_for(&original_token, id);
    let original = require_ok(
        native_wallets::route(
            state,
            &Method::POST,
            org,
            &["wallet-enrollments"],
            &headers,
            body.clone(),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(original["id"], id_string);
    assert_eq!(original["state"], "awaiting_credential");
    assert_eq!(original["provisioning_method"], "scaled_browser");
    let registration = original["registration_body"]
        .as_str()
        .unwrap_or_else(|| panic!("original registration bytes are missing"));
    let challenge: Value = serde_json::from_str(registration)
        .unwrap_or_else(|error| panic!("dashboard registration document: {error}"));
    assert_eq!(challenge["job_id"], id_string);
    assert_eq!(challenge["public_key"], body["browser_public_key"]);
    assert_eq!(challenge["ownership_kind"], "customer_owned");
    let viewer_headers = headers_for(&viewer_token, id);
    let denied = native_wallets::route(
        state,
        &Method::GET,
        org,
        &["wallet-enrollments", &id_string],
        &viewer_headers,
        Value::Null,
        Uuid::new_v4(),
    )
    .await;
    assert!(matches!(denied, Err(Error(StatusCode::NOT_FOUND, _))));
    let pending = require_ok(
        native_wallets::route(
            state,
            &Method::GET,
            org,
            &["wallet-enrollments"],
            &headers,
            Value::Null,
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(pending["enrollments"][0]["id"], id_string);
    let signed = wallet_key
        .sign(&rng, registration.as_bytes())
        .unwrap_or_else(|error| panic!("original browser proof: {error}"));
    let proof = json!({"public_key":body["browser_public_key"].clone(),"signature":BASE64URL_NOPAD.encode(signed.as_ref())});
    let denied = native_wallets::route(
        state,
        &Method::POST,
        org,
        &["wallet-enrollments", &id_string, "credential"],
        &viewer_headers,
        proof.clone(),
        Uuid::new_v4(),
    )
    .await;
    assert!(matches!(denied, Err(Error(StatusCode::NOT_FOUND, _))));
    let queued = require_ok(
        native_wallets::route(
            state,
            &Method::POST,
            org,
            &["wallet-enrollments", &id_string, "credential"],
            &headers,
            proof.clone(),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(queued["state"], "awaiting_manual_approval");
    assert_eq!(queued["dispatch_attempts"], 0);
    assert_eq!(queued["registration_body"], Value::Null);
    let retry = require_ok(
        native_wallets::route(
            state,
            &Method::POST,
            org,
            &["wallet-enrollments", &id_string, "credential"],
            &headers,
            proof,
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(queued, retry);
    let (second_id, _, second) = setup("dashboard_wallet_second");
    let second = require_ok(
        native_wallets::route(
            state,
            &Method::POST,
            org,
            &["wallet-enrollments"],
            &headers_for(&original_token, second_id),
            second,
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(second["id"], second_id.to_string());
    assert_ne!(queued["browser_public_key"], second["browser_public_key"]);
    let (third_id, _, third) = setup("dashboard_wallet_over_capacity");
    let denied = native_wallets::route(
        state,
        &Method::POST,
        org,
        &["wallet-enrollments"],
        &headers_for(&original_token, third_id),
        third,
        Uuid::new_v4(),
    )
    .await;
    assert!(matches!(denied, Err(Error(StatusCode::CONFLICT, _))));
    assert_eq!(
        queued,
        require_ok(
            native_wallets::route(
                state,
                &Method::POST,
                org,
                &["wallet-enrollments"],
                &headers,
                body,
                Uuid::new_v4()
            )
            .await
        )
    );
    let counts: (i64,i64,i64) = db::query_as("SELECT (SELECT count(*) FROM native_wallet_scale_jobs WHERE organization_id=$1 AND batch_id=id), (SELECT count(*) FROM native_browser_wallet_registrations WHERE organization_id=$1), (SELECT count(*) FROM native_wallet_scale_dispatches WHERE organization_id=$1)")
        .bind(org).fetch_one(&state.pool).await.unwrap_or_else(|error| panic!("dashboard job totals: {error}"));
    assert_eq!(counts, (2, 1, 0));
}
