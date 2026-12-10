//! Customer-owned public passkey preparation only. This module cannot call a
//! provider, create an organization, grant authority, sign or broadcast anything.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Scope {
    pub attempt_id: Uuid,
    pub organization_id: Uuid,
    pub owner_id: Uuid,
    pub provider_parent: Uuid,
    pub(super) issued_epoch: u64,
    pub(super) expires_epoch: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) continuation_id: Option<Uuid>,
}
impl Scope {
    pub(super) fn validate(
        &self,
        environment: &str,
        origin: &str,
        epoch: u64,
    ) -> std::result::Result<(), &'static str> {
        if environment != "staging"
            || origin != "https://staging.getazums.com"
            || (![
                "ff2cd097-f846-4453-b395-a2c944c85771",
                "f1577464-b68b-43c1-abc2-da162d1b7f17",
            ]
            .contains(&self.attempt_id.to_string().as_str())
                && self.continuation_id.is_none())
            || self.attempt_id.is_nil()
            || self
                .continuation_id
                .is_some_and(|id| id.is_nil() || id == self.attempt_id)
            || self.organization_id.to_string() != "ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8"
            || self.owner_id.to_string() != "163af4f1-ed18-4aad-ba8f-a791e2464c2e"
            || self.provider_parent.to_string() != "60d45888-5f74-48f4-bfcf-104c6ff09050"
            || self.expires_epoch <= self.issued_epoch
            || self.expires_epoch - self.issued_epoch > 900
            || epoch < self.issued_epoch
            || epoch >= self.expires_epoch
        {
            return Err("exact bounded founder-approved manual enrollment scope required");
        }
        Ok(())
    }
}
pub(super) fn load(config: &Config) -> Result<(Scope, String)> {
    let path = std::env::var("AZUMS_MANUAL_WALLET_ENROLLMENT_FILE").map_err(|_| unavailable())?;
    let raw = std::fs::read(path).map_err(|_| unavailable())?;
    if raw.len() > 4096 {
        return Err(unavailable());
    }
    let scope: Scope = serde_json::from_slice(&raw).map_err(|_| unavailable())?;
    scope
        .validate(&config.environment, &config.browser_origin, now())
        .map_err(|_| unavailable())?;
    let encoded = serde_json::to_string(&scope).map_err(|_| internal())?;
    Ok((scope, crypto::hash(&encoded)))
}
fn unavailable() -> Error {
    Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "manual customer enrollment is unavailable",
    )
}
pub(super) fn target(config: &Config, org: Uuid, owner: Uuid) -> Option<(Scope, String)> {
    load(config)
        .ok()
        .filter(|(s, _)| s.organization_id == org && s.owner_id == owner)
}
pub(super) async fn available(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
) -> Result<bool> {
    let mut conn = state.pool.acquire().await?;
    let Ok(s) = session(&mut conn, headers, false, &state.config).await else {
        return Ok(false);
    };
    let Some((scope, _)) = target(&state.config, org, s.user_id) else {
        return Ok(false);
    };
    Ok(!consumed(&mut conn, &scope).await?)
}
pub(super) async fn consumed(conn: &mut PgConnection, scope: &Scope) -> Result<bool> {
    let scope_sha = crypto::hash(&serde_json::to_string(scope).map_err(|_| internal())?);
    Ok(db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE manual_attempt_id=$1) OR EXISTS(SELECT 1 FROM native_wallet_accounts WHERE organization_id=$2) OR CASE WHEN $3::uuid IS NULL THEN EXISTS(SELECT 1 FROM turnkey_oneoff_creations WHERE organization_id=$2) ELSE NOT turnkey_continuation_enrollment_allowed($3,$1,$2,$4,$5,$6) END")
        .bind(scope.attempt_id).bind(scope.organization_id).bind(scope.continuation_id).bind(scope.owner_id).bind(scope.provider_parent).bind(scope_sha).fetch_one(conn).await?)
}
pub(super) async fn watchdog(
    pool: &PgPool,
    config: &Config,
) -> std::result::Result<(), &'static str> {
    if config.environment != "staging" {
        return Err("watchdog is staging-only");
    }
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "watchdog storage unavailable")?;
    let rows:Vec<(Uuid,String,String)>=db::query_as("UPDATE turnkey_oneoff_creations SET state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,closed_at=clock_timestamp(),closure_sha256=intent_sha256 WHERE state IN ('prepared','reserved') AND clock_timestamp()>=expires_at RETURNING id,state,intent_sha256")
        .fetch_all(&mut *tx).await.map_err(|_|"timeout closure unavailable")?;
    for (id, state, sha) in &rows {
        db::query(
            "INSERT INTO turnkey_oneoff_events(attempt_id,event,evidence_sha256) VALUES($1,$2,$3)",
        )
        .bind(id)
        .bind(state)
        .bind(sha)
        .execute(&mut *tx)
        .await
        .map_err(|_| "timeout evidence unavailable")?;
    }
    db::query("UPDATE turnkey_native_device_windows SET state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE closed_at IS NULL AND expires_epoch<=floor(extract(epoch FROM clock_timestamp()))")
        .execute(&mut *tx).await.map_err(|_|"native timeout closure unavailable")?;
    // An enrollment already bound to an armed attempt cannot be reset by expiry.
    db::query("UPDATE native_wallet_enrollments e SET state='expired',last_code='manual_credential_window_expired',updated_at=now() WHERE manual_attempt_id IS NOT NULL AND state IN ('awaiting_credential','awaiting_manual_approval') AND expires_at<=clock_timestamp() AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_creations g WHERE g.id=e.manual_attempt_id)").execute(&mut *tx).await.map_err(|_|"manual draft expiry unavailable")?;
    db::query("INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES($1)")
        .bind(Uuid::new_v4())
        .execute(&mut *tx)
        .await
        .map_err(|_| "watchdog heartbeat unavailable")?;
    tx.commit()
        .await
        .map_err(|_| "timeout result uncertain; inspect original records")?;
    println!(
        "{}",
        json!({"watchdog_tick":true,"attempts_closed":rows.len(),"provider_requests":0,"provider_permission_granted":false})
    );
    Ok(())
}

#[cfg(test)]
pub(super) async fn assert_storage_boundaries(stage: &IdentityState) {
    #[track_caller]
    fn need<T, E>(r: std::result::Result<T, E>) -> T {
        match r {
            Ok(v) => v,
            Err(_) => panic!("isolated manual handoff boundary"),
        }
    }
    let config = Config {
        browser_origin: "https://staging.getazums.com".into(),
        ..(*stage.config).clone()
    };
    let state = IdentityState {
        config: Arc::new(config),
        pool: stage.pool.clone(),
    };
    let (scope, scope_sha) = need(load(&state.config));
    let pool = &state.pool;
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated manual handoff QA')")
            .bind(scope.organization_id)
            .execute(pool)
            .await,
    );
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,'manual-owner@example.test','Manual QA','unusable-isolated-hash',true,$2)").bind(scope.owner_id).bind(vec![1u8]).execute(pool).await);
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(scope.organization_id)
        .bind(scope.owner_id)
        .execute(pool)
        .await,
    );
    let token = crypto::random_token();
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(scope.owner_id)
        .bind(crypto::hash(&token))
        .execute(pool)
        .await,
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        "cookie",
        need(format!("__Host-azums_staging_session={token}").parse()),
    );
    headers.insert("origin", need("https://staging.getazums.com".parse()));
    headers.insert("x-azums-csrf", need("1".parse()));
    headers.insert("idempotency-key", need("manual-original-qa".parse()));
    assert!(need(
        available(&state, &headers, scope.organization_id).await
    ));
    assert!(!need(available(&state, &headers, Uuid::new_v4()).await));
    let org = scope.organization_id;
    let begin = need(
        super::native_wallets::route(
            &state,
            &Method::POST,
            org,
            &["wallet-enrollments"],
            &headers,
            json!({"customer_reference":"manual_customer"}),
            Uuid::new_v4(),
        )
        .await,
    );
    let id = need(uid(need(begin["id"].as_str().ok_or(()))));
    assert_eq!(begin["state"], "awaiting_credential");
    let resumed = need(
        super::native_wallets::route(
            &state,
            &Method::GET,
            org,
            &["wallet-enrollments"],
            &headers,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(resumed["enrollments"][0]["id"], begin["id"]);
    assert_eq!(resumed["enrollments"].as_array().map(Vec::len), Some(1));
    assert!(resumed["enrollments"][0].get("creation_options").is_none());
    assert!(
        resumed["enrollments"][0]
            .get("attestation_cipher")
            .is_none()
    );
    assert!(
        super::native_wallets::route(
            &state,
            &Method::GET,
            Uuid::new_v4(),
            &["wallet-enrollments"],
            &headers,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    need(
        db::query("UPDATE iam_sessions SET mfa_verified=false WHERE token_hash=$1")
            .bind(crypto::hash(&token))
            .execute(pool)
            .await,
    );
    assert!(
        super::native_wallets::route(
            &state,
            &Method::GET,
            org,
            &["wallet-enrollments"],
            &headers,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    need(
        db::query("UPDATE iam_sessions SET mfa_verified=true WHERE token_hash=$1")
            .bind(crypto::hash(&token))
            .execute(pool)
            .await,
    );
    let other = Uuid::new_v4();
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,'resume-reader@example.test','Resume reader','unusable-isolated-hash',true,$2)").bind(other).bind(vec![1u8]).execute(pool).await);
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'admin')",
        )
        .bind(org)
        .bind(other)
        .execute(pool)
        .await,
    );
    let other_token = crypto::random_token();
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(other)
        .bind(crypto::hash(&other_token))
        .execute(pool)
        .await,
    );
    let mut other_headers = headers.clone();
    other_headers.insert(
        "cookie",
        need(format!("__Host-azums_staging_session={other_token}").parse()),
    );
    let hidden = need(
        super::native_wallets::route(
            &state,
            &Method::GET,
            org,
            &["wallet-enrollments"],
            &other_headers,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(
        hidden["enrollments"],
        json!([]),
        "another member cannot resume the creator's enrollment"
    );
    let api_token = format!("azums_staging_{}", crypto::random_token());
    need(db::query("INSERT INTO iam_api_keys(id,organization_id,created_by,name,token_hash,prefix,scopes,expires_at,environment) VALUES($1,$2,$3,'Isolated resume scope',$4,$5,$6,now()+interval '5 minutes','staging')").bind(Uuid::new_v4()).bind(org).bind(other).bind(crypto::hash(&api_token)).bind(&api_token[..20]).bind(vec!["organization:read".to_string(),"wallets:read".to_string()]).execute(pool).await);
    let mut mixed = headers.clone();
    mixed.insert("authorization", need(format!("Bearer {api_token}").parse()));
    assert!(
        super::native_wallets::route(
            &state,
            &Method::GET,
            org,
            &["wallets"],
            &mixed,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_ok(),
        "key is valid for ordinary wallet reads"
    );
    assert!(
        super::native_wallets::route(
            &state,
            &Method::GET,
            org,
            &["wallet-enrollments"],
            &mixed,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err(),
        "a different API principal cannot borrow the creator cookie to resume setup"
    );
    assert!(!need(available(&state, &headers, org).await));
    let replay = need(
        super::native_wallets::route(
            &state,
            &Method::POST,
            org,
            &["wallet-enrollments"],
            &headers,
            json!({"customer_reference":"manual_customer"}),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(replay["id"], begin["id"]);
    let challenge = need(
        begin
            .pointer("/creation_options/challenge")
            .and_then(Value::as_str)
            .ok_or(()),
    );
    let test_credential =
        super::test_passkeys::Passkey::new(challenge, "https://staging.getazums.com", &[7u8; 32]);
    let attestation = need(serde_json::to_value(&test_credential.attestation));
    let e = id.to_string();
    let route = ["wallet-enrollments", e.as_str(), "credential"];
    let ready = need(
        super::native_wallets::route(
            &state,
            &Method::POST,
            org,
            &route,
            &headers,
            attestation.clone(),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(ready["state"], "awaiting_manual_approval");
    assert_eq!(ready["dispatch_attempts"], 0);
    assert_eq!(ready["provider_suborganization"], Value::Null);
    super::provider_oneoff::assert_exported_registration_binding(&state, id).await;
    let again = need(
        super::native_wallets::route(
            &state,
            &Method::POST,
            org,
            &route,
            &headers,
            attestation.clone(),
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(ready, again);
    let mut altered = attestation;
    altered["credentialId"] = json!(data_encoding::BASE64URL_NOPAD.encode(&[8u8; 32]));
    assert!(
        super::native_wallets::route(
            &state,
            &Method::POST,
            org,
            &route,
            &headers,
            altered,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    headers.insert("idempotency-key", need("manual-replacement-qa".parse()));
    assert!(
        super::native_wallets::route(
            &state,
            &Method::POST,
            org,
            &["wallet-enrollments"],
            &headers,
            json!({"customer_reference":"other_customer"}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    for sql in [
        "UPDATE native_wallet_enrollments SET manual_attempt_id=NULL WHERE id=$1",
        "UPDATE native_wallet_enrollments SET state='dispatching',dispatch_attempts=1 WHERE id=$1",
        "UPDATE native_wallet_enrollments SET expires_at=expires_at+interval '1 hour' WHERE id=$1",
        "DELETE FROM native_wallet_enrollments WHERE id=$1",
    ] {
        assert!(db::query(sql).bind(id).execute(pool).await.is_err());
    }
    let stored: String = need(
        db::query_scalar("SELECT manual_scope_sha256 FROM native_wallet_enrollments WHERE id=$1")
            .bind(id)
            .fetch_one(pool)
            .await,
    );
    assert_eq!(stored, scope_sha);
    let created: i64 = need(
        db::query_scalar("SELECT count(*) FROM turnkey_oneoff_creations WHERE id=$1")
            .bind(scope.attempt_id)
            .fetch_one(pool)
            .await,
    );
    assert_eq!(
        created, 0,
        "public passkey handoff cannot arm or create a provider workspace"
    );
    let mut no_auth = HeaderMap::new();
    no_auth.insert("origin", need("https://staging.getazums.com".parse()));
    assert!(
        super::native_wallets::route(
            &state,
            &Method::GET,
            org,
            &["wallets"],
            &no_auth,
            json!({}),
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    super::manual_reconciliation::assert_storage_boundaries(&state, id, &scope).await;
    let replacement = need(Uuid::parse_str("f1577464-b68b-43c1-abc2-da162d1b7f17"));
    let replacement_scope = Scope {
        attempt_id: replacement,
        ..scope
    };
    let mut conn = need(pool.acquire().await);
    assert!(
        need(consumed(&mut conn, &replacement_scope).await),
        "an existing guard consumes the workspace allowance even for a different candidate attempt"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_scope_and_window_cannot_expand() {
        let mut s:Scope=serde_json::from_value(json!({"attempt_id":"ff2cd097-f846-4453-b395-a2c944c85771","organization_id":"ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8","owner_id":"163af4f1-ed18-4aad-ba8f-a791e2464c2e","provider_parent":"60d45888-5f74-48f4-bfcf-104c6ff09050","issued_epoch":100,"expires_epoch":1000})).unwrap_or_else(|_|panic!("scope"));
        assert!(
            s.validate("staging", "https://staging.getazums.com", 100)
                .is_ok()
        );
        let original = s.attempt_id;
        s.attempt_id = Uuid::parse_str("f1577464-b68b-43c1-abc2-da162d1b7f17")
            .unwrap_or_else(|_| panic!("replacement"));
        assert!(
            s.validate("staging", "https://staging.getazums.com", 100)
                .is_ok()
        );
        s.attempt_id = Uuid::new_v4();
        assert!(
            s.validate("staging", "https://staging.getazums.com", 100)
                .is_err()
        );
        s.attempt_id = original;
        for (env, origin, epoch) in [
            ("production", "https://staging.getazums.com", 100),
            ("staging", "https://app.getazums.com", 100),
            ("staging", "https://staging.getazums.com", 99),
            ("staging", "https://staging.getazums.com", 1000),
        ] {
            assert!(s.validate(env, origin, epoch).is_err());
        }
        s.expires_epoch = 1001;
        assert!(
            s.validate("staging", "https://staging.getazums.com", 100)
                .is_err()
        );
        s.expires_epoch = 1000;
        s.owner_id = Uuid::new_v4();
        assert!(
            s.validate("staging", "https://staging.getazums.com", 100)
                .is_err()
        );
    }
}
