//! Read-only provider reconciliation. Never creates an activity or a wallet.
use super::*;
use azums_providers::turnkey::Turnkey;
use std::path::Path;

pub(super) fn child_delta(
    before: &[Uuid],
    after: &[Uuid],
    child: Uuid,
) -> std::result::Result<(), &'static str> {
    let b: std::collections::BTreeSet<_> = before.iter().copied().collect();
    let a: std::collections::BTreeSet<_> = after.iter().copied().collect();
    if b.len() != before.len()
        || a.len() != after.len()
        || b.contains(&child)
        || !b.is_subset(&a)
        || a.difference(&b).copied().collect::<Vec<_>>() != vec![child]
    {
        return Err("exactly the one original child addition must be independently verified");
    }
    Ok(())
}
pub(super) fn activity(
    value: &Value,
    activity: Uuid,
    parent: Uuid,
    intent: &Value,
    armed: i64,
    expires: i64,
    root_users: &[String],
) -> std::result::Result<(Uuid, Uuid, String), &'static str> {
    let a = &value["activity"];
    let created = timestamp(a)?;
    if a["id"] != activity.to_string()
        || a["organizationId"] != parent.to_string()
        || a["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
        || a["status"] != "ACTIVITY_STATUS_COMPLETED"
        || a.pointer("/intent/createSubOrganizationIntentV8") != Some(intent)
        || created < armed
        || created >= expires
    {
        return Err("provider activity differs from the exact reserved intent or window");
    }
    let votes = a["votes"]
        .as_array()
        .filter(|v| !v.is_empty() && v.len() <= 64)
        .ok_or("provider device approval evidence missing")?;
    let device = votes
        .iter()
        .find(|v| {
            v["selection"] == "VOTE_SELECTION_APPROVED"
                && v["userId"]
                    .as_str()
                    .is_some_and(|s| root_users.iter().any(|r| r == s))
                && v["scheme"]
                    .as_str()
                    .is_some_and(|s| s == "SIGNATURE_SCHEME_TK_WEBAUTHN")
        })
        .ok_or("verified root device approval required; API key approval is insufficient")?;
    let approved = timestamp(device)?;
    if approved < armed || approved >= expires {
        return Err("device approval occurred outside the original window");
    }
    let r = a
        .pointer("/result/createSubOrganizationResultV8")
        .ok_or("original provider result missing")?;
    let child = Uuid::parse_str(r["subOrganizationId"].as_str().ok_or("child missing")?)
        .map_err(|_| "invalid child")?;
    let wallet = Uuid::parse_str(
        r.pointer("/wallet/walletId")
            .and_then(Value::as_str)
            .ok_or("wallet missing")?,
    )
    .map_err(|_| "invalid wallet")?;
    if child == parent {
        return Err("child cannot be parent");
    }
    Ok((child, wallet, crypto::hash(&device.to_string())))
}
fn timestamp(value: &Value) -> std::result::Result<i64, &'static str> {
    let sec = value
        .pointer("/createdAt/seconds")
        .and_then(Value::as_str)
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v >= 0)
        .ok_or("exact provider timestamp required")?;
    let nanos = value
        .pointer("/createdAt/nanos")
        .and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .filter(|v| *v < 1_000_000_000)
        .ok_or("exact provider timestamp precision required")?;
    sec.checked_mul(1000)
        .and_then(|v| v.checked_add((nanos / 1_000_000) as i64))
        .ok_or("provider timestamp overflow")
}

pub(super) async fn run(
    pool: &PgPool,
    config: &Config,
    id: &str,
    activity_id: &str,
) -> std::result::Result<(), &'static str> {
    run_inner(pool, config, id, activity_id, None).await
}
pub(super) async fn run_with_window(
    pool: &PgPool,
    config: &Config,
    window: Uuid,
    activity_id: &str,
) -> std::result::Result<(), &'static str> {
    let original:Uuid=db::query_scalar("SELECT attempt_id FROM turnkey_native_device_windows WHERE id=$1 AND dispatch_attempts=1 AND dispatch_started_at IS NOT NULL AND state IN ('submitting','unknown','completed')").bind(window).fetch_one(pool).await.map_err(|_|"original consumed native window required")?;
    run_inner(
        pool,
        config,
        &original.to_string(),
        activity_id,
        Some(window),
    )
    .await
}
async fn run_inner(
    pool: &PgPool,
    config: &Config,
    id: &str,
    activity_id: &str,
    window: Option<Uuid>,
) -> std::result::Result<(), &'static str> {
    if config.environment != "staging" {
        return Err("manual reconciliation is staging-only");
    }
    let attempt = Uuid::parse_str(id).map_err(|_| "original attempt required")?;
    let aid = Uuid::parse_str(activity_id).map_err(|_| "original provider activity required")?;
    if let Some((original,child,wallet,sha))=db::query_as::<_,(Uuid,Uuid,Uuid,String)>("SELECT provider_activity,provider_child,provider_wallet,response_sha256 FROM turnkey_oneoff_resolutions WHERE attempt_id=$1").bind(attempt).fetch_optional(pool).await.map_err(|_|"retained resolution unavailable")? {
        if original!=aid{return Err("original activity cannot be substituted");}
        println!("{}",json!({"attempt_id":attempt,"activity_id":aid,"provider_child":child,"provider_wallet":wallet,"response_sha256":sha,"retained_resolution":true,"as_of_only":true,"provider_request_submitted":false}));return Ok(());
    }
    let row=db::query("SELECT g.*,e.id AS enrollment_id,e.credential_id,g.before_child_ids::text AS before_document,floor(extract(epoch FROM g.armed_at)*1000)::bigint AS armed_epoch,floor(extract(epoch FROM g.expires_at)*1000)::bigint AS expires_epoch FROM turnkey_oneoff_creations g JOIN native_wallet_enrollments e ON e.manual_attempt_id=g.id AND e.organization_id=g.organization_id AND e.created_by=g.owner_id WHERE g.id=$1 AND g.dispatch_attempts=1 AND g.state IN ('reserved','unknown') AND (e.state='awaiting_manual_approval' OR (e.state='expired' AND EXISTS(SELECT 1 FROM turnkey_continuation_intents i WHERE i.candidate_id=g.id AND i.intent_sha256=g.intent_sha256 AND turnkey_finalization_intent_matches(e,i) AND g.armed_at>=to_timestamp(i.issued_epoch) AND g.expires_at<=to_timestamp(i.expires_epoch) AND g.reserved_at>=g.armed_at AND g.reserved_at<g.expires_at)))")
        .bind(attempt).fetch_optional(pool).await.map_err(|_|"original consumed handoff unavailable")?.ok_or("original consumed handoff required")?;
    let parent: Uuid = row
        .try_get("provider_parent")
        .map_err(|_| "original parent missing")?;
    let settings = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
        .map_err(|_| "read-only provider credential unavailable")?;
    let p = Turnkey::load(&config.environment, Path::new(&settings))?;
    p.validate_platform_identity().await?;
    if p.organization != parent {
        return Err("provider parent changed");
    }
    let policies = p.policies().await?;
    if policies["policies"]
        .as_array()
        .is_none_or(|v| v.iter().any(|v| v["effect"] == "EFFECT_ALLOW"))
    {
        return Err("unexpected delegated provider permission; stop without further creation");
    }
    let parent_config = p.configs(parent).await?;
    let roots: Vec<String> = parent_config
        .pointer("/configs/quorum/userIds")
        .and_then(Value::as_array)
        .ok_or("verified parent root identities required")?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let expected_root: Uuid = row
        .try_get("provider_root")
        .map_err(|_| "original parent device owner missing")?;
    if roots != vec![expected_root.to_string()] {
        return Err("original parent device owner changed");
    }
    let raw = p.read_activity(aid).await?;
    let intent: Value = serde_json::from_str(
        &row.try_get::<String, _>("intent_document")
            .map_err(|_| "original intent missing")?,
    )
    .map_err(|_| "original intent invalid")?;
    let (effective_armed, effective_expires) = if let Some(w) = window {
        db::query_as::<_,(i64,i64)>("SELECT issued_epoch*1000,expires_epoch*1000 FROM turnkey_native_device_windows WHERE id=$1 AND attempt_id=$2 AND dispatch_attempts=1 AND dispatch_started_at IS NOT NULL AND state IN ('submitting','unknown')").bind(w).bind(attempt).fetch_one(pool).await.map_err(|_|"original native window required")?
    } else {
        (
            row.try_get("armed_epoch").map_err(|_| "window missing")?,
            row.try_get("expires_epoch").map_err(|_| "window missing")?,
        )
    };
    let (child, wallet, device_sha) = activity(
        &raw,
        aid,
        parent,
        &intent,
        effective_armed,
        effective_expires,
        &roots,
    )?;
    let before: Vec<Uuid> = serde_json::from_str(
        &row.try_get::<String, _>("before_document")
            .map_err(|_| "complete original child set missing")?,
    )
    .map_err(|_| "original child set invalid")?;
    let after = p.suborganization_snapshot().await?;
    child_delta(&before, &after, child)?;
    let credential: String = row
        .try_get("credential_id")
        .map_err(|_| "original customer credential missing")?;
    let control = p
        .inspect_passkey_customer(child, &credential, Some(wallet))
        .await?;
    let response_sha = crypto::hash(&raw.to_string());
    let control_sha = crypto::hash(&control.to_string());
    let after_doc = json!(after).to_string();
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "resolution storage unavailable")?;
    db::query("INSERT INTO turnkey_oneoff_resolutions(attempt_id,organization_id,enrollment_id,provider_activity,provider_child,provider_wallet,response_sha256,control_sha256,after_child_ids,after_sha256,device_evidence_sha256,device_window_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::text::jsonb,$10,$11,$12)")
        .bind(attempt).bind(row.try_get::<Uuid,_>("organization_id").map_err(|_|"organization missing")?).bind(row.try_get::<Uuid,_>("enrollment_id").map_err(|_|"enrollment missing")?).bind(aid).bind(child).bind(wallet).bind(&response_sha).bind(&control_sha).bind(&after_doc).bind(crypto::hash(&after_doc)).bind(device_sha).bind(window).execute(&mut *tx).await.map_err(|_|"original resolution rejected; inspect retained record without retry")?;
    if let Some(w) = window {
        db::query("UPDATE turnkey_native_device_windows SET state='completed',provider_activity=$2,closed_at=clock_timestamp(),closure_sha256=$3 WHERE id=$1 AND state='submitting' AND closed_at IS NULL").bind(w).bind(aid).bind(&response_sha).execute(&mut *tx).await.map_err(|_|"native result closure unavailable")?;
    }
    // Unknown remains historically unknown; append-only resolution records its
    // later verified result. An open reservation closes immediately on success.
    db::query("UPDATE turnkey_oneoff_creations SET state='completed',provider_activity=$2,provider_child=$3,result_sha256=$4,closure_sha256=$5,closed_at=clock_timestamp() WHERE id=$1 AND state='reserved'")
        .bind(attempt).bind(aid).bind(child).bind(&response_sha).bind(&control_sha).execute(&mut *tx).await.map_err(|_|"original reservation closure rejected")?;
    db::query("INSERT INTO turnkey_oneoff_events(attempt_id,event,evidence_sha256) VALUES($1,'completed',$2)").bind(attempt).bind(&response_sha).execute(&mut *tx).await.map_err(|_|"resolution event unavailable")?;
    tx.commit()
        .await
        .map_err(|_| "resolution commit uncertain; inspect original record")?;
    println!(
        "{}",
        json!({"attempt_id":attempt,"activity_id":aid,"provider_child":child,"provider_wallet":wallet,"customer_root_verified":true,"exactly_one_child_added":true,"delegated_policies_absent":true,"creation_or_signing_submitted":false,"response_sha256":response_sha})
    );
    Ok(())
}

#[cfg(test)]
pub(super) async fn assert_storage_boundaries(
    state: &IdentityState,
    enrollment: Uuid,
    scope: &super::manual_wallets::Scope,
) {
    #[track_caller]
    fn need<T, E>(r: std::result::Result<T, E>) -> T {
        match r {
            Ok(v) => v,
            Err(_) => panic!("isolated manual resolution storage boundary"),
        }
    }
    let pool = &state.pool;
    let attempt = scope.attempt_id;
    let org = scope.organization_id;
    let owner = scope.owner_id;
    let file = need(std::env::var("AZUMS_TEST_MANUAL_INTENT_FILE"));
    need(
        super::provider_oneoff::run(
            pool,
            &state.config,
            vec!["export-intent".into(), enrollment.to_string(), file.clone()],
        )
        .await,
    );
    let plan: Value = need(serde_json::from_slice(&need(std::fs::read(file))));
    assert_eq!(plan["organization_id"], org.to_string());
    assert_eq!(plan["owner_id"], owner.to_string());
    assert_eq!(plan["parameters"]["rootUsers"][0]["apiKeys"], json!([]));
    let intent = plan["parameters"].to_string();
    let sha = crypto::hash(&intent);
    let provider_root = Uuid::new_v4();
    need(db::query("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,expires_at,provider_root) VALUES($1,$2,$3,$4,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',$5,$6,$7,'[]',$7,clock_timestamp()+interval '5 minutes',$8)").bind(attempt).bind(org).bind(owner).bind(scope.provider_parent).bind(format!("Azums staging control proof {attempt}")).bind(intent).bind(&sha).bind(provider_root).execute(pool).await);
    assert!(
        db::query("UPDATE turnkey_oneoff_creations SET provider_root=$2 WHERE id=$1")
            .bind(attempt)
            .bind(Uuid::new_v4())
            .execute(pool)
            .await
            .is_err()
    );
    let activity = Uuid::new_v4();
    let child = Uuid::new_v4();
    let wallet = Uuid::new_v4();
    async fn insert(
        pool: &PgPool,
        attempt: Uuid,
        org: Uuid,
        enrollment: Uuid,
        provider_ids: (Uuid, Uuid, Uuid),
        sha: &str,
    ) -> std::result::Result<(), db::Error> {
        let (activity, child, wallet) = provider_ids;
        db::query("INSERT INTO turnkey_oneoff_resolutions(attempt_id,organization_id,enrollment_id,provider_activity,provider_child,provider_wallet,response_sha256,control_sha256,after_child_ids,after_sha256,device_evidence_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$7,$8::text::jsonb,$7,$7)").bind(attempt).bind(org).bind(enrollment).bind(activity).bind(child).bind(wallet).bind(sha).bind(json!([child]).to_string()).execute(pool).await.map(|_|())
    }
    assert!(
        insert(
            pool,
            attempt,
            org,
            enrollment,
            (activity, child, wallet),
            &sha
        )
        .await
        .is_err(),
        "unreserved creation cannot resolve"
    );
    need(super::manual_wallets::watchdog(pool, &state.config).await);
    need(
        super::provider_oneoff::run(
            pool,
            &state.config,
            vec!["reserve".into(), attempt.to_string(), sha.clone()],
        )
        .await,
    );
    need(
        super::provider_oneoff::run(
            pool,
            &state.config,
            vec!["close".into(), attempt.to_string()],
        )
        .await,
    );
    assert!(
        insert(
            pool,
            attempt,
            Uuid::new_v4(),
            enrollment,
            (activity, child, wallet),
            &sha
        )
        .await
        .is_err(),
        "cross-tenant resolution rejected"
    );
    assert!(db::query("UPDATE native_wallet_enrollments SET state='connected',provider_suborganization=$2,provider_wallet=$3,provider_customer_root=$4,provider_activity=$5 WHERE id=$1").bind(enrollment).bind(child).bind(wallet).bind(Uuid::new_v4()).bind(activity).execute(pool).await.is_err(),"manual wallet cannot activate without retained resolution");
    need(
        insert(
            pool,
            attempt,
            org,
            enrollment,
            (activity, child, wallet),
            &sha,
        )
        .await,
    );
    assert!(
        insert(
            pool,
            attempt,
            org,
            enrollment,
            (activity, child, wallet),
            &sha
        )
        .await
        .is_err()
    );
    for q in [
        "DELETE FROM turnkey_oneoff_resolutions WHERE attempt_id=$1",
        "UPDATE turnkey_oneoff_resolutions SET provider_child=gen_random_uuid() WHERE attempt_id=$1",
    ] {
        assert!(db::query(q).bind(attempt).execute(pool).await.is_err());
    }
    need(db::query("UPDATE native_wallet_enrollments SET state='connected',provider_suborganization=$2,provider_wallet=$3,provider_customer_root=$4,provider_activity=$5 WHERE id=$1").bind(enrollment).bind(child).bind(wallet).bind(Uuid::new_v4()).bind(activity).execute(pool).await);
    let original: String = need(
        db::query_scalar("SELECT state FROM turnkey_oneoff_creations WHERE id=$1")
            .bind(attempt)
            .fetch_one(pool)
            .await,
    );
    assert_eq!(
        original, "unknown",
        "later verified resolution does not erase original uncertainty"
    );
    let other = Uuid::new_v4();
    let timeout = Uuid::new_v4();
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated timeout QA')")
            .bind(other)
            .execute(pool)
            .await,
    );
    need(db::query("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at) VALUES($1,$2,$3,$4,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',$5,'{}',$6,'[]',$6,clock_timestamp()-interval '2 minutes',clock_timestamp()-interval '1 minute')").bind(timeout).bind(other).bind(owner).bind(scope.provider_parent).bind(timeout.to_string()).bind(&sha).execute(pool).await);
    need(super::manual_wallets::watchdog(pool, &state.config).await);
    need(super::manual_wallets::watchdog(pool, &state.config).await);
    let result:(String,i64)=need(db::query_as("SELECT state,(SELECT count(*) FROM turnkey_oneoff_events WHERE attempt_id=g.id AND event='expired') FROM turnkey_oneoff_creations g WHERE id=$1").bind(timeout).fetch_one(pool).await);
    assert_eq!(result, ("expired".into(), 1));
    assert_eq!(
        need(super::native_observer::tick(state).await).attempted,
        0,
        "without admitted wallet accounts no provider reads are made"
    );
    let instance = Uuid::new_v4();
    need(
        super::worker_health::record(
            pool,
            &state.config,
            "native-observer",
            instance,
            false,
            "provider_deferred",
        )
        .await,
    );
    need(
        super::worker_health::record(
            pool,
            &state.config,
            "native-observer",
            instance,
            false,
            "provider_deferred",
        )
        .await,
    );
    let failures:i64=need(db::query_scalar("SELECT consecutive_failures FROM service_heartbeats WHERE environment='staging' AND service='native-observer'").fetch_one(pool).await);
    assert_eq!(failures, 2);
    need(
        super::worker_health::record(
            pool,
            &state.config,
            "native-observer",
            instance,
            true,
            "no_customer_wallets",
        )
        .await,
    );
    let current:(bool,i64)=need(db::query_as("SELECT last_check_success,consecutive_failures FROM service_heartbeats WHERE environment='staging' AND service='native-observer'").fetch_one(pool).await);
    assert_eq!(current, (true, 0));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_extra_missing_or_reused_child_can_pass() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        assert!(child_delta(&[a], &[a, b], b).is_ok());
        for (before, after, child) in [
            (vec![a], vec![a, b, c], b),
            (vec![a], vec![b], b),
            (vec![a, b], vec![a, b], b),
            (vec![a, a], vec![a, b], b),
        ] {
            assert!(child_delta(&before, &after, child).is_err());
        }
    }
    #[test]
    fn completed_wrong_intent_and_api_key_vote_are_rejected() {
        let id = Uuid::new_v4();
        let parent = Uuid::new_v4();
        let child = Uuid::new_v4();
        let wallet = Uuid::new_v4();
        let intent = json!({"frozen":"intent"});
        let roots = vec!["approved-root".to_string()];
        let mut raw = json!({"activity":{"id":id,"organizationId":parent,"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","status":"ACTIVITY_STATUS_COMPLETED","createdAt":{"seconds":"101","nanos":0},"intent":{"createSubOrganizationIntentV8":intent},"votes":[{"userId":"approved-root","selection":"VOTE_SELECTION_APPROVED","scheme":"SIGNATURE_SCHEME_TK_WEBAUTHN","createdAt":{"seconds":"101","nanos":0}}],"result":{"createSubOrganizationResultV8":{"subOrganizationId":child,"wallet":{"walletId":wallet}}}}});
        assert!(activity(&raw, id, parent, &intent, 100000, 200000, &roots).is_ok());
        raw["activity"]["votes"][0]["scheme"] = json!("SIGNATURE_SCHEME_API_P256");
        assert!(activity(&raw, id, parent, &intent, 100000, 200000, &roots).is_err());
        raw["activity"]["votes"][0]["scheme"] = json!("SIGNATURE_SCHEME_TK_WEBAUTHN");
        assert!(activity(&raw, id, parent, &intent, 102000, 200000, &roots).is_err());
        assert!(
            activity(
                &raw,
                id,
                parent,
                &json!({"changed":true}),
                100000,
                200000,
                &roots
            )
            .is_err()
        );
    }
}
