//! Deterministic financial faults and bounded handler load. Never a service API.
use super::*;
use std::time::{Duration, Instant};
pub(super) struct Fixture<'a> {
    pub org: Uuid,
    pub user: Uuid,
    pub wallet: Uuid,
    pub collection: Uuid,

    pub headers: HeaderMap,
    pub cookie: &'a str,
    pub key: &'a test_passkeys::Passkey,
    pub recipient: &'a str,
    pub source: &'a str,
    pub destination: &'a str,
}
fn headers(f: &Fixture<'_>, label: &str) -> HeaderMap {
    let mut h = f.headers.clone();
    h.insert("idempotency-key", need(format!("rsg01_{label}").parse()));
    h
}
async fn call(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    method: Method,
    path: &str,
    body: Value,
) -> Result<Value> {
    Box::pin(native_financial::route(
        state,
        &method,
        &format!("/v1/organizations/{org}/native/{path}"),
        h,
        body,
        Uuid::new_v4(),
    ))
    .await
}
fn input(f: &Fixture<'_>, label: &str) -> Value {
    json!({"wallet_id":f.wallet,"asset":"TEST_USDT","merchant_reference":format!("rsg01_{label}"),"recipient":f.recipient,"amount_raw":"1","max_fee_raw":"5000","source_token_account":f.source,"destination_token_account":f.destination})
}
async fn parallel(
    state: &IdentityState,
    h: &HeaderMap,
    org: Uuid,
    method: Method,
    path: &str,
    body: Value,
    count: usize,
) -> Vec<(u16, u128, Option<Value>)> {
    let barrier = Arc::new(tokio::sync::Barrier::new(count + 1));
    let mut jobs = Vec::new();
    for _ in 0..count {
        let state = state.clone();
        let h = h.clone();
        let method = method.clone();
        let path = path.to_string();
        let body = body.clone();
        let barrier = barrier.clone();
        let context = CONTEXT.with(Clone::clone);
        jobs.push(tokio::spawn(CONTEXT.scope(context, async move {
            barrier.wait().await;
            let start = Instant::now();
            match call(&state, &h, org, method, &path, body).await {
                Ok(v) => (200, start.elapsed().as_micros(), Some(v)),
                Err(Error(code, _)) => (code.as_u16(), start.elapsed().as_micros(), None),
            }
        })));
    }
    barrier.wait().await;
    let mut results = Vec::new();
    for job in jobs {
        results.push(need(job.await));
    }
    results
}
async fn sign(state: &IdentityState, f: &Fixture<'_>, id: Uuid, counter: u32) -> Value {
    let request = need(
        call(
            state,
            &f.headers,
            f.org,
            Method::GET,
            &format!("payouts/{id}/signing-request"),
            json!({}),
        )
        .await,
    );
    let original = request["original_body"]
        .as_str()
        .unwrap_or_else(|| panic!("original signing request"));
    need(
        call(
            state,
            &f.headers,
            f.org,
            Method::POST,
            &format!("payouts/{id}/sign"),
            need(serde_json::to_value(
                f.key.assertion(original.as_bytes(), counter),
            )),
        )
        .await,
    )
}
fn percentile(values: &mut [u128], percent: usize) -> u128 {
    values.sort_unstable();
    if values.is_empty() {
        return 0;
    };
    values[((values.len() - 1) * percent) / 100]
}
async fn fingerprint(state: &IdentityState, org: Uuid) -> String {
    need(db::query_scalar("SELECT encode(sha256(convert_to(json_build_object('transfers',(SELECT json_agg(row_to_json(t) ORDER BY id) FROM native_transfers t WHERE organization_id=$1),'usage',(SELECT json_agg(row_to_json(t) ORDER BY id) FROM native_usage_events t WHERE organization_id=$1),'deposits',(SELECT json_agg(row_to_json(t) ORDER BY id) FROM native_deposits t WHERE organization_id=$1))::text,'UTF8')),'hex')").bind(org).fetch_one(&state.pool).await)
}
pub(super) async fn run(
    state: &IdentityState,
    server: &server::Server,
    folder: &std::path::Path,
    f: Fixture<'_>,
) {
    let mut cases: Vec<Value> = need(serde_json::from_slice(&need(std::fs::read(
        folder.join("rsg01-provider-faults.json"),
    ))));
    assert_eq!(cases.len(), 2);
    assert!(cases.iter().all(|c| c["status"] == "PASS"));
    cases.push(native_financial::reliability_tests::pool_safety(state, f.org, f.collection).await);
    let before_capacity = server.snapshot();
    let row_counts:(i64,i64)=need(db::query_as("SELECT (SELECT count(*) FROM native_transfers WHERE organization_id=$1),(SELECT count(*) FROM native_usage_events WHERE organization_id=$1)").bind(f.org).fetch_one(&state.pool).await);
    let mut occupied = Vec::new();
    for _ in 0..64 {
        occupied.push(need(crate::capacity::enter(
            Uuid::new_v4(),
            &Method::POST,
            "/payouts",
        )));
    }
    let rejection_start = Instant::now();
    assert!(matches!(
        call(
            state,
            &f.headers,
            f.org,
            Method::POST,
            "payouts",
            input(&f, "global_saturation")
        )
        .await,
        Err(Error(StatusCode::TOO_MANY_REQUESTS, _))
    ));
    let reject_us = rejection_start.elapsed().as_micros();
    assert!(
        call(state, &f.headers, f.org, Method::GET, "records", json!({}))
            .await
            .is_ok()
    );
    occupied.clear();
    for _ in 0..8 {
        occupied.push(need(crate::capacity::enter(
            f.org,
            &Method::POST,
            "/payouts",
        )));
    }
    assert!(matches!(
        call(
            state,
            &f.headers,
            f.org,
            Method::POST,
            "payouts",
            input(&f, "tenant_saturation")
        )
        .await,
        Err(Error(StatusCode::TOO_MANY_REQUESTS, _))
    ));
    assert!(
        call(state, &f.headers, f.org, Method::GET, "records", json!({}))
            .await
            .is_ok()
    );
    drop(occupied);
    assert_eq!(before_capacity, server.snapshot());
    assert_eq!(row_counts,need(db::query_as::<_,(i64,i64)>("SELECT (SELECT count(*) FROM native_transfers WHERE organization_id=$1),(SELECT count(*) FROM native_usage_events WHERE organization_id=$1)").bind(f.org).fetch_one(&state.pool).await));
    cases.push(json!({"case":"saturated_real_financial_admission_preserves_recovery_and_effects","status":"PASS","global_new_limit":64,"tenant_new_limit":8,"safe_rejections":2,"global_rejection_us":reject_us,"recovery_reads_succeeded":2,"extra_effects_transfers_or_usage":0}));
    let start = Instant::now();
    let h = headers(&f, "identical");
    let body = input(&f, "identical");
    let results = parallel(state, &h, f.org, Method::POST, "payouts", body.clone(), 50).await;
    let ids: std::collections::BTreeSet<_> = results
        .iter()
        .filter_map(|(_, _, v)| {
            v.as_ref()?
                .pointer("/transfers/0/id")?
                .as_str()
                .map(str::to_owned)
        })
        .collect();
    assert_eq!(ids.len(), 1, "concurrent original payout identity");
    assert!(
        results
            .iter()
            .all(|(s, _, _)| matches!(s, 200 | 403 | 409 | 429 | 503))
    );
    let id = need(Uuid::parse_str(
        ids.iter()
            .next()
            .unwrap_or_else(|| panic!("accepted payout")),
    ));
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_transfers WHERE organization_id=$1 AND merchant_reference='rsg01_identical'").bind(f.org).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    let mut changed = body.clone();
    changed["amount_raw"] = json!("2");
    assert!(matches!(
        call(state, &h, f.org, Method::POST, "payouts", changed).await,
        Err(Error(StatusCode::CONFLICT, _))
    ));
    // The first response is deliberately discarded; the original key reads the
    // same committed instruction rather than admitting a new payment.
    assert_eq!(
        need(call(state, &h, f.org, Method::POST, "payouts", body).await)["transfers"][0]["id"],
        id.to_string()
    );
    cases.push(json!({"status":"PASS","case":"50_identical_payouts_changed_key_intent_and_lost_reply","canonical_instructions":1,"elapsed_ms":start.elapsed().as_millis()}));
    assert_eq!(
        sign(state, &f, id, 1000).await["transfers"][0]["state"],
        "signed"
    );
    let before = server.snapshot();
    let dispatched = parallel(
        state,
        &h,
        f.org,
        Method::POST,
        &format!("payouts/{id}/dispatch"),
        json!({}),
        16,
    )
    .await;
    assert!(dispatched.iter().any(|(s, _, _)| *s == 200));
    let after = server.snapshot();
    assert_eq!(
        after["submission_calls"].as_u64().unwrap_or(0)
            - before["submission_calls"].as_u64().unwrap_or(0),
        1
    );
    assert_eq!(
        after["ledger_effects"].as_u64().unwrap_or(0)
            - before["ledger_effects"].as_u64().unwrap_or(0),
        1
    );
    let reconciled = parallel(
        state,
        &h,
        f.org,
        Method::POST,
        &format!("payouts/{id}/reconcile"),
        json!({}),
        16,
    )
    .await;
    assert!(reconciled.iter().any(|(_, _, v)| {
        v.as_ref()
            .is_some_and(|v| v["transfers"][0]["state"] == "finalized")
    }));
    let usage: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND source_id=$2",
        )
        .bind(f.org)
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(usage, 1);
    cases.push(json!({"status":"PASS","case":"16_dispatchers_and_16_reconcilers","provider_submissions":1,"economic_effects":1,"billable_effects":1}));

    // Cancel the caller after the provider has committed but before its reply.
    let h = headers(&f, "cancel_after_send");
    let created = need(
        call(
            state,
            &h,
            f.org,
            Method::POST,
            "payouts",
            input(&f, "cancel_after_send"),
        )
        .await,
    );
    let id = need(Uuid::parse_str(need(
        created["transfers"][0]["id"].as_str().ok_or("id"),
    )));
    sign(state, &f, id, 1001).await;
    server.rpc_fault("sendTransaction", "crash_after_submission");
    let started = Instant::now();
    let sends = server.snapshot()["submission_calls"].as_u64().unwrap_or(0);
    let path = format!("payouts/{id}/dispatch");
    let committed = async {
        loop {
            if server.snapshot()["submission_calls"].as_u64().unwrap_or(0) > sends {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::select! {
        _reply=call(state,&h,f.org,Method::POST,&path,json!({}))=>panic!("injected provider must retain its reply until cancellation"),
        result=tokio::time::timeout(Duration::from_secs(15),committed)=>need(result),
    }
    let (status,attempts):(String,i32)=need(db::query_as("SELECT state,dispatch_attempts FROM native_transfers WHERE organization_id=$1 AND id=$2").bind(f.org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(status, "dispatching");
    assert_eq!(attempts, 1);
    assert!(
        call(
            state,
            &h,
            f.org,
            Method::POST,
            &format!("payouts/{id}/dispatch"),
            json!({})
        )
        .await
        .is_err()
    );
    server.rpc_fault("getTransaction", "missing_history");
    assert!(
        call(
            state,
            &h,
            f.org,
            Method::POST,
            &format!("payouts/{id}/reconcile"),
            json!({})
        )
        .await
        .is_err()
    );
    let recovered = need(
        call(
            state,
            &h,
            f.org,
            Method::POST,
            &format!("payouts/{id}/reconcile"),
            json!({}),
        )
        .await,
    );
    assert_eq!(recovered["transfers"][0]["state"], "finalized");
    cases.push(json!({"status":"PASS","case":"cancel_after_provider_commit_and_missing_history","original_attempts":1,"original_finality_recovered":true,"elapsed_ms":started.elapsed().as_millis(),"process_kill_test":false}));

    for (method, mode) in [
        ("getGenesisHash", "wrong_network"),
        ("getBalance", "rate_limited"),
        ("getBalance", "unavailable"),
        ("getBalance", "malformed"),
        ("getTokenAccountsByOwner", "stale"),
        ("getBalance", "slow"),
    ] {
        let before = fingerprint(state, f.org).await;
        server.rpc_fault(method, mode);
        assert!(
            call(
                state,
                &headers(&f, mode),
                f.org,
                Method::POST,
                "payouts",
                input(&f, mode)
            )
            .await
            .is_err(),
            "provider fault {mode}"
        );
        assert_eq!(
            before,
            fingerprint(state, f.org).await,
            "provider failure cannot admit new financial work"
        );
        cases.push(json!({"status":"PASS","case":format!("rpc_{mode}"),"new_financial_effects":0}));
    }
    for mode in [
        "invalid_signature",
        "missing_coverage",
        "credits_exhausted",
        "review",
        "block",
        "foreign_tenant",
        "wrong_network",
        "timeout",
    ] {
        server.screening_mode(mode);
        let calls = server.snapshot()["screening_requests"].clone();
        let started = Instant::now();
        assert!(
            call(
                state,
                &headers(&f, &format!("screen_{mode}")),
                f.org,
                Method::POST,
                "payouts",
                input(&f, &format!("screen_{mode}"))
            )
            .await
            .is_err()
        );
        assert_eq!(
            need(
                server.snapshot()["screening_requests"]
                    .as_u64()
                    .ok_or("screen calls")
            ) - need(calls.as_u64().ok_or("screen calls")),
            1,
            "screening fault must be exercised, not bypassed by an admission failure"
        );
        if mode == "timeout" {
            assert!(started.elapsed().as_secs_f64() >= 2.5);
        }
        cases.push(
            json!({"status":"PASS","case":format!("screening_{mode}"),"clearance_invented":false}),
        );
    }
    server.screening_mode("clear");
    for mode in ["stale_credentials", "revoked", "outage"] {
        let before = fingerprint(state, f.org).await;
        server.custody_fault("*", mode);
        assert!(
            call(
                state,
                &headers(&f, &format!("custody_{mode}")),
                f.org,
                Method::POST,
                "payouts",
                input(&f, &format!("custody_{mode}"))
            )
            .await
            .is_err()
        );
        assert!(
            !server.custody_fault_pending(),
            "custody fault must actually reach its provider interface"
        );
        assert_eq!(before, fingerprint(state, f.org).await);
        cases.push(
            json!({"case":format!("custody_{mode}"),"status":"PASS","new_financial_effects":0}),
        );
    }
    // A later contradictory provider response cannot replace a retained block.
    let blocked_before: String = need(db::query_scalar("SELECT md5(jsonb_agg(to_jsonb(r) ORDER BY r.request_id)::text) FROM native_local_screen_results r").fetch_one(&state.pool).await);
    assert!(
        call(
            state,
            &headers(&f, "screen_block"),
            f.org,
            Method::POST,
            "payouts",
            input(&f, "screen_block")
        )
        .await
        .is_err()
    );
    let blocked_after: String = need(db::query_scalar("SELECT md5(jsonb_agg(to_jsonb(r) ORDER BY r.request_id)::text) FROM native_local_screen_results r").fetch_one(&state.pool).await);
    assert_eq!(blocked_before, blocked_after);
    cases.push(json!({"status":"PASS","case":"contradictory_clear_does_not_replace_original_screening_block","original_evidence_preserved":true}));
    // A revocation cannot become an API success, even with a cached live cookie.
    need(
        db::query(
            "UPDATE iam_memberships SET active=false WHERE organization_id=$1 AND user_id=$2",
        )
        .bind(f.org)
        .bind(f.user)
        .execute(&state.pool)
        .await,
    );
    assert!(
        call(
            state,
            &headers(&f, "revoked"),
            f.org,
            Method::POST,
            "payouts",
            input(&f, "revoked")
        )
        .await
        .is_err()
    );
    need(
        db::query("UPDATE iam_memberships SET active=true WHERE organization_id=$1 AND user_id=$2")
            .bind(f.org)
            .bind(f.user)
            .execute(&state.pool)
            .await,
    );
    // Hold the same organization row that canonical admission locks. The pending
    // payout must see the committed restriction, not its earlier provider check.
    let mut tx = need(state.pool.begin().await);
    need(
        db::query("UPDATE organizations SET status='suspended' WHERE id=$1")
            .bind(f.org)
            .execute(&mut *tx)
            .await,
    );
    let context = CONTEXT.with(Clone::clone);
    let s = state.clone();
    let org = f.org;
    let body = input(&f, "suspension_race");
    let h = headers(&f, "suspension_race");
    let request = tokio::spawn(CONTEXT.scope(context, async move {
        call(&s, &h, org, Method::POST, "payouts", body).await
    }));
    tokio::time::sleep(Duration::from_millis(100)).await;
    need(tx.commit().await);
    assert!(need(request.await).is_err());
    assert!(
        call(state, &f.headers, f.org, Method::GET, "records", json!({}))
            .await
            .is_ok()
    );
    need(
        db::query("UPDATE organizations SET status='active' WHERE id=$1")
            .bind(f.org)
            .execute(&state.pool)
            .await,
    );
    cases.push(json!({"status":"PASS","case":"revocation_and_suspension_win_before_new_admission","records_preserved":true,"staff_lifecycle_endpoint_tested":false}));

    let h = headers(&f, "sign_denied");
    let created = need(
        call(
            state,
            &h,
            f.org,
            Method::POST,
            "payouts",
            input(&f, "sign_denied"),
        )
        .await,
    );
    let id = need(Uuid::parse_str(need(
        created["transfers"][0]["id"].as_str().ok_or("id"),
    )));
    server.custody_denied(true);
    let request = need(
        call(
            state,
            &f.headers,
            f.org,
            Method::GET,
            &format!("payouts/{id}/signing-request"),
            json!({}),
        )
        .await,
    );
    let original = need(request["original_body"].as_str().ok_or("original"));
    let signed = call(
        state,
        &f.headers,
        f.org,
        Method::POST,
        &format!("payouts/{id}/sign"),
        need(serde_json::to_value(
            f.key.assertion(original.as_bytes(), 1002),
        )),
    )
    .await;
    server.custody_denied(false);
    assert!(
        signed.is_err()
            || signed
                .as_ref()
                .is_ok_and(|v| v["transfers"][0]["state"] != "signed")
    );
    let (status,attempts):(String,i32)=need(db::query_as("SELECT state,signing_attempts FROM native_transfers WHERE organization_id=$1 AND id=$2").bind(f.org).bind(id).fetch_one(&state.pool).await);
    assert_ne!(status, "signed");
    assert_eq!(attempts, 1);
    cases.push(json!({"status":"PASS","case":"provider_signing_denial_preserves_closed_attempt","state":status,"attempts":attempts,"operator_resolution_required_if_activity_missing":true}));

    let quota_org = Uuid::new_v4();
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'RSG01_RECOVERY_PRIORITY_ONLY')")
            .bind(quota_org)
            .execute(&state.pool)
            .await,
    );
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(quota_org)
        .bind(f.user)
        .execute(&state.pool)
        .await,
    );
    // Exercise one real database-clock quota bucket; never reset the limiter.
    let remaining: f64 = need(
        db::query_scalar(
            "SELECT (60-mod(extract(epoch FROM clock_timestamp()),60))::double precision",
        )
        .fetch_one(&state.pool)
        .await,
    );
    if remaining < 20.0 {
        tokio::time::sleep(Duration::from_secs_f64(remaining + 0.1)).await;
    }
    let quota_bucket: i64 = need(
        db::query_scalar("SELECT floor(extract(epoch FROM clock_timestamp())/60)::bigint")
            .fetch_one(&state.pool)
            .await,
    );
    for _ in 0..120 {
        assert!(matches!(
            call(
                state,
                &f.headers,
                quota_org,
                Method::POST,
                "payouts",
                json!({})
            )
            .await,
            Err(Error(StatusCode::BAD_REQUEST, _))
        ));
    }
    assert!(matches!(
        call(
            state,
            &f.headers,
            quota_org,
            Method::POST,
            "payouts",
            json!({})
        )
        .await,
        Err(Error(StatusCode::TOO_MANY_REQUESTS, _))
    ));
    assert_eq!(
        quota_bucket,
        need(
            db::query_scalar::<_, i64>(
                "SELECT floor(extract(epoch FROM clock_timestamp())/60)::bigint"
            )
            .fetch_one(&state.pool)
            .await
        ),
        "quota proof must occupy one measured bucket"
    );
    assert!(
        call(
            state,
            &f.headers,
            quota_org,
            Method::GET,
            "records",
            json!({})
        )
        .await
        .is_ok()
    );
    cases.push(json!({"status":"PASS","case":"exhausted_new_work_quota_preserves_recovery_reads","new_work_limit":120,"quota_reset_or_security_bypass":false}));

    cases.push(
        Box::pin(crate::staff::assert_restrictions(
            state, f.org, f.user, &f.headers,
        ))
        .await,
    );
    let before = fingerprint(state, f.org).await;
    let mut profiles = Vec::new();
    for (name, concurrency, total) in [
        ("A_startup", 10, 100),
        ("B_growth", 50, 500),
        ("C_stress_100", 100, 1000),
        ("C_stress_500", 500, 1000),
    ] {
        // Each profile uses a fresh QA tenant with the ordinary 120/minute
        // quota. Never reset quota rows or disable security to obtain throughput.
        let benchmark_org = Uuid::new_v4();
        need(
            db::query("INSERT INTO organizations(id,name) VALUES($1,'RSG01_LOCAL_CAPACITY_ONLY')")
                .bind(benchmark_org)
                .execute(&state.pool)
                .await,
        );
        need(
            db::query(
                "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
            )
            .bind(benchmark_org)
            .bind(f.user)
            .execute(&state.pool)
            .await,
        );
        let start = Instant::now();
        let mut all = Vec::new();
        let path = "collections";
        for _ in 0..total / concurrency {
            all.extend(
                parallel(
                    state,
                    &f.headers,
                    benchmark_org,
                    Method::GET,
                    path,
                    json!({}),
                    concurrency,
                )
                .await,
            );
        }
        let elapsed = start.elapsed().as_secs_f64();
        let accepted = all.iter().filter(|(s, _, _)| *s == 200).count();
        assert!(accepted > 0);
        assert!(all.iter().all(|(s, _, _)| matches!(s, 200 | 429)));
        let mut times: Vec<u128> = all
            .iter()
            .filter(|(s, _, _)| *s == 200)
            .map(|(_, n, _)| *n)
            .collect();
        let p50 = percentile(&mut times, 50);
        let p95 = percentile(&mut times, 95);
        let p99 = percentile(&mut times, 99);
        profiles.push(json!({"profile":name,"boundary":"in_process_native_handler_not_full_http","concurrency":concurrency,"requests":all.len(),"successful":accepted,"safely_rejected":all.len()-accepted,"unexpected_errors":0,"elapsed_seconds":elapsed,"attempts_per_second":all.len() as f64/elapsed,"successful_per_second":accepted as f64/elapsed,"success_p50_us":p50,"success_p95_us":p95,"success_p99_us":p99,"rate_limit_per_minute":120,"workload":"authorized_collection_list","pool_size":state.pool.size(),"pool_idle_after":state.pool.num_idle()}));
        need(std::fs::write(
            folder.join("rsg01-profiles-progress.json"),
            need(serde_json::to_vec_pretty(&profiles)),
        ));
    }
    assert_eq!(
        before,
        fingerprint(state, f.org).await,
        "overload cannot change financial truth"
    );
    let result = json!({"status":"PASS","scope":"ISOLATED_RSG01_FINANCIAL_FAULTS_AND_HANDLER_CAPACITY","process_id":std::process::id(),"cases":cases,"profiles":profiles,"provider":server.snapshot(),"financial_state_unchanged_by_read_overload":true,"real_provider_requests":0,"real_funds_moved":false,"production_certified":false,"cookie_disclosed":false});
    need(std::fs::write(
        folder.join("rsg01-financial.json"),
        need(serde_json::to_vec_pretty(&result)),
    ));
    // Keep the fixture cookie in memory only; never serialize it in evidence.
    assert!(!f.cookie.is_empty());
}
