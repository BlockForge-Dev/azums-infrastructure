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
    authorization_method: String,
    browser_public_key: Option<String>,
    network: String,
    address: String,
}

async fn claim(pool: &PgPool) -> Result<Option<Claim>> {
    let lease = Uuid::new_v4();
    let row = db::query("WITH due AS (SELECT p.wallet_id FROM native_wallet_polling p JOIN native_wallet_accounts w ON w.id=p.wallet_id AND w.organization_id=p.organization_id JOIN native_wallet_enrollments e ON e.id=w.enrollment_id AND e.organization_id=w.organization_id WHERE w.environment='staging' AND e.state='connected' AND p.next_poll_at<=clock_timestamp() AND (p.lease_until IS NULL OR p.lease_until<=clock_timestamp()) ORDER BY p.next_poll_at,p.wallet_id FOR UPDATE OF p SKIP LOCKED LIMIT 1), claimed AS (UPDATE native_wallet_polling p SET lease_id=$1,lease_until=clock_timestamp()+interval '90 seconds',last_attempt_at=clock_timestamp() FROM due WHERE p.wallet_id=due.wallet_id RETURNING p.organization_id,p.wallet_id) SELECT w.id,w.organization_id,w.enrollment_id,w.network,w.address,w.provider_account_id,e.credential_id,e.authorization_method,e.browser_public_key,e.provider_suborganization,e.provider_wallet,e.provider_customer_root FROM claimed p JOIN native_wallet_accounts w ON w.id=p.wallet_id AND w.organization_id=p.organization_id JOIN native_wallet_enrollments e ON e.id=w.enrollment_id AND e.organization_id=w.organization_id")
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
            authorization_method: r.try_get("authorization_method")?,
            browser_public_key: r.try_get("browser_public_key")?,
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
            | "one browser customer root identity required"
            | "browser customer root missing"
            | "browser customer-exclusive root quorum not verified"
            | "unexpected alternate browser customer authorization credential"
            | "one customer-held browser API key required"
            | "browser customer key differs from original enrollment"
            | "browser customer recovery override detected"
            | "one original browser customer wallet required"
            | "original browser customer wallet changed"
            | "both original browser customer accounts required"
            | "original browser customer network account missing"
            | "browser customer account binding mismatch"
            | "browser customer address missing"
            | "browser provider account ID missing"
            | "duplicate browser provider account identity"
            | "canonical compressed browser P256 key required"
    )
}

enum Observation {
    Balance(Value),
    Deferred,
    ControlChanged,
}

async fn read(state: &IdentityState, c: &Claim) -> Observation {
    if !authorization_binding_matches(c) {
        return Observation::ControlChanged;
    }
    let (Ok(rpc), Ok(custody)) = (
        super::native_wallets::alchemy(&state.config),
        super::native_wallets::provider(&state.config),
    ) else {
        return Observation::Deferred;
    };
    match super::native_wallets::inspect_customer(
        &custody,
        &c.authorization_method,
        c.child,
        &c.credential,
        Some(c.provider_wallet),
    )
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

fn authorization_binding_matches(c: &Claim) -> bool {
    match c.authorization_method.as_str() {
        "passkey" => c.browser_public_key.is_none(),
        "browser_key" => c.browser_public_key.as_deref().is_some_and(|public| {
            azums_providers::browser_key::validate_public_key(public)
                .is_ok_and(|compressed| compressed == c.credential)
        }),
        _ => false,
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
    let connected: bool = db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 AND state='connected' AND provider_suborganization=$3 AND provider_wallet=$4 AND credential_id=$5 AND authorization_method=$6 AND browser_public_key IS NOT DISTINCT FROM $7 FOR UPDATE)")
        .bind(c.org).bind(c.enrollment).bind(c.child).bind(c.provider_wallet).bind(&c.credential).bind(&c.authorization_method).bind(&c.browser_public_key).fetch_one(&mut *tx).await?;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PollLimits {
    concurrency: usize,
    attempts: usize,
    budget: std::time::Duration,
}

impl Default for PollLimits {
    fn default() -> Self {
        Self {
            concurrency: 1,
            attempts: 2,
            budget: std::time::Duration::from_secs(50),
        }
    }
}

impl PollLimits {
    fn parse(values: [Option<String>; 3]) -> Result<Self> {
        if values.iter().all(Option::is_none) {
            return Ok(Self::default());
        }
        // A scale profile is deliberate and complete. Partial, malformed or
        // excessive settings cannot silently increase provider request volume.
        let [concurrency, attempts, seconds] = values;
        let number = |value: Option<String>, max: usize| -> Result<usize> {
            let value = value.ok_or_else(internal)?;
            if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                return Err(internal());
            }
            let parsed = value.parse::<usize>().map_err(|_| internal())?;
            if parsed == 0 || parsed > max {
                return Err(internal());
            }
            Ok(parsed)
        };
        let concurrency = number(concurrency, 8)?;
        let attempts = number(attempts, 128)?;
        let seconds = number(seconds, 50)?;
        if concurrency > attempts {
            return Err(internal());
        }
        Ok(Self {
            concurrency,
            attempts,
            budget: std::time::Duration::from_secs(seconds as u64),
        })
    }

    fn configured() -> Result<Self> {
        let mut values = [None, None, None];
        for (i, key) in [
            "AZUMS_NATIVE_OBSERVER_CONCURRENCY",
            "AZUMS_NATIVE_OBSERVER_MAX_ATTEMPTS_PER_TICK",
            "AZUMS_NATIVE_OBSERVER_TIME_BUDGET_SECONDS",
        ]
        .into_iter()
        .enumerate()
        {
            values[i] = match std::env::var(key) {
                Ok(value) => Some(value),
                Err(std::env::VarError::NotPresent) => None,
                Err(_) => return Err(internal()),
            };
        }
        Self::parse(values)
    }
}

async fn poll_batch<F, Fut>(limits: PollLimits, work: F) -> Result<PollResult>
where
    F: Fn(tokio::time::Instant) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = Result<Option<bool>>> + Send + 'static,
{
    use std::sync::atomic::{AtomicUsize, Ordering};
    let available = Arc::new(AtomicUsize::new(limits.attempts));
    let work = Arc::new(work);
    let deadline = tokio::time::Instant::now() + limits.budget;
    let mut lanes = tokio::task::JoinSet::new();
    for _ in 0..limits.concurrency {
        let available = available.clone();
        let work = work.clone();
        lanes.spawn(async move {
            let mut result = PollResult::default();
            while tokio::time::Instant::now() < deadline
                && available
                    .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                    .is_ok()
            {
                let Some(observed) = work(deadline).await? else {
                    break;
                };
                result.attempted += 1;
                result.observed += usize::from(observed);
            }
            Ok::<_, Error>(result)
        });
    }
    let mut result = PollResult::default();
    let mut failed = None;
    // Drain already claimed work even if another lane fails. Aborting peers
    // would unnecessarily abandon their durable leases and delay recovery.
    while let Some(lane) = lanes.join_next().await {
        match lane {
            Ok(Ok(done)) => {
                result.attempted += done.attempted;
                result.observed += done.observed;
            }
            Ok(Err(error)) => failed = Some(error),
            Err(_) => failed = Some(internal()),
        }
    }
    match failed {
        Some(error) => Err(error),
        None => Ok(result),
    }
}

pub(super) async fn tick(state: &IdentityState) -> Result<PollResult> {
    let limits = PollLimits::configured()?;
    let state = state.clone();
    poll_batch(limits, move |deadline| {
        let state = state.clone();
        async move {
            // Claim just before reading, never pre-lease an entire page. The
            // original per-account lease, root/account checks, quarantine and
            // one-minute retry schedule remain authoritative.
            let c = tokio::time::timeout(std::time::Duration::from_secs(5), claim(&state.pool))
                .await
                .map_err(|_| internal())??;
            let Some(c) = c else { return Ok(None) };
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            let observation = if remaining.is_zero() {
                Observation::Deferred
            } else {
                tokio::time::timeout(
                    remaining.min(std::time::Duration::from_secs(25)),
                    read(&state, &c),
                )
                .await
                .unwrap_or(Observation::Deferred)
            };
            Ok(Some(finish(&state.pool, &c, observation).await?))
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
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
            authorization_method: "passkey".into(),
            browser_public_key: None,
            network: "base_sepolia".into(),
            address: "0xABCDEF".into(),
        }
    }

    #[test]
    fn scale_profile_is_explicit_complete_and_bounded() {
        assert_eq!(
            need(PollLimits::parse([None, None, None])),
            PollLimits::default()
        );
        let values = || [Some("8".into()), Some("128".into()), Some("25".into())];
        let limits = need(PollLimits::parse(values()));
        assert_eq!(limits.concurrency, 8);
        assert_eq!(limits.attempts, 128);
        for (index, invalid) in [
            (0, "9"),
            (1, "129"),
            (2, "51"),
            (0, "0"),
            (0, "-1"),
            (1, "1e2"),
            (2, " 25"),
        ] {
            let mut changed = values();
            changed[index] = Some(invalid.into());
            assert!(PollLimits::parse(changed).is_err());
        }
        for index in 0..3 {
            let mut changed = values();
            changed[index] = None;
            assert!(PollLimits::parse(changed).is_err());
        }
        assert!(
            PollLimits::parse([Some("8".into()), Some("2".into()), Some("25".into())]).is_err()
        );
    }

    #[tokio::test]
    async fn bounded_lanes_never_exceed_attempt_or_concurrency_limits() {
        let claimed = Arc::new(AtomicUsize::new(0));
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let (calls, count, maximum) = (claimed.clone(), active.clone(), peak.clone());
        let result = need(
            poll_batch(
                PollLimits {
                    concurrency: 8,
                    attempts: 128,
                    budget: std::time::Duration::from_secs(5),
                },
                move |_| {
                    let (calls, count, maximum) = (calls.clone(), count.clone(), maximum.clone());
                    async move {
                        calls.fetch_add(1, Ordering::SeqCst);
                        let current = count.fetch_add(1, Ordering::SeqCst) + 1;
                        maximum.fetch_max(current, Ordering::SeqCst);
                        tokio::task::yield_now().await;
                        count.fetch_sub(1, Ordering::SeqCst);
                        Ok(Some(true))
                    }
                },
            )
            .await,
        );
        assert_eq!(result.attempted, 128);
        assert_eq!(result.observed, 128);
        assert_eq!(claimed.load(Ordering::SeqCst), 128);
        assert_eq!(active.load(Ordering::SeqCst), 0);
        assert!(peak.load(Ordering::SeqCst) <= 8);
        assert!(peak.load(Ordering::SeqCst) > 1);
    }

    #[tokio::test]
    async fn scheduling_deadline_stops_new_claims_and_drains_inflight_completions() {
        let calls = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let (invoked, done) = (calls.clone(), completed.clone());
        let result = need(
            poll_batch(
                PollLimits {
                    concurrency: 4,
                    attempts: 128,
                    budget: std::time::Duration::from_millis(10),
                },
                move |_| {
                    let (invoked, done) = (invoked.clone(), done.clone());
                    async move {
                        invoked.fetch_add(1, Ordering::SeqCst);
                        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                        done.fetch_add(1, Ordering::SeqCst);
                        Ok(Some(false))
                    }
                },
            )
            .await,
        );
        assert!(calls.load(Ordering::SeqCst) <= 4);
        assert_eq!(
            completed.load(Ordering::SeqCst),
            calls.load(Ordering::SeqCst)
        );
        assert_eq!(result.attempted, calls.load(Ordering::SeqCst));
        assert_eq!(result.observed, 0);
    }

    #[tokio::test]
    async fn lane_failure_does_not_abort_a_claimed_peer() {
        let calls = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let (invoked, done) = (calls.clone(), completed.clone());
        let result = poll_batch(
            PollLimits {
                concurrency: 2,
                attempts: 2,
                budget: std::time::Duration::from_secs(5),
            },
            move |_| {
                let (invoked, done) = (invoked.clone(), done.clone());
                async move {
                    let index = invoked.fetch_add(1, Ordering::SeqCst);
                    if index == 0 {
                        tokio::task::yield_now().await;
                        Err(internal())
                    } else {
                        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                        done.fetch_add(1, Ordering::SeqCst);
                        Ok(Some(true))
                    }
                }
            },
        )
        .await;
        assert!(result.is_err());
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(completed.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn empty_queue_does_not_report_or_spin_through_unused_capacity() {
        let calls = Arc::new(AtomicUsize::new(0));
        let invoked = calls.clone();
        let result = need(
            poll_batch(
                PollLimits {
                    concurrency: 8,
                    attempts: 128,
                    budget: std::time::Duration::from_secs(5),
                },
                move |_| {
                    let invoked = invoked.clone();
                    async move {
                        invoked.fetch_add(1, Ordering::SeqCst);
                        Ok(None)
                    }
                },
            )
            .await,
        );
        assert_eq!(calls.load(Ordering::SeqCst), 8);
        assert_eq!(result.attempted, 0);
        assert_eq!(result.observed, 0);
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

    #[test]
    fn browser_observation_requires_original_valid_key_and_method() {
        let mut c = sample();
        c.authorization_method = "browser_key".into();
        c.browser_public_key = Some("046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5".into());
        c.credential = need(azums_providers::browser_key::validate_public_key(
            c.browser_public_key.as_deref().unwrap_or_default(),
        ));
        assert!(authorization_binding_matches(&c));
        c.credential.push('0');
        assert!(!authorization_binding_matches(&c));
        c.authorization_method = "passkey".into();
        assert!(!authorization_binding_matches(&c));
        c.browser_public_key = None;
        assert!(authorization_binding_matches(&c));
        c.authorization_method = "unknown".into();
        assert!(!authorization_binding_matches(&c));
        assert!(control_changed(
            "one customer-held browser API key required"
        ));
        assert!(control_changed(
            "browser customer-exclusive root quorum not verified"
        ));
        assert!(control_changed(
            "browser customer recovery override detected"
        ));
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

    #[tokio::test]
    #[ignore = "requires a new disposable azums_native_observer_scale_qa PostgreSQL"]
    async fn bounded_scale_batches_drain_both_networks_without_duplicate_evidence() {
        let url = need(std::env::var("AZUMS_TEST_DATABASE_URL"));
        let pool = need(
            db::postgres::PgPoolOptions::new()
                .max_connections(12)
                .connect(&url)
                .await,
        );
        let name: String = need(
            db::query_scalar("SELECT current_database()")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(name, "azums_native_observer_scale_qa");
        need(azums_platform::migrator().run(&pool).await);
        let users: i64 = need(
            db::query_scalar("SELECT count(*) FROM iam_users")
                .fetch_one(&pool)
                .await,
        );
        assert_eq!(users, 0, "scale fixtures require a fresh isolated database");
        let owner = Uuid::new_v4();
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash) VALUES($1,'observer-scale@example.test','Isolated observer scale','not-a-login-hash')").bind(owner).execute(&pool).await);
        for wallets in [100_i32, 500, 1000] {
            let org = Uuid::new_v4();
            need(db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated observer scale tenant')").bind(org).execute(&pool).await);
            // Storage fixtures only. These public IDs/addresses are never
            // supplied to a provider or represented as genuine owned wallets.
            need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,credential_id,attestation_sha256,attestation_cipher,provider_suborganization,provider_wallet,provider_customer_root) SELECT gen_random_uuid(),$1,$2,'staging','observer-scale-'||n,encode(sha256(convert_to('isolated-'||$1::text||'-'||n,'UTF8')),'hex'),encode(sha256(convert_to('isolated-'||$1::text||'-'||n,'UTF8')),'hex'),'isolated','https://observer-scale.example.test','connected','isolated-'||$1::text||'-'||n,repeat('a',64),decode('01','hex'),gen_random_uuid(),gen_random_uuid(),gen_random_uuid() FROM generate_series(1,$3::integer)n")
                .bind(org).bind(owner).bind(wallets).execute(&pool).await);
            need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) SELECT gen_random_uuid(),e.organization_id,e.id,'staging',n.network,gen_random_uuid(),'isolated-'||n.network||'-'||e.id FROM native_wallet_enrollments e CROSS JOIN (VALUES('solana_devnet'),('base_sepolia'))n(network) WHERE e.organization_id=$1")
                .bind(org).execute(&pool).await);
            let expected = wallets as usize * 2;
            let started = std::time::Instant::now();
            let mut attempted = 0;
            let mut observed = 0;
            let mut batches = 0;
            loop {
                let database = pool.clone();
                let result = need(poll_batch(PollLimits {
                    concurrency: 8,
                    attempts: 128,
                    budget: std::time::Duration::from_secs(25),
                }, move |_| {
                    let database = database.clone();
                    async move {
                        let Some(c) = claim(&database).await? else { return Ok(None) };
                        // Injected read-only completion uses the production
                        // durable lease/finalization path. No RPC/signing occurs.
                        let success = finish(&database, &c, Observation::Balance(json!({"isolated_scale_fixture":true,"network":c.network,"address":c.address,"ledger_credit_created":false}))).await?;
                        Ok(Some(success))
                    }
                }).await);
                assert!(result.attempted <= 128);
                attempted += result.attempted;
                observed += result.observed;
                batches += 1;
                if attempted == expected {
                    break;
                }
                assert!(
                    result.attempted > 0,
                    "no accepted scheduled account may disappear"
                );
                assert!(attempted < expected, "a cohort account was polled twice");
                assert!(batches <= expected, "bounded queue drain required");
            }
            assert_eq!(observed, expected);
            let outcomes: Vec<(String, i64)> = need(db::query_as("SELECT w.network,count(*) FROM native_wallet_accounts w JOIN native_wallet_observations o ON o.organization_id=w.organization_id AND o.wallet_id=w.id WHERE w.organization_id=$1 GROUP BY w.network ORDER BY w.network")
                .bind(org).fetch_all(&pool).await);
            assert_eq!(
                outcomes,
                vec![
                    ("base_sepolia".into(), i64::from(wallets)),
                    ("solana_devnet".into(), i64::from(wallets))
                ]
            );
            let duplicates: i64 = need(db::query_scalar("SELECT count(*) FROM (SELECT wallet_id FROM native_wallet_observations WHERE organization_id=$1 GROUP BY wallet_id HAVING count(*)<>1)d").bind(org).fetch_one(&pool).await);
            assert_eq!(duplicates, 0);
            let due: i64 = need(db::query_scalar("SELECT count(*) FROM native_wallet_polling WHERE organization_id=$1 AND (lease_id IS NOT NULL OR next_poll_at<=clock_timestamp())").bind(org).fetch_one(&pool).await);
            assert_eq!(
                due, 0,
                "all accepted accounts are finalized and rescheduled"
            );
            println!(
                "{}",
                json!({"scope":"ISOLATED_POSTGRES_OBSERVER_QUEUE_ONLY","wallets":wallets,"network_accounts":expected,"attempted":attempted,"observed":observed,"batches":batches,"seconds":started.elapsed().as_secs_f64(),"concurrency":8,"attempt_limit_per_tick":128,"due_backlog":due,"duplicate_observations":duplicates,"provider_requests":0,"provider_latency_modeled":false,"production_freshness_certified":false})
            );
            // Keep completed cohorts out of subsequent cohorts' local timing.
            need(db::query("UPDATE native_wallet_polling SET next_poll_at=clock_timestamp()+interval '1 year' WHERE organization_id=$1").bind(org).execute(&pool).await);
        }
    }
}
