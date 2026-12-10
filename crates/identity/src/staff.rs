//! Separate, short-lived staff sessions over the existing IAM password and MFA.
//! No public staff registration, customer-role promotion or financial mutations.
use super::*;
use serde::Deserialize;
mod restrictions;

pub(super) fn path(path: &str) -> bool {
    restrictions::path(path).is_some()
        || staff_sections::section(path).is_some()
        || matches!(
            path,
            "/v1/internal/auth/login"
                | "/v1/internal/auth/mfa"
                | "/v1/internal/auth/logout"
                | "/v1/internal/session"
                | "/v1/internal/overview"
                | "/v1/internal/integrations"
        )
}
pub(super) fn enabled(config: &Config) -> bool {
    matches!(config.environment.as_str(), "local" | "sandbox" | "staging")
        && match std::env::var("AZUMS_STAFF_AUTH_ENABLED") {
            Err(std::env::VarError::NotPresent) => true,
            Ok(value) => value == "true",
            _ => false,
        }
}

fn cookie_name(environment: &str, hosted: bool) -> &'static str {
    match (environment, hosted) {
        ("staging", true) => "__Host-azums_staging_staff",
        ("sandbox", true) => "__Host-azums_sandbox_staff",
        ("staging", false) => "azums_staging_staff",
        ("sandbox", false) => "azums_sandbox_staff",
        ("local", false) => "azums_staff",
        _ => "azums_disabled_staff",
    }
}
fn cookie(config: &Config, value: &str, ttl: u32) -> String {
    format!(
        "{}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={ttl}{}",
        cookie_name(&config.environment, config.browser_boundary.hosted),
        if config.browser_boundary.hosted {
            "; Secure"
        } else {
            ""
        }
    )
}
fn token<'a>(headers: &'a HeaderMap, config: &Config) -> Result<&'a str> {
    let prefix = format!(
        "{}=",
        cookie_name(&config.environment, config.browser_boundary.hosted)
    );
    let all: Vec<_> = headers
        .get_all("cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .map(str::trim)
        .filter_map(|v| v.strip_prefix(&prefix))
        .collect();
    if all.len() != 1 {
        return Err(unauthorized());
    }
    let value = all[0];
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(unauthorized());
    }
    Ok(value)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    email: String,
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Otp {
    code: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

async fn record(
    conn: &mut PgConnection,
    headers: &HeaderMap,
    config: &Config,
    verified: bool,
) -> Result<db::postgres::PgRow> {
    let row=db::query("SELECT s.id,s.user_id,s.mfa_verified,a.platform_read,u.email,u.display_name,extract(epoch FROM s.expires_at)::bigint AS expires_epoch FROM iam_sessions s JOIN iam_users u ON u.id=s.user_id JOIN iam_staff_access a ON a.user_id=u.id AND a.active AND a.role='read_only_admin' WHERE s.token_hash=$1 AND s.audience='staff' AND s.expires_at>now() AND u.email_verified AND u.mfa_cipher IS NOT NULL")
        .bind(crypto::hash(token(headers,config)?)).fetch_optional(conn).await?.ok_or_else(unauthorized)?;
    if verified && !row.try_get::<bool, _>("mfa_verified")? {
        return Err(denied("staff MFA verification required"));
    }
    Ok(row)
}
async fn issue(conn: &mut PgConnection, user: Uuid, verified: bool) -> Result<String> {
    let value = crypto::random_token();
    db::query("INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified,audience,expires_at,staff_mfa_verified_at) VALUES($1,$2,$3,$4,'staff',now()+make_interval(secs=>$5),CASE WHEN $4 THEN clock_timestamp() ELSE NULL END)")
        .bind(Uuid::new_v4()).bind(user).bind(crypto::hash(&value)).bind(verified).bind(if verified {1800.0_f64}else{300.0_f64}).execute(conn).await?;
    Ok(value)
}
async fn login(state: &IdentityState, body: Value, request: Uuid) -> Result<Reply> {
    let input: Login = parse(body)?;
    let email = email(&input.email)?;
    if input.password.len() > 256 {
        return Err(unauthorized());
    }
    let mut conn = state.pool.acquire().await?;
    rate(&mut conn, &format!("staff-login:{email}"), 5).await?;
    let row=db::query("SELECT u.id,u.password_hash,(u.email_verified AND u.mfa_cipher IS NOT NULL AND coalesce(a.active,false) AND a.role='read_only_admin') AS allowed FROM iam_users u LEFT JOIN iam_staff_access a ON a.user_id=u.id WHERE u.email=$1")
        .bind(email).fetch_optional(&mut *conn).await?;
    drop(conn);
    let encoded = row
        .as_ref()
        .and_then(|v| v.try_get::<String, _>("password_hash").ok());
    static DUMMY: OnceLock<String> = OnceLock::new();
    let valid = password_work(move || {
        let dummy = DUMMY.get_or_init(|| {
            crypto::password_hash("staff timing-only non-account password").unwrap_or_default()
        });
        crypto::password_valid(&input.password, encoded.as_deref().unwrap_or(dummy))
    })
    .await?;
    let mut tx = state.pool.begin().await?;
    let user = row
        .as_ref()
        .and_then(|v| v.try_get::<Uuid, _>("id").ok())
        .unwrap_or_else(Uuid::nil);
    if !valid
        || !row
            .as_ref()
            .is_some_and(|v| v.try_get::<bool, _>("allowed").unwrap_or(false))
    {
        audit(
            &mut tx,
            None,
            user,
            "staff.login_denied",
            user,
            request,
            json!({}),
        )
        .await?;
        tx.commit().await?;
        return Err(unauthorized());
    }
    // Recheck the grant under a lock after the expensive password check.
    db::query("SELECT user_id FROM iam_staff_access WHERE user_id=$1 AND active FOR UPDATE")
        .bind(user)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(unauthorized)?;
    let value = issue(&mut tx, user, false).await?;
    audit(
        &mut tx,
        None,
        user,
        "staff.password_verified",
        user,
        request,
        json!({}),
    )
    .await?;
    tx.commit().await?;
    let mut reply = ok(json!({"mfa_required":true}));
    reply.cookie = Some(cookie(&state.config, &value, 300));
    Ok(reply)
}
async fn mfa(
    state: &IdentityState,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    let input: Otp = parse(body)?;
    let mut conn = state.pool.acquire().await?;
    rate(
        &mut conn,
        &format!("staff-mfa:{}", crypto::hash(token(headers, &state.config)?)),
        5,
    )
    .await?;
    drop(conn);
    let mut tx = state.pool.begin().await?;
    let row = record(&mut tx, headers, &state.config, false).await?;
    let id: Uuid = row.try_get("id")?;
    let user: Uuid = row.try_get("user_id")?;
    if row.try_get::<bool, _>("mfa_verified")? {
        return Err(conflict("staff session is already verified"));
    }
    let seedrow =
        db::query("SELECT mfa_cipher,mfa_last_step FROM iam_users WHERE id=$1 FOR UPDATE")
            .bind(user)
            .fetch_one(&mut *tx)
            .await?;
    let cipher: Vec<u8> = seedrow.try_get("mfa_cipher")?;
    let seed = crypto::unseal(&state.config.identity_key, &format!("totp:{user}"), &cipher)
        .map_err(|_| internal())?;
    let step =
        match crypto::verify_totp(&seed, &input.code, now(), seedrow.try_get("mfa_last_step")?) {
            Some(step) => step,
            None => {
                audit(
                    &mut tx,
                    None,
                    user,
                    "staff.mfa_denied",
                    id,
                    request,
                    json!({}),
                )
                .await?;
                tx.commit().await?;
                return Err(unauthorized());
            }
        };
    db::query("UPDATE iam_users SET mfa_last_step=$1 WHERE id=$2")
        .bind(step)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    let deleted =
        db::query("DELETE FROM iam_sessions WHERE id=$1 AND audience='staff' AND NOT mfa_verified")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    if deleted.rows_affected() != 1 {
        return Err(unauthorized());
    }
    let value = issue(&mut tx, user, true).await?;
    audit(
        &mut tx,
        None,
        user,
        "staff.mfa_verified",
        id,
        request,
        json!({"ttl_seconds":1800}),
    )
    .await?;
    tx.commit().await?;
    let mut reply = ok(json!({"mfa_verified":true}));
    reply.cookie = Some(cookie(&state.config, &value, 1800));
    Ok(reply)
}
pub(super) async fn route(
    state: &IdentityState,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
    body: Value,
    request: Uuid,
) -> Result<Reply> {
    if !enabled(&state.config) {
        return Err(missing());
    }
    if headers.contains_key("authorization") {
        return Err(denied(
            "staff browser session required; API keys are not staff credentials",
        ));
    }
    if path == "/v1/internal/auth/login" && method == Method::POST {
        return login(state, body, request).await;
    }
    if path == "/v1/internal/auth/mfa" && method == Method::POST {
        return mfa(state, headers, body, request).await;
    }
    if path == "/v1/internal/auth/logout" && method == Method::POST {
        let _: Empty = parse(body)?;
        let mut tx = state.pool.begin().await?;
        if let Ok(row) = record(&mut tx, headers, &state.config, false).await {
            let id: Uuid = row.try_get("id")?;
            let user: Uuid = row.try_get("user_id")?;
            db::query("DELETE FROM iam_sessions WHERE id=$1 AND audience='staff'")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            audit(
                &mut tx,
                None,
                user,
                "staff.signed_out",
                id,
                request,
                json!({}),
            )
            .await?;
        }
        tx.commit().await?;
        let mut reply = ok(json!({"signed_out":true}));
        reply.cookie = Some(cookie(&state.config, "", 0));
        return Ok(reply);
    }
    if let Some(org) = restrictions::path(path) {
        return restrictions::route(state, method, org, headers, body, request)
            .await
            .map(ok);
    }
    // Authenticate before any provider read and release the DB connection during
    // external I/O. Recheck after the probe so revocation cannot return stale data.
    if method == Method::GET && path == "/v1/internal/integrations" {
        let mut conn = state.pool.acquire().await?;
        let row = record(&mut conn, headers, &state.config, true).await?;
        let user: Uuid = row.try_get("user_id")?;
        rate(&mut conn, &format!("staff-integrations:{user}"), 20).await?;
        drop(conn);
        let value = integrations::staff_snapshot(&state.config).await;
        let mut tx = state.pool.begin().await?;
        record(&mut tx, headers, &state.config, true).await?;
        audit(
            &mut tx,
            None,
            user,
            "staff.integrations_read",
            user,
            request,
            json!({"environment":state.config.environment}),
        )
        .await?;
        tx.commit().await?;
        return Ok(ok(value));
    }
    let mut tx = state.pool.begin().await?;
    let row = record(&mut tx, headers, &state.config, true).await?;
    let user: Uuid = row.try_get("user_id")?;
    if let Some(section) = staff_sections::section(path) {
        if method != Method::GET {
            return Err(missing());
        }
        db::query("SELECT user_id FROM iam_staff_access WHERE user_id=$1 AND active AND platform_read FOR SHARE").bind(user).fetch_optional(&mut *tx).await?.ok_or_else(|| denied("platform record visibility requires an explicit staff grant"))?;
        rate(&mut tx, &format!("staff-records:{user}"), 60).await?;
        let value = staff_sections::read(&mut tx, &state.config, section).await?;
        record(&mut tx, headers, &state.config, true).await?;
        audit(
            &mut tx,
            None,
            user,
            "staff.platform_records_read",
            user,
            request,
            json!({"section":section,"environment":state.config.environment}),
        )
        .await?;
        tx.commit().await?;
        return Ok(ok(value));
    }
    let value = match (method, path) {
        (&Method::GET, "/v1/internal/session") => {
            let restrict = restrictions::granted(&mut tx, user).await?;
            let mut scopes = vec!["internal.overview.read"];
            if row.try_get::<bool, _>("platform_read")? {
                scopes.push("internal.platform.read");
            }
            if restrict {
                scopes.push(restrictions::PERMISSION);
            }
            json!({"staff_id":user,"email":row.try_get::<String,_>("email")?,"name":row.try_get::<String,_>("display_name")?,"role":if restrict{"organization_reviewer"}else{"read_only_admin"},"permissions":scopes,"mfa_verified":true,"environment":state.config.environment,"expires_epoch":row.try_get::<i64,_>("expires_epoch")?})
        }
        (&Method::GET, "/v1/internal/overview") => {
            let counts=db::query("SELECT (SELECT count(*) FROM organizations) AS organizations,(SELECT count(*) FROM iam_users) AS users,(SELECT count(*) FROM native_wallet_accounts) AS wallets,(SELECT count(*) FROM commercial_payment_receipts r JOIN commercial_checkouts c ON c.id=r.checkout_id WHERE c.state='paid') AS payment_receipts").fetch_one(&mut *tx).await?;
            json!({"environment":state.config.environment,"organizations":counts.try_get::<i64,_>("organizations")?,"users":counts.try_get::<i64,_>("users")?,"wallets":counts.try_get::<i64,_>("wallets")?,"verified_test_payment_receipts":counts.try_get::<i64,_>("payment_receipts")?,"financial_execution_enabled":false,"administrative_writes_enabled":false})
        }
        _ => return Err(missing()),
    };
    audit(
        &mut tx,
        None,
        user,
        if path.ends_with("overview") {
            "staff.overview_read"
        } else {
            "staff.session_read"
        },
        user,
        request,
        json!({"environment":state.config.environment}),
    )
    .await?;
    tx.commit().await?;
    Ok(ok(value))
}

pub async fn access_operator(
    pool: &PgPool,
    config: &Config,
    args: Vec<String>,
) -> std::result::Result<Value, &'static str> {
    let reviewer = args
        .first()
        .is_some_and(|s| s == "grant-restrictions-reviewer");
    if config.environment != "staging"
        || args.len() != if reviewer { 3 } else { 2 }
        || !matches!(
            args[0].as_str(),
            "grant-readonly" | "grant-platform-readonly" | "revoke" | "grant-restrictions-reviewer"
        )
    {
        return Err(
            "staging staff-access: grant-readonly|grant-platform-readonly|revoke <email>; grant-restrictions-reviewer <email> <operator-reference>",
        );
    }
    let address = email(&args[1]).map_err(|_| "valid existing email required")?;
    let reference = if reviewer {
        native_financial::text(&args[2], 120).map_err(|_| "operator reference required")?
    } else {
        format!("host_operator_{}", Uuid::new_v4())
    };
    if reference.chars().count() < 8 {
        return Err("operator reference must identify this grant review");
    }
    let result:Result<Value>=async {
        let mut tx=pool.begin().await?;
        let user:Uuid=db::query_scalar("SELECT id FROM iam_users WHERE email=$1 AND email_verified AND mfa_cipher IS NOT NULL FOR UPDATE").bind(address).fetch_optional(&mut *tx).await?.ok_or_else(||denied("existing verified email and MFA required"))?;
        let had_restrictions=restrictions::granted(&mut tx,user).await?;
        let grant=args[0]!="revoke";let platform=matches!(args[0].as_str(),"grant-platform-readonly"|"grant-restrictions-reviewer");
        db::query("INSERT INTO iam_staff_access(user_id,role,active,platform_read) VALUES($1,'read_only_admin',$2,$3) ON CONFLICT(user_id) DO UPDATE SET active=excluded.active,platform_read=excluded.platform_read").bind(user).bind(grant).bind(platform).execute(&mut *tx).await?;
        db::query("INSERT INTO iam_staff_restriction_grants(id,user_id,granted,operator_reference) VALUES($1,$2,$3,$4)").bind(Uuid::new_v4()).bind(user).bind(reviewer).bind(&reference).execute(&mut *tx).await?;
        if !platform || reviewer || had_restrictions {db::query("DELETE FROM iam_sessions WHERE user_id=$1 AND audience='staff'").bind(user).execute(&mut *tx).await?;}
        let mut scopes=if platform {vec!["internal.overview.read","internal.platform.read"]}else if grant {vec!["internal.overview.read"]}else{vec![]};
        if reviewer {scopes.push(restrictions::PERMISSION);}
        audit(&mut tx,None,user,if reviewer{"staff.restriction_permission_granted_by_host_operator"}else if platform{"staff.platform_readonly_granted_by_host_operator"}else if grant{"staff.readonly_granted_by_host_operator"}else{"staff.access_revoked_by_host_operator"},user,Uuid::new_v4(),json!({"permissions":scopes,"operator_reference":reference,"environment":"staging","operator_origin":"host_operator","target_user_id":user})).await?;
        tx.commit().await?;
        Ok(json!({"user_id":user,"active":grant,"role":if reviewer{"organization_reviewer"}else{"read_only_admin"},"environment":"staging","financial_or_admin_writes":reviewer,"platform_records_read":platform,"organization_restrictions_write":reviewer,"signing_or_funds_authority":false}))
    }.await;
    result.map_err(|_| "staff access change failed; verify existing verified account and database")
}

#[cfg(test)]
pub(crate) async fn assert_restrictions(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    h: &HeaderMap,
) -> Value {
    restrictions::tests::assert_lifecycle(state, org, user, h).await
}

#[cfg(test)]
mod tests {
    use super::*;
    fn need<T, E>(value: std::result::Result<T, E>) -> T {
        value.unwrap_or_else(|_| panic!("isolated staff assertion failed"))
    }

    #[tokio::test]
    #[ignore = "requires a new disposable azums_staff_qa PostgreSQL"]
    async fn password_mfa_grants_and_session_audiences_are_enforced() {
        let url = need(std::env::var("AZUMS_TEST_DATABASE_URL"));
        let pool = need(
            db::postgres::PgPoolOptions::new()
                .max_connections(5)
                .connect(&url)
                .await,
        );
        let database: String = need(
            db::query_scalar("SELECT current_database()")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(database, "azums_staff_qa");
        need(azums_platform::migrator().run(&pool).await);
        let count: i64 = need(
            db::query_scalar("SELECT count(*) FROM iam_users")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(count, 0);
        let config = Config {
            environment: "staging".into(),
            database_url: url,
            sandbox_token: "staff-test-unused".repeat(4),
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
        let user = Uuid::new_v4();
        let seed = crypto::random_seed();
        let password = "isolated staff password not a real account";
        let encoded = need(crypto::password_hash(password));
        let cipher = need(crypto::seal(
            &state.config.identity_key,
            &format!("totp:{user}"),
            &seed,
        ));
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,'staff@example.test','Isolated staff',$2,true,$3)").bind(user).bind(encoded).bind(cipher).execute(&pool).await);
        // A verified customer / owner is not staff without an explicit host grant.
        let customer = crypto::random_token();
        need(db::query("INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)").bind(Uuid::new_v4()).bind(user).bind(crypto::hash(&customer)).execute(&pool).await);
        let mut customer_headers = HeaderMap::new();
        customer_headers.insert(
            "cookie",
            need(HeaderValue::from_str(&format!(
                "__Host-azums_staging_session={customer}"
            ))),
        );
        assert!(
            route(
                &state,
                &Method::GET,
                "/v1/internal/session",
                &customer_headers,
                json!({}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        assert!(
            login(
                &state,
                json!({"email":"staff@example.test","password":password}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        need(
            access_operator(
                &pool,
                &state.config,
                vec!["grant-readonly".into(), "staff@example.test".into()],
            )
            .await,
        );
        assert!(
            login(
                &state,
                json!({"email":"staff@example.test","password":"wrong password"}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        let challenge = need(
            login(
                &state,
                json!({"email":"staff@example.test","password":password}),
                Uuid::new_v4(),
            )
            .await,
        );
        let header = challenge.cookie.unwrap_or_default();
        assert!(
            header.contains("HttpOnly")
                && header.contains("SameSite=Strict")
                && header.contains("Max-Age=300")
        );
        let mut headers = HeaderMap::new();
        headers.insert(
            "cookie",
            need(HeaderValue::from_str(
                header.split(';').next().unwrap_or_default(),
            )),
        );
        assert!(
            route(
                &state,
                &Method::GET,
                "/v1/internal/overview",
                &headers,
                json!({}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        assert!(
            mfa(&state, &headers, json!({"code":"invalid"}), Uuid::new_v4())
                .await
                .is_err()
        );
        let code = need(crypto::totp(&seed, now() / 30, 6));
        let (left, right) = tokio::join!(
            mfa(&state, &headers, json!({"code":code}), Uuid::new_v4()),
            mfa(&state, &headers, json!({"code":code}), Uuid::new_v4())
        );
        let verified = match (left, right) {
            (Ok(value), Err(_)) | (Err(_), Ok(value)) => value,
            _ => panic!("exactly one concurrent MFA verification may succeed"),
        };
        assert!(
            mfa(&state, &headers, json!({"code":code}), Uuid::new_v4())
                .await
                .is_err(),
            "old challenge must not replay"
        );
        let header = verified.cookie.unwrap_or_default();
        assert!(header.contains("Max-Age=1800"));
        headers.insert(
            "cookie",
            need(HeaderValue::from_str(
                header.split(';').next().unwrap_or_default(),
            )),
        );
        let mut conn = need(pool.acquire().await);
        assert!(
            session(&mut conn, &headers, true, &state.config)
                .await
                .is_err(),
            "staff cookie cannot enter customer authentication"
        );
        let value = need(token(&headers, &state.config)).to_owned();
        let mut misnamed = HeaderMap::new();
        misnamed.insert(
            "cookie",
            need(HeaderValue::from_str(&format!(
                "__Host-azums_staging_session={value}"
            ))),
        );
        assert!(
            session(&mut conn, &misnamed, true, &state.config)
                .await
                .is_err(),
            "even a relabeled staff token cannot authenticate as customer"
        );
        assert!(
            session(&mut conn, &customer_headers, true, &state.config)
                .await
                .is_ok(),
            "original customer session is preserved"
        );
        drop(conn);
        let result = need(
            route(
                &state,
                &Method::GET,
                "/v1/internal/session",
                &headers,
                json!({}),
                Uuid::new_v4(),
            )
            .await,
        );
        assert_eq!(result.body["role"], "read_only_admin");
        let result = need(
            route(
                &state,
                &Method::GET,
                "/v1/internal/overview",
                &headers,
                json!({}),
                Uuid::new_v4(),
            )
            .await,
        );
        assert_eq!(result.body["users"], 1);
        assert_eq!(result.body["administrative_writes_enabled"], false);
        let result = need(
            route(
                &state,
                &Method::GET,
                "/v1/internal/integrations",
                &headers,
                json!({}),
                Uuid::new_v4(),
            )
            .await,
        );
        assert_eq!(result.body["real_money_enabled"], false);
        assert_eq!(result.body["providers"].as_array().map(Vec::len), Some(4));
        assert!(
            result.body["providers"]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .all(|p| p["connection"] == "not_checked" && p["production_approved"] == false)
        );
        assert!(
            route(
                &state,
                &Method::GET,
                "/v1/internal/integrations",
                &customer_headers,
                json!({}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        let org = Uuid::new_v4();
        let other = Uuid::new_v4();
        for id in [org, other] {
            need(
                db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated connections')")
                    .bind(id)
                    .execute(&pool)
                    .await,
            );
        }
        need(
            db::query(
                "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
            )
            .bind(org)
            .bind(user)
            .execute(&pool)
            .await,
        );
        let own_path = format!("/v1/organizations/{org}/integrations");
        let other_path = format!("/v1/organizations/{other}/integrations");
        let result =
            need(integrations::customer(&state, &Method::GET, &own_path, &customer_headers).await);
        assert_eq!(result.body["real_money_enabled"], false);
        assert!(
            result.body["providers"]
                .as_array()
                .unwrap_or(&vec![])
                .iter()
                .all(|p| p["connection"] == "not_checked" && p["checked_at_epoch"].is_null())
        );
        assert!(
            integrations::customer(&state, &Method::GET, &other_path, &customer_headers)
                .await
                .is_err(),
            "capability reads must not bypass tenant membership"
        );
        assert!(
            integrations::customer(&state, &Method::GET, &own_path, &headers)
                .await
                .is_err(),
            "staff cookie is not a customer session"
        );
        assert!(
            integrations::customer(&state, &Method::POST, &own_path, &customer_headers)
                .await
                .is_err(),
            "capabilities cannot enable a financial workflow"
        );
        assert!(result.body.get("organization_id").is_none());
        let mut bearer = headers.clone();
        bearer.insert(
            "authorization",
            HeaderValue::from_static("Bearer azums_staging_not-staff"),
        );
        assert!(
            route(
                &state,
                &Method::GET,
                "/v1/internal/overview",
                &bearer,
                json!({}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        // Viewing the console never confers platform record access implicitly.
        assert!(
            route(
                &state,
                &Method::GET,
                "/v1/internal/sections/organizations",
                &headers,
                json!({}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        need(
            access_operator(
                &pool,
                &state.config,
                vec![
                    "grant-platform-readonly".into(),
                    "staff@example.test".into(),
                ],
            )
            .await,
        );
        let granted = need(
            route(
                &state,
                &Method::GET,
                "/v1/internal/session",
                &headers,
                json!({}),
                Uuid::new_v4(),
            )
            .await,
        );
        assert_eq!(
            granted.body["permissions"],
            json!(["internal.overview.read", "internal.platform.read"])
        );
        for section in staff_sections::SECTIONS {
            let path = format!("/v1/internal/sections/{section}");
            let result = need(
                route(
                    &state,
                    &Method::GET,
                    &path,
                    &headers,
                    json!({}),
                    Uuid::new_v4(),
                )
                .await,
            );
            assert_eq!(result.body["section"], *section);
            assert_eq!(result.body["environment"], "staging");
            assert_eq!(result.body["administrative_writes_enabled"], false);
            assert_eq!(result.body["financial_execution_enabled"], false);
            let rows = result.body["rows"]
                .as_array()
                .unwrap_or_else(|| panic!("bounded records"));
            assert!(rows.len() <= 50);
            let serialized = result.body.to_string();
            assert!(!serialized.contains(password));
            for row in rows {
                let values = row
                    .as_object()
                    .unwrap_or_else(|| panic!("projection object"));
                for key in values.keys() {
                    assert!(
                        ![
                            "password_hash",
                            "mfa_cipher",
                            "payload_cipher",
                            "token_hash",
                            "authorization_url",
                            "cancellation_token_cipher",
                            "attestation_cipher"
                        ]
                        .contains(&key.as_str())
                    );
                }
            }
            assert!(
                route(
                    &state,
                    &Method::GET,
                    &path,
                    &customer_headers,
                    json!({}),
                    Uuid::new_v4()
                )
                .await
                .is_err()
            );
            assert!(
                route(
                    &state,
                    &Method::POST,
                    &path,
                    &headers,
                    json!({}),
                    Uuid::new_v4()
                )
                .await
                .is_err()
            );
        }
        assert!(!path("/v1/internal/sections/not-a-section"));
        // Expiry is authoritative, not just a client-side timeout.
        need(
            db::query(
                "UPDATE iam_sessions SET expires_at=now()-interval '1 second' WHERE token_hash=$1",
            )
            .bind(crypto::hash(&value))
            .execute(&pool)
            .await,
        );
        assert!(
            route(
                &state,
                &Method::GET,
                "/v1/internal/session",
                &headers,
                json!({}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        need(db::query("UPDATE iam_sessions SET expires_at=now()+interval '30 minutes' WHERE token_hash=$1").bind(crypto::hash(&value)).execute(&pool).await);
        need(
            access_operator(
                &pool,
                &state.config,
                vec!["revoke".into(), "staff@example.test".into()],
            )
            .await,
        );
        assert!(
            route(
                &state,
                &Method::GET,
                "/v1/internal/overview",
                &headers,
                json!({}),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        let audits: i64 = need(
            db::query_scalar("SELECT count(*) FROM iam_audit WHERE action LIKE 'staff.%'")
                .fetch_one(&pool)
                .await,
        );
        assert!(audits >= 7);
        assert!(
            db::query("DELETE FROM iam_audit WHERE action LIKE 'staff.%'")
                .execute(&pool)
                .await
                .is_err()
        );
        let staff_rows: i64 = need(
            db::query_scalar("SELECT count(*) FROM iam_sessions WHERE audience='staff'")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(staff_rows, 0);
        pool.close().await;
    }
    #[test]
    fn hosted_staff_cookie_is_separate_and_hardened() {
        assert_ne!(
            cookie_name("staging", true),
            session_cookie_name("staging", true)
        );
        assert_ne!(cookie_name("staging", true), cookie_name("sandbox", true));
        assert_eq!(cookie_name("production", true), "azums_disabled_staff");
        assert!(!path("/v1/internal/enforcement-actions"));
        assert!(path("/v1/internal/auth/login"));
    }
}
