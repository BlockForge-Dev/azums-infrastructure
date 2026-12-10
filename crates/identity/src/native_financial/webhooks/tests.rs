use super::*;
#[test]
fn webhook_retry_jitter_is_bounded_stable_and_spreads_deliveries() {
    for attempt in 1..=8 {
        let base = 5 * 2i64.pow(attempt as u32);
        let mut delays = std::collections::BTreeSet::new();
        for i in 1..=128 {
            let id = Uuid::from_u128(i);
            let delay = retry_delay(id, attempt);
            assert_eq!(delay, retry_delay(id, attempt));
            assert!((base..=base + base / 4).contains(&delay));
            delays.insert(delay);
        }
        assert!(
            delays.len() > 1,
            "one retry instant must not synchronize every delivery"
        );
    }
}

pub(crate) async fn assert_backlog(state: &IdentityState) -> Value {
    fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
        r.unwrap_or_else(|e| panic!("local webhook backlog: {e:?}"))
    }
    async fn money(state: &IdentityState) -> Vec<String> {
        let mut hashes = Vec::new();
        for table in [
            "native_transfers",
            "native_deposits",
            "native_usage_events",
            "commercial_payment_entries",
            "commercial_access_grants",
        ] {
            hashes.push(need(db::query_scalar::<_,String>(&format!("SELECT md5(coalesce(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,'[]')) FROM {table} t")).fetch_one(&state.pool).await));
        }
        hashes
    }
    let database: String = need(
        db::query_scalar("SELECT current_database()")
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(database, "azums_commercial_qa");
    need(
        db::query("CREATE SCHEMA IF NOT EXISTS rsg_receiver")
            .execute(&state.pool)
            .await,
    );
    need(db::query("CREATE TABLE IF NOT EXISTS rsg_receiver.events(organization_id uuid,endpoint_id uuid,event_id uuid,body_sha256 text NOT NULL,PRIMARY KEY(organization_id,endpoint_id,event_id))").execute(&state.pool).await);
    need(db::query("CREATE TABLE IF NOT EXISTS rsg_receiver.applied(organization_id uuid,event_id uuid,body_sha256 text NOT NULL,PRIMARY KEY(organization_id,event_id))").execute(&state.pool).await);
    need(db::query("CREATE TABLE IF NOT EXISTS rsg_receiver.effects(organization_id uuid PRIMARY KEY,count bigint NOT NULL,highest_sequence bigint NOT NULL DEFAULT -1,out_of_order bigint NOT NULL DEFAULT 0)").execute(&state.pool).await);
    let mut profiles = Vec::new();
    for (label, events, endpoints, workers) in [
        ("A_queue", 20usize, 1usize, 1usize),
        ("B_queue", 100, 3, 4),
        ("C_queue", 500, 5, 8),
    ] {
        let org = Uuid::new_v4();
        let user = Uuid::new_v4();
        need(
            db::query("INSERT INTO organizations(id,name) VALUES($1,'ISOLATED SIGNED BACKLOG QA')")
                .bind(org)
                .execute(&state.pool)
                .await,
        );
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified) VALUES($1,$2,'Webhook QA','unusable-local-receiver-hash',true)").bind(user).bind(format!("queue-{user}@example.test")).execute(&state.pool).await);
        need(
            db::query("INSERT INTO rsg_receiver.effects(organization_id,count) VALUES($1,0)")
                .bind(org)
                .execute(&state.pool)
                .await,
        );
        let mut secrets = std::collections::BTreeMap::new();
        for i in 0..endpoints {
            let value = need(
                create(
                    state,
                    org,
                    user,
                    json!({"url":format!("https://merchant.example/events/{i}")}),
                    Uuid::new_v4(),
                )
                .await,
            );
            secrets.insert(
                need(Uuid::parse_str(need(
                    value["id"].as_str().ok_or("required local test field"),
                ))),
                need(value["secret"].as_str().ok_or("required local test field")).to_string(),
            );
        }
        let before = money(state).await;
        let start = std::time::Instant::now();
        let mut tx = need(state.pool.begin().await);
        for n in 0..events {
            need(
                event(
                    &mut tx,
                    org,
                    "collection",
                    Uuid::new_v4(),
                    "rsg.synthetic_delivery",
                    json!({"sequence":n,"scope":"isolated_notification_not_settlement"}),
                )
                .await,
            );
        }
        need(tx.commit().await);
        let depth:i64=need(db::query_scalar("SELECT count(*) FROM native_webhook_deliveries WHERE organization_id=$1 AND state='pending'").bind(org).fetch_one(&state.pool).await);
        assert_eq!(depth, (events * endpoints) as i64);
        let loss:Vec<Uuid>=need(db::query_scalar("SELECT id FROM native_webhook_deliveries WHERE organization_id=$1 ORDER BY id LIMIT 100").bind(org).fetch_all(&state.pool).await);
        let loss = Arc::new(loss);
        let secrets = Arc::new(secrets);
        let mut jobs = Vec::new();
        for _ in 0..workers {
            let state = state.clone();
            let loss = loss.clone();
            let secrets = secrets.clone();
            jobs.push(tokio::spawn(async move {
                let mut latency=Vec::new();let deadline=std::time::Instant::now();
                loop {
                    assert!(deadline.elapsed()<std::time::Duration::from_secs(240),"backlog drain deadline");
                    let began=std::time::Instant::now();let Some(c)=need(claim(&state).await) else {
                        let remain:i64=need(db::query_scalar("SELECT count(*) FROM native_webhook_deliveries WHERE organization_id=$1 AND state IN ('pending','in_flight')").bind(org).fetch_one(&state.pool).await);
                        if remain==0{break;}tokio::time::sleep(std::time::Duration::from_millis(100)).await;continue;
                    };
                    assert_eq!(c.org,org,"test claims must stay inside the isolated queue scenario");assert_eq!(crypto::hash(&c.body),c.sha);
                    let secret=need(String::from_utf8(need(crypto::unseal(&state.config.identity_key,&format!("native-webhook:{}:{}",c.org,c.endpoint),&c.cipher))));
                    let timestamp=now();let signature=need(super::super::super::webhooks::sign(&secret,&c.event.to_string(),timestamp,c.body.as_bytes()));
                    need(super::super::super::webhooks::verify(&secrets[&c.endpoint],&c.event.to_string(),&timestamp.to_string(),c.body.as_bytes(),&signature,timestamp));
                    let mut rx=need(state.pool.begin().await);
                    need(db::query("INSERT INTO rsg_receiver.events VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING").bind(org).bind(c.endpoint).bind(c.event).bind(&c.sha).execute(&mut *rx).await);
                    let inserted=need(db::query("INSERT INTO rsg_receiver.applied VALUES($1,$2,$3) ON CONFLICT DO NOTHING").bind(org).bind(c.event).bind(&c.sha).execute(&mut *rx).await).rows_affected();
                    let document:Value=need(serde_json::from_str(&c.body));
                    let sequence=need(document.pointer("/data/sequence").and_then(Value::as_i64).ok_or("receiver sequence"));
                    need(db::query("UPDATE rsg_receiver.effects SET count=count+$2,highest_sequence=greatest(highest_sequence,$3),out_of_order=out_of_order+CASE WHEN highest_sequence>$3 THEN 1 ELSE 0 END WHERE organization_id=$1")
                        .bind(org).bind(if inserted==1{1i64}else{0}).bind(sequence).execute(&mut *rx).await);
                    need(rx.commit().await);
                    // Receiver commits before a deliberately lost first acknowledgement.
                    let code=if c.attempt==1&&loss.contains(&c.delivery){None}else{Some(204)};
                    need(finish(&state,&c,code).await);latency.push(began.elapsed().as_micros() as u64);
                }latency
            }));
        }
        let mut times = Vec::new();
        for job in jobs {
            times.extend(need(job.await));
        }
        times.sort_unstable();
        let effects: i64 = need(
            db::query_scalar("SELECT count FROM rsg_receiver.effects WHERE organization_id=$1")
                .bind(org)
                .fetch_one(&state.pool)
                .await,
        );
        assert_eq!(
            effects, events as i64,
            "one downstream effect per logical event across all endpoints and retries"
        );
        let received: i64 = need(
            db::query_scalar("SELECT count(*) FROM rsg_receiver.events WHERE organization_id=$1")
                .bind(org)
                .fetch_one(&state.pool)
                .await,
        );
        assert_eq!(received, depth);
        let (highest,out_of_order):(i64,i64)=need(db::query_as("SELECT highest_sequence,out_of_order FROM rsg_receiver.effects WHERE organization_id=$1").bind(org).fetch_one(&state.pool).await);
        assert_eq!(highest, events as i64 - 1);
        assert!(
            out_of_order > 0,
            "late retries must exercise out-of-order handling without regressing receiver state"
        );
        let (done,attempts):(i64,i64)=need(db::query_as("SELECT count(*) FILTER(WHERE state='delivered'),sum(attempts)::bigint FROM native_webhook_deliveries WHERE organization_id=$1").bind(org).fetch_one(&state.pool).await);
        assert_eq!(done, depth);
        assert_eq!(attempts, depth + loss.len() as i64);
        assert_eq!(
            before,
            money(state).await,
            "delivery/retry must not alter financial effects"
        );
        let delay:f64=need(db::query_scalar("SELECT max(extract(epoch FROM d.delivered_at-e.created_at))::double precision FROM native_webhook_deliveries d JOIN native_financial_events e ON e.id=d.event_id WHERE d.organization_id=$1").bind(org).fetch_one(&state.pool).await);
        let elapsed = start.elapsed().as_secs_f64();
        let p = |n: usize| times[(times.len() - 1) * n / 100];
        profiles.push(json!({"profile":label,"events":events,"endpoints":endpoints,"workers":workers,"initial_queue_depth":depth,"final_queue_depth":0,"receiver_effects":effects,"receiver_delivery_records":received,"receiver_highest_sequence":highest,"out_of_order_attempts":out_of_order,"receiver_state_never_regressed":true,"receiver_deduplication_scope":"organization_and_event_across_endpoints_and_retries","delivery_attempts":attempts,"lost_acknowledgements":loss.len(),"backlog_drain_seconds":elapsed,"deliveries_per_second":done as f64/elapsed,"maximum_event_delivery_delay_seconds":delay,"attempt_p50_us":p(50),"attempt_p95_us":p(95),"attempt_p99_us":p(99),"receiver_deduplication_durable":true,"financial_fingerprint_unchanged":true,"transport_scope":"backend_claim_finish_and_raw_HMAC_receiver; real_TLS_is_separately_tested"}));
        let evidence =
            std::path::PathBuf::from(need(std::env::var("AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE")));
        need(std::fs::write(
            need(evidence.parent().ok_or("private evidence parent"))
                .join("rsg01-queue-progress.json"),
            need(serde_json::to_vec_pretty(
                &json!({"status":"IN_PROGRESS","profiles":profiles}),
            )),
        ));
        if endpoints == 5 {
            assert!(
                create(
                    state,
                    org,
                    user,
                    json!({"url":"https://merchant.example/over-bound"}),
                    Uuid::new_v4()
                )
                .await
                .is_err(),
                "five active endpoints must remain the bound"
            );
        }
        for endpoint in secrets.keys() {
            need(disable(state, org, *endpoint, user, Uuid::new_v4()).await);
        }
        if endpoints == 5 {
            let replacement = need(
                create(
                    state,
                    org,
                    user,
                    json!({"url":"https://merchant.example/events/0"}),
                    Uuid::new_v4(),
                )
                .await,
            );
            let new_id = need(uid(need(
                replacement["id"]
                    .as_str()
                    .ok_or("required local test field"),
            )));
            assert!(!secrets.contains_key(&new_id));
            assert!(
                create(
                    state,
                    org,
                    user,
                    json!({"url":"https://merchant.example/events/0"}),
                    Uuid::new_v4()
                )
                .await
                .is_err(),
                "an already active destination cannot be duplicated"
            );
            let new_secret = need(
                replacement["secret"]
                    .as_str()
                    .ok_or("required local test field"),
            );
            assert!(!secrets.values().any(|v| v == new_secret));
            let mut tx = need(state.pool.begin().await);
            need(
                event(
                    &mut tx,
                    org,
                    "collection",
                    Uuid::new_v4(),
                    "rsg.synthetic_rotation",
                    json!({"scope":"not_settlement"}),
                )
                .await,
            );
            need(tx.commit().await);
            let c = need(need(claim(state).await).ok_or("replacement claim"));
            assert_eq!(c.endpoint, new_id);
            let timestamp = now();
            let signature = need(super::super::super::webhooks::sign(
                new_secret,
                &c.event.to_string(),
                timestamp,
                c.body.as_bytes(),
            ));
            for old in secrets.values() {
                assert!(
                    super::super::super::webhooks::verify(
                        old,
                        &c.event.to_string(),
                        &timestamp.to_string(),
                        c.body.as_bytes(),
                        &signature,
                        timestamp
                    )
                    .is_err()
                );
            }
            need(finish(state, &c, Some(204)).await);
            assert!(need(claim(state).await).is_none());
            let retained: i64 = need(
                db::query_scalar(
                    "SELECT count(*) FROM native_webhook_endpoints WHERE organization_id=$1",
                )
                .bind(org)
                .fetch_one(&state.pool)
                .await,
            );
            assert_eq!(retained, 6, "rotation preserves old endpoint history");
            assert_eq!(before, money(state).await);
            need(disable(state, org, new_id, user, Uuid::new_v4()).await);
            need(profiles.last_mut().ok_or("latest queue profile"))["disabled_endpoint_rotation_preserves_history"] =
                json!(true);
        }
    }
    json!({"status":"PASS","profiles":profiles,"external_receiver_configured":false})
}
#[test]
fn delivery_codes_never_turn_a_lost_reply_into_success() {
    assert_eq!(outcome(None), ("not_acknowledged", false, false));
    assert_eq!(outcome(Some(204)), ("acknowledged", true, false));
    assert_eq!(outcome(Some(301)), ("redirect_refused", false, true));
    assert_eq!(outcome(Some(401)), ("receiver_rejected", false, true));
    assert_eq!(outcome(Some(429)), ("not_acknowledged", false, false));
}
pub(crate) async fn assert_storage(state: &IdentityState, org: Uuid, user: Uuid, h: &HeaderMap) {
    fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
        r.unwrap_or_else(|e| panic!("isolated webhook QA: {e:?}"))
    }
    async fn financial_fingerprint(pool: &PgPool) -> Vec<String> {
        let mut result = Vec::new();
        for table in [
            "native_transfers",
            "native_payment_orders",
            "native_usage_events",
            "commercial_payment_entries",
            "commercial_access_grants",
        ] {
            result.push(need(db::query_scalar::<_,String>(&format!("SELECT md5(coalesce(jsonb_agg(to_jsonb(t) ORDER BY to_jsonb(t)::text)::text,'[]')) FROM {table} t")).fetch_one(pool).await));
        }
        result
    }
    let financial_before = financial_fingerprint(&state.pool).await;
    let endpoint = need(
        create(
            state,
            org,
            user,
            json!({"url":"https://merchant.example/events"}),
            Uuid::new_v4(),
        )
        .await,
    );
    let id = need(uid(need(endpoint["id"].as_str().ok_or("id"))));
    let secret = need(endpoint["secret"].as_str().ok_or("secret"));
    let source = Uuid::new_v4();
    let pool = &state.pool;
    let mut tx = need(pool.begin().await);
    need(
        event(
            &mut tx,
            org,
            "collection",
            source,
            "deposit.verified",
            json!({"amount_raw":"9007199254740993","decimals":6,"ledger_credit_created":false}),
        )
        .await,
    );
    need(tx.commit().await);
    let count: i64 = need(
        db::query_scalar("SELECT count(*) FROM native_webhook_deliveries")
            .fetch_one(pool)
            .await,
    );
    assert_eq!(count, 1);
    let mut tx = need(pool.begin().await);
    need(
        event(
            &mut tx,
            org,
            "collection",
            source,
            "deposit.verified",
            json!({"amount_raw":"9007199254740993","decimals":6,"ledger_credit_created":false}),
        )
        .await,
    );
    need(tx.commit().await);
    assert_eq!(
        need(
            db::query_scalar::<_, i64>("SELECT count(*) FROM native_webhook_deliveries")
                .fetch_one(pool)
                .await
        ),
        1
    );
    let mut tx = need(pool.begin().await);
    need(
        event(
            &mut tx,
            org,
            "collection",
            Uuid::new_v4(),
            "rollback",
            json!({}),
        )
        .await,
    );
    need(tx.rollback().await);
    assert_eq!(
        need(
            db::query_scalar::<_, i64>("SELECT count(*) FROM native_webhook_deliveries")
                .fetch_one(pool)
                .await
        ),
        1
    );
    let (a, b) = tokio::join!(claim(state), claim(state));
    let a = need(a);
    let b = need(b);
    assert_ne!(a.is_some(), b.is_some());
    let old = need(a.or(b).ok_or("claim"));
    let stamp = need(super::super::super::webhooks::sign(
        secret,
        &old.event.to_string(),
        100,
        old.body.as_bytes(),
    ));
    need(super::super::super::webhooks::verify(
        secret,
        &old.event.to_string(),
        "100",
        old.body.as_bytes(),
        &stamp,
        100,
    ));
    assert!(
        super::super::super::webhooks::verify(
            secret,
            &old.event.to_string(),
            "100",
            b"{}",
            &stamp,
            100
        )
        .is_err()
    );
    need(db::query("UPDATE native_webhook_deliveries SET lease_until=clock_timestamp()-interval '1 second' WHERE id=$1").bind(old.delivery).execute(pool).await);
    let current = need(need(claim(state).await).ok_or("reclaim"));
    assert_eq!(current.body, old.body);
    assert_eq!(current.event, old.event);
    assert_eq!(current.attempt, 2);
    assert!(finish(state, &old, Some(200)).await.is_err());
    need(finish(state, &current, Some(200)).await);
    assert!(need(claim(state).await).is_none());
    let data = need(list(state, org).await);
    assert!(!data.to_string().contains("whsec_"));
    assert_eq!(data["deliveries"][0]["state"], "delivered");
    assert!(
        replay(state, Uuid::new_v4(), old.delivery, h, user, Uuid::new_v4())
            .await
            .is_err()
    );
    let repeated = need(replay(state, org, old.delivery, h, user, Uuid::new_v4()).await);
    assert_eq!(
        repeated,
        need(replay(state, org, old.delivery, h, user, Uuid::new_v4()).await)
    );
    let retry = need(need(claim(state).await).ok_or("replay"));
    assert_eq!(retry.body, old.body);
    assert_eq!(retry.event, old.event);
    need(finish(state, &retry, Some(401)).await);
    assert!(need(claim(state).await).is_none());
    let mut tx = need(pool.begin().await);
    need(
        event(
            &mut tx,
            org,
            "collection",
            Uuid::new_v4(),
            "dead_letter_test",
            json!({}),
        )
        .await,
    );
    need(tx.commit().await);
    let mut exhausted = None;
    for ordinal in 1..=8 {
        let held = need(need(claim(state).await).ok_or("retry"));
        assert_eq!(held.attempt, ordinal);
        let delivery = held.delivery;
        need(finish(state, &held, None).await);
        exhausted = Some(delivery);
        if ordinal < 8 {
            need(
                db::query(
                    "UPDATE native_webhook_deliveries SET next_at=clock_timestamp() WHERE id=$1",
                )
                .bind(delivery)
                .execute(pool)
                .await,
            );
        }
    }
    let exhausted = need(exhausted.ok_or("final delivery"));
    assert_eq!(
        need(
            db::query_scalar::<_, String>(
                "SELECT state FROM native_webhook_deliveries WHERE id=$1"
            )
            .bind(exhausted)
            .fetch_one(pool)
            .await
        ),
        "needs_review"
    );
    assert_eq!(
        need(
            db::query_scalar::<_, i64>(
                "SELECT count(*) FROM native_webhook_attempts WHERE delivery_id=$1"
            )
            .bind(exhausted)
            .fetch_one(pool)
            .await
        ),
        16
    );
    assert!(need(claim(state).await).is_none());
    // Even a crash on the final claim exhausts the original run, never retries a ninth time.
    let mut tx = need(pool.begin().await);
    need(
        event(
            &mut tx,
            org,
            "collection",
            Uuid::new_v4(),
            "last_claim_crash",
            json!({}),
        )
        .await,
    );
    need(tx.commit().await);
    let mut crashed = None;
    for ordinal in 1..=8 {
        let held = need(need(claim(state).await).ok_or("crash claim"));
        assert_eq!(held.attempt, ordinal);
        crashed = Some(held.delivery);
        need(db::query("UPDATE native_webhook_deliveries SET lease_until=clock_timestamp()-interval '1 second' WHERE id=$1").bind(held.delivery).execute(pool).await);
    }
    assert!(need(claim(state).await).is_none());
    assert_eq!(
        need(
            db::query_scalar::<_, String>(
                "SELECT state FROM native_webhook_deliveries WHERE id=$1"
            )
            .bind(need(crashed.ok_or("crashed")))
            .fetch_one(pool)
            .await
        ),
        "needs_review"
    );
    assert_eq!(
        financial_before,
        financial_fingerprint(pool).await,
        "delivery/replay cannot repeat financial effects"
    );
    need(disable(state, org, id, user, Uuid::new_v4()).await);
    assert!(
        replay(state, org, retry.delivery, h, user, Uuid::new_v4())
            .await
            .is_err()
    );
    for table in [
        "native_webhook_endpoints",
        "native_webhook_deliveries",
        "native_webhook_attempts",
    ] {
        assert!(
            db::query(&format!("DELETE FROM {table} WHERE organization_id=$1"))
                .bind(org)
                .execute(pool)
                .await
                .is_err()
        );
    }
}
