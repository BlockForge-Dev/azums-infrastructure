//! Authoritative staging workspace access; free Developer is not a paid receipt.
use super::*;
pub(super) fn path(path: &str) -> bool {
    matches!(path.trim_matches('/').split('/').collect::<Vec<_>>().as_slice(), ["v1","organizations",org,"access"] if uid(org).is_ok())
}
pub(super) async fn route(state: &IdentityState, path: &str, headers: &HeaderMap) -> Result<Reply> {
    let org = uid(path
        .trim_matches('/')
        .split('/')
        .nth(2)
        .ok_or_else(missing)?)?;
    let mut conn = state.pool.acquire().await?;
    let principal = operations::authenticate_org(&mut conn, headers, org, &state.config).await?;
    operations::require(&principal, "organization:read", false)?;
    let developer = paystack::developer_access(&mut conn, &state.config, org).await?;
    let limit = paystack::team_seat_limit(&mut conn, &state.config, org).await?;
    let members = if operations::require(&principal, "members:read", false).is_ok() {
        Some(
            db::query_scalar::<_, i64>(
                "SELECT count(*) FROM iam_memberships WHERE organization_id=$1 AND active",
            )
            .bind(org)
            .fetch_one(&mut *conn)
            .await?,
        )
    } else {
        None
    };
    let pending = if members.is_some() {
        Some(db::query_scalar::<_,i64>("SELECT count(DISTINCT email) FROM iam_invitations WHERE organization_id=$1 AND accepted_at IS NULL AND expires_at>now()").bind(org).fetch_one(&mut *conn).await?)
    } else {
        None
    };
    let entitlement = match paystack::feature(&mut conn, &state.config, org, "api_keys").await {
        Ok(()) => true,
        Err(Error(StatusCode::PAYMENT_REQUIRED, _)) => false,
        Err(e) => return Err(e),
    };
    let can_keys = entitlement && operations::require(&principal, "keys:write", true).is_ok();
    let can_invite = entitlement
        && operations::require(&principal, "members:write", true).is_ok()
        && limit.is_none_or(|max| members.unwrap_or(0) + pending.unwrap_or(0) < max);
    Ok(ok(
        json!({"environment":state.config.environment,"access_mode":if developer{"developer_free"}else if entitlement{"subscription_access"}else{"payment_required"},"testnet_only":state.config.environment=="staging","team_seats":limit,"active_members":members,"pending_invitations":pending,"can_issue_api_keys":can_keys,"can_invite_members":can_invite,"supported_key_scopes":KEY_SCOPES,"real_money_enabled":false}),
    ))
}

#[cfg(test)]
pub(super) async fn assert_identity_boundaries(original: &IdentityState) {
    #[track_caller]
    fn need<T, E>(r: std::result::Result<T, E>) -> T {
        match r {
            Ok(value) => value,
            Err(_) => panic!("isolated identity workflow regression"),
        }
    }
    let mut state = original.clone();
    let mut config = (*state.config).clone();
    config.environment = "staging".into();
    config.pilot_emails = vec![
        "invite-staging@example.test".into(),
        "other-invite@example.test".into(),
    ];
    state.config = Arc::new(config);
    let pool = &state.pool;
    let org = Uuid::new_v4();
    let other = Uuid::new_v4();
    let owner = Uuid::new_v4();
    let developer = Uuid::new_v4();
    for id in [org, other] {
        need(
            db::query(
                "INSERT INTO organizations(id,name) VALUES($1,'Isolated Developer access QA')",
            )
            .bind(id)
            .execute(pool)
            .await,
        );
    }
    let mut headers = HeaderMap::new();
    let token = crypto::random_token();
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,'identity-owner@example.test','Identity QA','unusable-isolated-hash',true,$2)").bind(owner).bind(vec![1_u8]).execute(pool).await);
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,'identity-developer@example.test','Identity QA developer','unusable-isolated-hash',true,$2)").bind(developer).bind(vec![1_u8]).execute(pool).await);
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(org)
        .bind(owner)
        .execute(pool)
        .await,
    );
    need(db::query("INSERT INTO iam_memberships(organization_id,user_id,role,active) VALUES($1,$2,'developer',false)").bind(org).bind(developer).execute(pool).await);
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(owner)
        .bind(crypto::hash(&token))
        .execute(pool)
        .await,
    );
    headers.insert(
        "cookie",
        need(format!("__Host-azums_staging_session={token}").parse()),
    );
    let before = need(route(&state, &format!("/v1/organizations/{org}/access"), &headers).await);
    assert_eq!(before.body["access_mode"], "developer_free");
    assert_eq!(before.body["team_seats"], 2);
    assert_eq!(before.body["can_issue_api_keys"], true);
    assert!(
        route(
            &state,
            &format!("/v1/organizations/{other}/access"),
            &headers
        )
        .await
        .is_err(),
        "foreign tenant metadata rejected"
    );
    let key_path = format!("/v1/organizations/{org}/keys");
    let body = json!({"name":"Genuine staging API credential","scopes":["organization:read","wallets:read"],"environment":"staging","expires_in_seconds":86400});
    let key = need(
        operations::execute(
            &state,
            &Method::POST,
            &key_path,
            &headers,
            body.clone(),
            Uuid::new_v4(),
        )
        .await,
    );
    let id = need(key.body["id"].as_str().ok_or(()));
    let secret = need(key.body["secret"].as_str().ok_or(()));
    assert!(secret.starts_with("azums_staging_"));
    let listed = need(
        operations::execute(
            &state,
            &Method::GET,
            &key_path,
            &headers,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    assert!(
        !listed.body.to_string().contains(secret),
        "secret is not returned by metadata reads"
    );
    let mut wrong = body.clone();
    wrong["environment"] = json!("production");
    assert!(
        operations::execute(
            &state,
            &Method::POST,
            &key_path,
            &headers,
            wrong,
            Uuid::new_v4()
        )
        .await
        .is_err(),
        "staging cannot issue live credential"
    );
    let rotated = need(
        operations::execute(
            &state,
            &Method::POST,
            &format!("{key_path}/{id}/rotate"),
            &headers,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    let mut api = HeaderMap::new();
    api.insert("authorization", need(format!("Bearer {secret}").parse()));
    let mut conn = need(pool.acquire().await);
    assert!(
        operations::authenticate_org(&mut conn, &api, org, &state.config)
            .await
            .is_err(),
        "rotated key revoked atomically"
    );
    drop(conn);
    let new_id = need(rotated.body["id"].as_str().ok_or(()));
    need(
        operations::execute(
            &state,
            &Method::DELETE,
            &format!("{key_path}/{new_id}"),
            &headers,
            json!({}),
            Uuid::new_v4(),
        )
        .await,
    );
    let invitation = format!("/v1/organizations/{org}/invitations");
    let invite = json!({"email":"invite-staging@example.test","role":"developer"});
    let first = need(
        operations::execute(
            &state,
            &Method::POST,
            &invitation,
            &headers,
            invite.clone(),
            Uuid::new_v4(),
        )
        .await,
    );
    let replay = need(
        operations::execute(
            &state,
            &Method::POST,
            &invitation,
            &headers,
            invite,
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(
        first.body["invitation_id"], replay.body["invitation_id"],
        "original invitation replay sends once"
    );
    assert!(
        operations::execute(
            &state,
            &Method::POST,
            &invitation,
            &headers,
            json!({"email":"other-invite@example.test","role":"developer"}),
            Uuid::new_v4()
        )
        .await
        .is_err(),
        "two-seat allowance reserves the pending invitation"
    );
    let count: i64 = need(
        db::query_scalar("SELECT count(*) FROM iam_invitations WHERE organization_id=$1")
            .bind(org)
            .fetch_one(pool)
            .await,
    );
    assert_eq!(count, 1);
    let sent:i64=need(db::query_scalar("SELECT count(*) FROM iam_mail_outbox WHERE recipient='invite-staging@example.test' AND kind='invitation'").fetch_one(pool).await);
    assert_eq!(sent, 1, "invitation replay does not enqueue another email");
    let mut conn = need(pool.acquire().await);
    assert!(
        paystack::require_team_seat(&mut conn, &state.config, org, false)
            .await
            .is_ok(),
        "pending recipient can consume the reserved seat"
    );
    drop(conn);
    assert!(
        operations::execute(
            &state,
            &Method::PATCH,
            &format!("/v1/organizations/{org}/members/{owner}"),
            &headers,
            json!({"role":"developer","active":false}),
            Uuid::new_v4()
        )
        .await
        .is_err(),
        "owner protection retained"
    );
    need(
        db::query("UPDATE iam_sessions SET mfa_verified=false WHERE user_id=$1")
            .bind(owner)
            .execute(pool)
            .await,
    );
    assert!(
        route(&state, &format!("/v1/organizations/{org}/access"), &headers)
            .await
            .is_err(),
        "MFA cannot be bypassed for workspace setup"
    );
}
