//! Durable, fenced scheduling for provider reads. No provisioning or signing.
use super::*;
use azums_providers::Network;

struct Claim {
    org: Uuid,
    wallet: Uuid,
    enrollment: Uuid,
    lease: Uuid,
    child: Uuid,
    provider_wallet: Uuid,
    provider_account: Uuid,
    customer_root: Uuid,
    credential: String,
    network: String,
    address: String,
}

async fn claim(pool: &PgPool) -> Result<Option<Claim>> {
    let lease = Uuid::new_v4();
    let row = db::query("WITH due AS (SELECT p.wallet_id FROM native_wallet_polling p JOIN native_wallet_accounts w ON w.id=p.wallet_id AND w.organization_id=p.organization_id JOIN native_wallet_enrollments e ON e.id=w.enrollment_id AND e.organization_id=w.organization_id WHERE w.environment='staging' AND e.state='connected' AND p.next_poll_at<=clock_timestamp() AND (p.lease_until IS NULL OR p.lease_until<=clock_timestamp()) ORDER BY p.next_poll_at,p.wallet_id FOR UPDATE OF p SKIP LOCKED LIMIT 1), claimed AS (UPDATE native_wallet_polling p SET lease_id=$1,lease_until=clock_timestamp()+interval '90 seconds',last_attempt_at=clock_timestamp() FROM due WHERE p.wallet_id=due.wallet_id RETURNING p.organization_id,p.wallet_id) SELECT w.id,w.organization_id,w.enrollment_id,w.network,w.address,w.provider_account_id,e.credential_id,e.provider_suborganization,e.provider_wallet,e.provider_customer_root FROM claimed p JOIN native_wallet_accounts w ON w.id=p.wallet_id AND w.organization_id=p.organization_id JOIN native_wallet_enrollments e ON e.id=w.enrollment_id AND e.organization_id=w.organization_id")
        .bind(lease).fetch_optional(pool).await?;
    row.map(|r| {
        Ok(Claim {
            org: r.try_get("organization_id")?,
            wallet: r.try_get("id")?,
            enrollment: r.try_get("enrollment_id")?,
            lease,
            child: r.try_get("provider_suborganization")?,
            provider_wallet: r.try_get("provider_wallet")?,
            provider_account: r.try_get("provider_account_id")?,
            customer_root: r.try_get("provider_customer_root")?,
            credential: r.try_get("credential_id")?,
            network: r.try_get("network")?,
            address: r.try_get("address")?,
        })
    })
    .transpose()
}

pub(super) fn control_changed(reason: &str) -> bool {
    matches!(
        reason,
        "one customer root identity required"
            | "customer root missing"
            | "customer-exclusive root quorum not verified"
            | "unexpected alternate customer authorization credential"
            | "one customer-owned passkey required"
            | "customer passkey differs from original enrollment"
            | "customer recovery override detected"
            | "one original customer wallet required"
            | "original customer wallet changed"
            | "both original customer accounts required"
            | "original network account missing"
            | "customer account binding mismatch"
    )
}

enum Observation {
    Balance(Value),
    Deferred,
    ControlChanged,
}

async fn read(state: &IdentityState, c: &Claim) -> Observation {
    let (Ok(rpc), Ok(custody)) = (
        super::native_wallets::alchemy(&state.config),
        super::native_wallets::provider(&state.config),
    ) else {
        return Observation::Deferred;
    };
    match custody
        .inspect_passkey_customer(c.child, &c.credential, Some(c.provider_wallet))
        .await
    {
        Ok(value) if !binding_matches(c, &value) => return Observation::ControlChanged,
        Ok(_) => {}
        Err(reason) => {
            return if control_changed(reason) {
                Observation::ControlChanged
            } else {
                Observation::Deferred
            };
        }
    }
    let Ok(network) = serde_json::from_value::<Network>(json!(c.network)) else {
        return Observation::Deferred;
    };
    match rpc.wallet_balances(network, &c.address).await {
        Ok(value) => Observation::Balance(value),
        Err(_) => Observation::Deferred,
    }
}

fn binding_matches(c: &Claim, value: &Value) -> bool {
    value["customer_root"] == c.customer_root.to_string()
        && value["accounts"].as_array().is_some_and(|accounts| {
            accounts.iter().any(|a| {
                a["network"] == c.network
                    && a["provider_account_id"] == c.provider_account.to_string()
                    && a["address"].as_str().is_some_and(|address| {
                        if c.network == "base_sepolia" {
                            address.eq_ignore_ascii_case(&c.address)
                        } else {
                            address == c.address
                        }
                    })
            })
        })
}

async fn finish(pool: &PgPool, c: &Claim, result: Observation) -> Result<bool> {
    let mut tx = pool.begin().await?;
    db::query("SET LOCAL lock_timeout='5s'")
        .execute(&mut *tx)
        .await?;
    db::query("SET LOCAL statement_timeout='10s'")
        .execute(&mut *tx)
        .await?;
    let held: bool = db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_polling WHERE wallet_id=$1 AND organization_id=$2 AND lease_id=$3 AND lease_until>clock_timestamp() FOR UPDATE)")
        .bind(c.wallet).bind(c.org).bind(c.lease).fetch_one(&mut *tx).await?;
    if !held {
        return Ok(false);
    }
    let connected: bool = db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 AND state='connected' AND provider_suborganization=$3 AND provider_wallet=$4 AND credential_id=$5 FOR UPDATE)")
        .bind(c.org).bind(c.enrollment).bind(c.child).bind(c.provider_wallet).bind(&c.credential).fetch_one(&mut *tx).await?;
    let (code, success) = if !connected {
        ("binding_changed", false)
    } else {
        match result {
            Observation::Balance(value) => {
                let doc = serde_json::to_string(&value).map_err(|_| internal())?;
                let inserted = db::query("INSERT INTO native_wallet_observations(id,organization_id,wallet_id,document,document_sha256,observed_at) SELECT $1,$2,$3,$4,$5,clock_timestamp() WHERE EXISTS(SELECT 1 FROM native_wallet_polling WHERE wallet_id=$3 AND organization_id=$2 AND lease_id=$6 AND lease_until>clock_timestamp())")
                    .bind(Uuid::new_v4()).bind(c.org).bind(c.wallet).bind(&doc).bind(crypto::hash(&doc)).bind(c.lease).execute(&mut *tx).await?.rows_affected();
                if inserted == 1 {
                    ("observed", true)
                } else {
                    ("provider_deferred", false)
                }
            }
            Observation::ControlChanged => {
                db::query("UPDATE native_wallet_enrollments SET state='quarantined',last_code='customer_control_changed',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='connected'")
                    .bind(c.org).bind(c.enrollment).execute(&mut *tx).await?;
                ("control_changed", false)
            }
            Observation::Deferred => ("provider_deferred", false),
        }
    };
    db::query("UPDATE native_wallet_polling SET lease_id=NULL,lease_until=NULL,next_poll_at=clock_timestamp()+interval '1 minute',last_result=$4,consecutive_failures=CASE WHEN $5 THEN 0 ELSE LEAST(consecutive_failures,2147483646)+1 END WHERE wallet_id=$1 AND organization_id=$2 AND lease_id=$3")
        .bind(c.wallet).bind(c.org).bind(c.lease).bind(code).bind(success).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(success)
}

#[derive(Default)]
pub(super) struct PollResult {
    pub attempted: usize,
    pub observed: usize,
}

pub(super) async fn tick(state: &IdentityState) -> Result<PollResult> {
    let mut result = PollResult::default();
    // Claim separately so the second account's lease does not expire while the
    // first is being read. A failed wallet waits a minute rather than starving peers.
    for _ in 0..2 {
        let Some(c) = claim(&state.pool).await? else {
            break;
        };
        result.attempted += 1;
        let observation = tokio::time::timeout(std::time::Duration::from_secs(25), read(state, &c))
            .await
            .unwrap_or(Observation::Deferred);
        result.observed += usize::from(finish(&state.pool, &c, observation).await?);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn need<T, E>(value: std::result::Result<T, E>) -> T {
        value.unwrap_or_else(|_| panic!("isolated native observer regression"))
    }
    fn sample() -> Claim {
        Claim {
            org: Uuid::new_v4(),
            wallet: Uuid::new_v4(),
            enrollment: Uuid::new_v4(),
            lease: Uuid::new_v4(),
            child: Uuid::new_v4(),
            provider_wallet: Uuid::new_v4(),
            provider_account: Uuid::new_v4(),
            customer_root: Uuid::new_v4(),
            credential: "isolated-public-credential".into(),
            network: "base_sepolia".into(),
            address: "0xABCDEF".into(),
        }
    }
    #[test]
    fn observations_require_original_customer_and_network_account() {
        let c = sample();
        let value = json!({"customer_root":c.customer_root,"accounts":[{"network":c.network,"provider_account_id":c.provider_account,"address":"0xabcdef"}]});
        assert!(binding_matches(&c, &value));
        for field in ["network", "provider_account_id", "address"] {
            let mut changed = value.clone();
            changed["accounts"][0][field] = json!("changed");
            assert!(!binding_matches(&c, &changed));
        }
        let mut changed = value;
        changed["customer_root"] = json!(Uuid::new_v4());
        assert!(!binding_matches(&c, &changed));
        assert!(control_changed("one customer-owned passkey required"));
        assert!(!control_changed("Turnkey request unavailable"));
    }

    #[tokio::test]
    #[ignore = "requires a new disposable azums_native_observer_qa PostgreSQL"]
    async fn durable_polling_isolates_failures_and_fences_expired_workers() {
        let url = need(std::env::var("AZUMS_TEST_DATABASE_URL"));
        let pool = need(
            db::postgres::PgPoolOptions::new()
                .max_connections(5)
                .connect(&url)
                .await,
        );
        let name: String = need(
            db::query_scalar("SELECT current_database()")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(name, "azums_native_observer_qa");
        need(azums_platform::migrator().run(&pool).await);
        let rows: i64 = need(
            db::query_scalar("SELECT count(*) FROM iam_users")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(rows, 0, "only a fresh isolated database is accepted");
        let owner = Uuid::new_v4();
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash) VALUES($1,'observer@example.test','Isolated observer','not-a-login-hash')").bind(owner).execute(&pool).await);
        // Protocol/storage fixtures only: these are not real provider wallets.
        for _ in 0..3 {
            let c = sample();
            need(
                db::query(
                    "INSERT INTO organizations(id,name) VALUES($1,'Isolated observer tenant')",
                )
                .bind(c.org)
                .execute(&pool)
                .await,
            );
            let unique = c.enrollment.to_string();
            need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,credential_id,attestation_sha256,attestation_cipher,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging',$4,$5,$5,'isolated','https://observer.example.test','connected',$4,$5,$6,$7,$8,$9)")
                .bind(c.enrollment).bind(c.org).bind(owner).bind(&unique).bind(crypto::hash(&unique)).bind(vec![1_u8]).bind(c.child).bind(c.provider_wallet).bind(c.customer_root).execute(&pool).await);
            need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,$5)")
                .bind(c.wallet).bind(c.org).bind(c.enrollment).bind(c.provider_account).bind(c.wallet.to_string()).execute(&pool).await);
        }
        let (a, b) = tokio::join!(claim(&pool), claim(&pool));
        let a = need(a).unwrap_or_else(|| panic!("first claimed"));
        let b = need(b).unwrap_or_else(|| panic!("second claimed"));
        assert_ne!(
            a.wallet, b.wallet,
            "concurrent workers claim different accounts"
        );
        assert!(!need(finish(&pool, &a, Observation::Deferred).await));
        let c = need(claim(&pool).await).unwrap_or_else(|| panic!("third claimed"));
        assert_ne!(c.wallet, a.wallet, "failed account cannot starve its peers");
        assert_ne!(c.wallet, b.wallet);
        assert!(
            need(claim(&pool).await).is_none(),
            "live leases and backoff are respected"
        );
        need(db::query("UPDATE native_wallet_polling SET lease_until=clock_timestamp()-interval '1 second' WHERE wallet_id=$1").bind(b.wallet).execute(&pool).await);
        let replacement =
            need(claim(&pool).await).unwrap_or_else(|| panic!("expired lease reclaimed"));
        assert_eq!(replacement.wallet, b.wallet);
        assert_ne!(replacement.lease, b.lease);
        assert!(
            !need(finish(&pool, &b, Observation::Balance(json!({"isolated":true}))).await),
            "expired worker cannot append balance evidence"
        );
        assert!(need(
            finish(
                &pool,
                &replacement,
                Observation::Balance(json!({"isolated":true}))
            )
            .await
        ));
        assert!(
            !need(
                finish(
                    &pool,
                    &replacement,
                    Observation::Balance(json!({"duplicate":true}))
                )
                .await
            ),
            "completion replay cannot duplicate evidence"
        );
        assert!(!need(finish(&pool, &c, Observation::ControlChanged).await));
        let state: String = need(
            db::query_scalar("SELECT state FROM native_wallet_enrollments WHERE id=$1")
                .bind(c.enrollment)
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(state, "quarantined");
        need(
            db::query(
                "UPDATE native_wallet_polling SET next_poll_at='-infinity' WHERE wallet_id=$1",
            )
            .bind(c.wallet)
            .execute(&pool)
            .await,
        );
        assert!(
            need(claim(&pool).await).is_none(),
            "quarantined wallets are excluded"
        );
        let count: i64 = need(
            db::query_scalar("SELECT count(*) FROM native_wallet_observations")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(
            count, 1,
            "only the winning current lease stores an observation"
        );
        let failures: i32 = need(
            db::query_scalar(
                "SELECT consecutive_failures FROM native_wallet_polling WHERE wallet_id=$1",
            )
            .bind(a.wallet)
            .fetch_one(&pool)
            .await,
        );
        assert_eq!(failures, 1);
        assert!(
            db::query("UPDATE native_wallet_polling SET organization_id=$2 WHERE wallet_id=$1")
                .bind(a.wallet)
                .bind(b.org)
                .execute(&pool)
                .await
                .is_err(),
            "poll metadata cannot cross tenants"
        );
    }
}
