use super::*;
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
