use super::*;

const PAGE_LIMIT: u16 = 200;

struct WalletPage {
    limit: u16,
    cursor: Option<Uuid>,
}

impl Default for WalletPage {
    fn default() -> Self {
        Self {
            limit: PAGE_LIMIT,
            cursor: None,
        }
    }
}

impl WalletPage {
    fn parse(query: &str) -> Result<Self> {
        if query.len() > 128 {
            return Err(bad("invalid wallet page query"));
        }
        let mut page = Self::default();
        let mut has_limit = false;
        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            match pair.split_once('=') {
                Some(("limit", value))
                    if !has_limit && value.bytes().all(|byte| byte.is_ascii_digit()) =>
                {
                    page.limit = value
                        .parse::<u16>()
                        .ok()
                        .filter(|limit| (1..=PAGE_LIMIT).contains(limit))
                        .ok_or_else(|| bad("wallet page limit must be 1 to 200"))?;
                    has_limit = true;
                }
                Some(("cursor", value)) if page.cursor.is_none() => {
                    let cursor = Uuid::parse_str(value)
                        .ok()
                        .filter(|id| !id.is_nil() && id.to_string() == value)
                        .ok_or_else(|| bad("invalid wallet page cursor"))?;
                    page.cursor = Some(cursor);
                }
                _ => return Err(bad("invalid wallet page query")),
            }
        }
        Ok(page)
    }
}

pub(crate) fn wallet_list_org(path: &str) -> Option<Uuid> {
    let tail = path.strip_prefix("/v1/organizations/")?;
    let id = tail.trim_end_matches('/').strip_suffix("/wallets")?;
    uid(id).ok()
}

pub(crate) async fn list_with_query(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    query: &str,
) -> Result<Value> {
    let mut conn = state.pool.acquire().await?;
    authorize(&mut conn, state, headers, org, false).await?;
    read(
        &mut conn,
        &state.config.environment,
        org,
        None,
        WalletPage::parse(query)?,
    )
    .await
}

pub(super) async fn read_default(
    state: &IdentityState,
    org: Uuid,
    target: Option<Uuid>,
) -> Result<Value> {
    let mut conn = state.pool.acquire().await?;
    read(
        &mut conn,
        &state.config.environment,
        org,
        target,
        WalletPage::default(),
    )
    .await
}

async fn read(
    conn: &mut PgConnection,
    environment: &str,
    org: Uuid,
    target: Option<Uuid>,
    page: WalletPage,
) -> Result<Value> {
    if let Some(cursor) = page.cursor {
        let exists: bool = db::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM native_wallet_accounts
              WHERE organization_id=$1 AND environment=$2 AND id=$3)",
        )
        .bind(org)
        .bind(environment)
        .bind(cursor)
        .fetch_one(&mut *conn)
        .await?;
        if !exists {
            return Err(missing());
        }
    }
    // Bound the account set before resolving wallet control and observations.
    let mut rows = db::query(r#"
        WITH page AS MATERIALIZED (
          SELECT w.id,w.enrollment_id,w.organization_id,w.network,w.address,w.created_at
          FROM native_wallet_accounts w
          WHERE w.organization_id=$1 AND w.environment=$2 AND ($3::uuid IS NULL OR w.id=$3)
            AND ($4::uuid IS NULL OR (w.created_at,w.id) > (
              SELECT c.created_at,c.id FROM native_wallet_accounts c
              WHERE c.organization_id=$1 AND c.environment=$2 AND c.id=$4
            ))
          ORDER BY w.created_at,w.id LIMIT $5
        )
        SELECT w.id,w.enrollment_id,w.network,w.address,e.customer_reference,e.state,
               e.authorization_method,e.browser_public_key,e.credential_id,
               (EXISTS(SELECT 1 FROM native_wallet_ownership_proofs p
                 JOIN native_wallet_ownership_requests r ON r.id=p.request_id AND r.organization_id=p.organization_id
                 WHERE p.organization_id=e.organization_id AND p.enrollment_id=e.id
                   AND r.registration_sha256=e.attestation_sha256 AND e.authorization_method='passkey')
               OR EXISTS(SELECT 1 FROM native_browser_wallet_ownership_proofs p
                 JOIN native_wallet_ownership_requests r ON r.id=p.request_id AND r.organization_id=p.organization_id
                 JOIN native_browser_wallet_registrations k ON k.organization_id=p.organization_id AND k.enrollment_id=p.enrollment_id
                 WHERE p.organization_id=e.organization_id AND p.enrollment_id=e.id
                   AND e.authorization_method='browser_key' AND e.browser_public_key=k.public_key
                   AND e.attestation_sha256=k.registration_sha256 AND r.registration_sha256=k.registration_sha256
                   AND r.public_key_sha256=k.public_key_sha256 AND p.public_key_sha256=k.public_key_sha256)) AS ownership_verified,
               o.document,to_char(o.observed_at AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS.MS"Z"') AS observed_at
        FROM page w JOIN native_wallet_enrollments e ON e.organization_id=w.organization_id AND e.id=w.enrollment_id
        LEFT JOIN LATERAL (SELECT document,observed_at FROM native_wallet_observations o
          WHERE o.organization_id=w.organization_id AND o.wallet_id=w.id ORDER BY observed_at DESC,id DESC LIMIT 1) o ON true
        ORDER BY w.created_at,w.id
        "#)
    .bind(org)
    .bind(environment)
    .bind(target)
    .bind(page.cursor)
    .bind(i64::from(page.limit) + 1)
    .fetch_all(conn)
    .await?;
    if target.is_some() && rows.is_empty() {
        return Err(missing());
    }
    let limit = usize::from(page.limit);
    let next_cursor = if rows.len() > limit {
        let cursor = rows[limit - 1].try_get::<Uuid, _>("id")?;
        rows.truncate(limit);
        Some(cursor)
    } else {
        None
    };
    let mut wallets = Vec::with_capacity(rows.len());
    for row in rows {
        let observation = row
            .try_get::<Option<String>, _>("document")?
            .map(|raw| serde_json::from_str::<Value>(&raw).map_err(|_| internal()))
            .transpose()?;
        wallets.push(json!({
            "id":row.try_get::<Uuid,_>("id")?,
            "enrollment_id":row.try_get::<Uuid,_>("enrollment_id")?,
            "customer_reference":row.try_get::<String,_>("customer_reference")?,
            "network":row.try_get::<String,_>("network")?,
            "address":row.try_get::<String,_>("address")?,
            "state":row.try_get::<String,_>("state")?,
            "credential_id":row.try_get::<String,_>("credential_id")?,
            "authorization_method":row.try_get::<String,_>("authorization_method")?,
            "browser_public_key":row.try_get::<Option<String>,_>("browser_public_key")?,
            "ownership_verified":row.try_get::<bool,_>("ownership_verified")?,
            "observation":observation,
            "observed_at":row.try_get::<Option<String>,_>("observed_at")?,
            "testnet":true,
            "ledger_credit_created":false
        }));
    }
    let mut result = json!({"wallets":wallets,"limit":page.limit,"environment":environment});
    if target.is_none() {
        result["next_cursor"] = json!(next_cursor);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_bounded_wallet_page_queries() {
        let cursor = Uuid::new_v4();
        let page = WalletPage::parse(&format!("cursor={cursor}&limit=1"))
            .unwrap_or_else(|_| panic!("valid page"));
        assert_eq!(page.limit, 1);
        assert_eq!(page.cursor, Some(cursor));
        for query in [
            "limit=0",
            "limit=201",
            "limit=2&limit=3",
            "limit=+2",
            "cursor=none",
            "cursor=00000000-0000-0000-0000-000000000000",
            "offset=199",
        ] {
            assert!(WalletPage::parse(query).is_err(), "{query}");
        }
    }
}
