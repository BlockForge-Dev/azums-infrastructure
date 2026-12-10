//! Independently admitted scale jobs. No retry of a claimed provider effect.
//! Legacy one-workspace approvals and historical unknown cases are untouched.
use super::*;

const RECONCILE_LIMIT: i64 = 16;
const ADMISSION_LIMIT: i64 = 4;

#[derive(Default)]
pub(super) struct Cursor {
    original: Option<Uuid>,
    candidate: Option<Uuid>,
}

struct Job {
    enrollment: Enrollment,
    limit_id: Uuid,
    provider_budget_id: Uuid,
}
impl db::FromRow<'_, db::postgres::PgRow> for Job {
    fn from_row(row: &db::postgres::PgRow) -> std::result::Result<Self, db::Error> {
        Ok(Self {
            enrollment: <Enrollment as db::FromRow<'_, db::postgres::PgRow>>::from_row(row)?,
            limit_id: row.try_get("limit_id")?,
            provider_budget_id: row.try_get("provider_budget_id")?,
        })
    }
}

struct Original {
    job_id: Uuid,
    organization_id: Uuid,
    owner_id: Uuid,
    parent_id: Uuid,
    service_user_id: Uuid,
    approval_id: Uuid,
    approval_sha256: String,
    limit_id: Uuid,
    provider_budget_id: Uuid,
    request_document: String,
    request_sha256: String,
    public_key_sha256: String,
    registration_sha256: String,
    public_key: String,
}
impl db::FromRow<'_, db::postgres::PgRow> for Original {
    fn from_row(row: &db::postgres::PgRow) -> std::result::Result<Self, db::Error> {
        Ok(Self {
            job_id: row.try_get("job_id")?,
            organization_id: row.try_get("organization_id")?,
            owner_id: row.try_get("owner_id")?,
            parent_id: row.try_get("parent_id")?,
            service_user_id: row.try_get("service_user_id")?,
            approval_id: row.try_get("approval_id")?,
            approval_sha256: row.try_get("approval_sha256")?,
            limit_id: row.try_get("limit_id")?,
            provider_budget_id: row.try_get("provider_budget_id")?,
            request_document: row.try_get("request_document")?,
            request_sha256: row.try_get("request_sha256")?,
            public_key_sha256: row.try_get("public_key_sha256")?,
            registration_sha256: row.try_get("registration_sha256")?,
            public_key: row.try_get("public_key")?,
        })
    }
}

const CANDIDATES: &str = r#"
SELECT e.id,e.organization_id,e.created_by,k.public_key AS browser_public_key,
 k.public_key_sha256,k.registration_sha256,j.limit_id,j.provider_budget_id
FROM native_wallet_scale_jobs j
JOIN native_wallet_scale_batches b ON b.id=j.batch_id AND b.organization_id=j.organization_id
JOIN native_wallet_enrollments e ON e.id=j.id AND e.organization_id=j.organization_id AND e.created_by=b.actor_id
JOIN native_browser_wallet_registrations k ON k.enrollment_id=e.id AND k.organization_id=e.organization_id AND k.created_by=e.created_by
JOIN native_wallet_scale_limits l ON l.id=j.limit_id AND l.organization_id=j.organization_id
JOIN native_wallet_scale_provider_budgets p ON p.id=j.provider_budget_id
JOIN organizations o ON o.id=j.organization_id
JOIN organization_financial_admission a ON a.id=o.id
WHERE j.organization_id=ANY($1) AND ($2::uuid IS NULL OR j.id>$2)
 AND o.status='active' AND a.allowed AND j.expires_at>clock_timestamp()
 AND l.starts_at<=clock_timestamp() AND l.expires_at>clock_timestamp()
 AND p.starts_at<=clock_timestamp() AND p.expires_at>clock_timestamp()
 AND e.environment='staging' AND e.state='awaiting_manual_approval'
 AND e.authorization_method='browser_key' AND e.browser_provisioning_method='scaled_browser'
 AND e.browser_public_key=j.public_key AND k.public_key=j.public_key AND e.attestation_sha256=k.registration_sha256
 AND NOT EXISTS(SELECT 1 FROM native_wallet_scale_dispatches d WHERE d.job_id=j.id)
ORDER BY j.id LIMIT $3"#;

const ORIGINALS: &str = r#"
SELECT d.job_id,d.organization_id,e.created_by AS owner_id,d.parent_id,d.service_user_id,
 d.approval_id,d.approval_sha256,d.limit_id,d.provider_budget_id,d.request_document,d.request_sha256,
 d.public_key_sha256,d.registration_sha256,j.public_key
FROM native_wallet_scale_dispatches d
JOIN native_wallet_scale_jobs j ON j.id=d.job_id AND j.organization_id=d.organization_id
JOIN native_wallet_enrollments e ON e.id=j.id AND e.organization_id=j.organization_id
WHERE d.parent_id=$1 AND d.organization_id=ANY($2) AND ($3::uuid IS NULL OR d.job_id>$3)
 AND NOT EXISTS(SELECT 1 FROM native_wallet_scale_resolutions r WHERE r.job_id=d.job_id)
ORDER BY d.job_id LIMIT $4"#;

async fn claim(
    pool: &PgPool,
    config: &Config,
    approval: &Approval,
    approval_sha: &str,
    job: &Job,
    document: &str,
) -> Run<Original> {
    let e = &job.enrollment;
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "scale wallet database unavailable")?;
    db::query("SET LOCAL lock_timeout='1500ms'")
        .execute(&mut *tx)
        .await
        .map_err(|_| "scale wallet lock setup failed")?;
    // Organization lock matches the schema's lock order. Budget and approval
    // advisory locks inside its admission trigger serialize their shared caps.
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(e.organization_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "scale workspace unavailable")?;
    subscriptions::require_new_chargeable(&mut tx, config, e.organization_id)
        .await
        .map_err(|_| "scale workspace does not allow provisioning")?;
    crate::wallet_provisioning::check_workspace_capacity(&mut tx, config, e.organization_id, 0)
        .await
        .map_err(|_| "scale workspace wallet allowance is unavailable")?;
    db::query("INSERT INTO native_wallet_scale_dispatches(job_id,organization_id,parent_id,service_user_id,approval_id,approval_sha256,expires_at,maximum_creations,limit_id,provider_budget_id,request_document,request_sha256,public_key_sha256,registration_sha256) VALUES($1,$2,$3,$4,$5,$6,$7::text::timestamptz,$8,$9,$10,$11,$12,$13,$14)")
        .bind(e.id).bind(e.organization_id).bind(approval.parent_id).bind(approval.service_user_id)
        .bind(approval.id).bind(approval_sha).bind(&approval.expires_at).bind(approval.maximum_creations)
        .bind(job.limit_id).bind(job.provider_budget_id).bind(document).bind(crypto::hash(document))
        .bind(&e.public_key_sha256).bind(&e.registration_sha256)
        .execute(&mut *tx).await.map_err(|_| "scale original dispatch or admission budget already consumed")?;
    tx.commit()
        .await
        .map_err(|_| "scale dispatch commit uncertain; inspect original without retry")?;
    Ok(Original {
        job_id: e.id,
        organization_id: e.organization_id,
        owner_id: e.created_by,
        parent_id: approval.parent_id,
        service_user_id: approval.service_user_id,
        approval_id: approval.id,
        approval_sha256: approval_sha.to_owned(),
        limit_id: job.limit_id,
        provider_budget_id: job.provider_budget_id,
        request_document: document.to_owned(),
        request_sha256: crypto::hash(document),
        public_key_sha256: e.public_key_sha256.clone(),
        registration_sha256: e.registration_sha256.clone(),
        public_key: e.browser_public_key.clone(),
    })
}

fn original_body(original: &Original) -> Run<Value> {
    if crypto::hash(&original.request_document) != original.request_sha256
        || crypto::hash(&original.public_key) != original.public_key_sha256
    {
        return Err("scale original request/key binding failed");
    }
    serde_json::from_str(&original.request_document)
        .map_err(|_| "scale original request unavailable")
}

async fn reconcile(
    pool: &PgPool,
    reader: &Turnkey,
    original: &Original,
    hinted: Option<Uuid>,
) -> Run<bool> {
    let compressed = browser_key::validate_public_key(&original.public_key)?;
    let Some(child) = optional_child(&reader.find_browser_customer(&compressed).await?)? else {
        return Ok(false);
    };
    let body = original_body(original)?;
    let activity_id = if let Some(id) = hinted {
        id
    } else {
        let Some(found) = reader
            .find_browser_provisioning_activity(&body, original.service_user_id, child)
            .await?
        else {
            return Ok(false);
        };
        found
    };
    let observed = reader.read_activity(activity_id).await?;
    let (actual, actual_child, wallet) = inspect_browser_provisioning_activity(
        &observed,
        original.parent_id,
        original.service_user_id,
        &body,
    )?;
    if actual != activity_id || actual_child != child {
        return Err("scale original activity and customer differ");
    }
    let verified = reader
        .inspect_browser_customer(child, &compressed, Some(wallet))
        .await?;
    if verified["customer_exclusive_root_verified"] != true
        || verified["recovery_overrides_absent"] != true
        || policy_list(&reader.browser_provisioning_child_policies(child).await?)?
            .iter()
            .any(|p| p["effect"] == "EFFECT_ALLOW")
    {
        return Err("scale customer-exclusive authority not verified");
    }
    let root = provider_uuid(&verified["customer_root"])?;
    let accounts = verified["accounts"]
        .as_array()
        .filter(|v| v.len() == 2)
        .ok_or("both scale customer accounts required")?;
    let evidence=json!({"job_id":original.job_id,"organization_id":original.organization_id,"owner_id":original.owner_id,
      "parent_id":original.parent_id,"service_user_id":original.service_user_id,"approval_id":original.approval_id,
      "approval_sha256":original.approval_sha256,"limit_id":original.limit_id,"provider_budget_id":original.provider_budget_id,
      "request_sha256":original.request_sha256,"public_key_sha256":original.public_key_sha256,"registration_sha256":original.registration_sha256,
      "provider_activity":activity_id,"provider_child":child,"provider_wallet":wallet,"customer_root":root,
      "customer_exclusive_root_verified":true,"platform_signing_authority_absent":true,"completed_provider_creation_verified":true,
      "provider_activity_sha256":crypto::hash(&observed.to_string()),"provider_identity":verified}).to_string();
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "scale wallet resolution database unavailable")?;
    db::query("SET LOCAL lock_timeout='1500ms'")
        .execute(&mut *tx)
        .await
        .map_err(|_| "scale wallet lock setup failed")?;
    db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
        .bind(original.organization_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "scale original workspace unavailable")?;
    db::query(
        "SELECT id FROM native_wallet_enrollments WHERE organization_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(original.organization_id)
    .bind(original.job_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| "scale original enrollment unavailable")?;
    let inserted=db::query("INSERT INTO native_wallet_scale_resolutions(job_id,organization_id,provider_activity,provider_child,provider_wallet,customer_root,evidence_document,evidence_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(job_id) DO NOTHING")
        .bind(original.job_id).bind(original.organization_id).bind(activity_id).bind(child).bind(wallet).bind(root)
        .bind(&evidence).bind(crypto::hash(&evidence)).execute(&mut *tx).await.map_err(|_| "scale original provider evidence rejected")?.rows_affected();
    if inserted == 0 {
        return Ok(false);
    }
    for account in accounts {
        let network = account["network"]
            .as_str()
            .ok_or("scale wallet network missing")?;
        let raw = account["address"]
            .as_str()
            .ok_or("scale wallet address missing")?;
        let address = if network == "base_sepolia" {
            raw.to_ascii_lowercase()
        } else {
            raw.to_owned()
        };
        db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging',$4,$5,$6)")
            .bind(Uuid::new_v4()).bind(original.organization_id).bind(original.job_id).bind(network)
            .bind(provider_uuid(&account["provider_account_id"])?).bind(address).execute(&mut *tx).await.map_err(|_| "scale verified account conflicts with original wallet")?;
    }
    let changed=db::query("UPDATE native_wallet_enrollments SET state='connected',provider_suborganization=$3,provider_wallet=$4,provider_customer_root=$5,provider_activity=$6,last_code='scaled_customer_and_service_creation_verified',updated_at=clock_timestamp() WHERE organization_id=$1 AND id=$2 AND state='awaiting_manual_approval' AND authorization_method='browser_key' AND browser_provisioning_method='scaled_browser'")
        .bind(original.organization_id).bind(original.job_id).bind(child).bind(wallet).bind(root).bind(activity_id)
        .execute(&mut *tx).await.map_err(|_| "scale canonical wallet connection rejected")?.rows_affected();
    if changed != 1 {
        return Err("scale original enrollment state changed");
    }
    tx.commit()
        .await
        .map_err(|_| "scale connection commit uncertain; inspect original")?;
    Ok(true)
}

async fn process(
    pool: &PgPool,
    config: &Config,
    approval: &Approval,
    sha: &str,
    reader: &Turnkey,
    writer: &Turnkey,
    job: &Job,
) -> Run<bool> {
    identity(reader, approval.parent_id, approval.reader_user_id).await?;
    identity(writer, approval.parent_id, approval.service_user_id).await?;
    approval.check_policies(&reader.policies().await?)?;
    let public = browser_key::validate_public_key(&job.enrollment.browser_public_key)?;
    if optional_child(&reader.find_browser_customer(&public).await?)?.is_some() {
        return Err("scale customer key already belongs to an original workspace");
    }
    let body = writer.browser_provisioning_body(
        job.enrollment.id,
        &job.enrollment.browser_public_key,
        current_millis()?,
    )?;
    let original = claim(pool, config, approval, sha, job, &body.to_string()).await?;
    // A successful claim is never released, even if HTTP timeout/cancellation
    // makes it impossible to know whether Turnkey accepted the original POST.
    let response = writer
        .submit_browser_provisioning(job.enrollment.id, &job.enrollment.browser_public_key, &body)
        .await;
    let hint = response
        .ok()
        .and_then(|v| provider_uuid(&v["activity"]["id"]).ok());
    reconcile(pool, reader, &original, hint).await
}

#[derive(Default)]
struct Round {
    connected: u32,
    held: u32,
    checked: u32,
    window_open: bool,
}

async fn recovery_round(
    pool: &PgPool,
    approval: &Approval,
    reader: &Turnkey,
    cursor: &mut Option<Uuid>,
) -> Run<Round> {
    let mut originals = db::query_as::<_, Original>(ORIGINALS)
        .bind(approval.parent_id)
        .bind(&approval.workspaces)
        .bind(*cursor)
        .bind(RECONCILE_LIMIT)
        .fetch_all(pool)
        .await
        .map_err(|_| "scale original reconciliation queue unavailable")?;
    if originals.is_empty() && cursor.take().is_some() {
        originals = db::query_as::<_, Original>(ORIGINALS)
            .bind(approval.parent_id)
            .bind(&approval.workspaces)
            .bind(None::<Uuid>)
            .bind(RECONCILE_LIMIT)
            .fetch_all(pool)
            .await
            .map_err(|_| "scale original reconciliation queue unavailable")?;
    }
    let mut round = Round::default();
    for original in originals {
        *cursor = Some(original.job_id);
        round.checked += 1;
        match tokio::time::timeout(
            std::time::Duration::from_secs(75),
            reconcile(pool, reader, &original, None),
        )
        .await
        {
            Ok(Ok(true)) => round.connected += 1,
            _ => round.held += 1,
        }
    }
    Ok(round)
}

async fn admission_round(
    pool: &PgPool,
    config: &Config,
    approval: &Approval,
    sha: &str,
    reader: &Turnkey,
    cursor: &mut Option<Uuid>,
) -> Run<Round> {
    let open:bool=db::query_scalar("SELECT $1::text::timestamptz<=clock_timestamp() AND $2::text::timestamptz>clock_timestamp()+interval '60 seconds' AND $2::text::timestamptz-$1::text::timestamptz BETWEEN interval '1 second' AND interval '15 minutes'")
        .bind(&approval.issued_at).bind(&approval.expires_at).fetch_one(pool).await.map_err(|_| "scale approval timestamps invalid")?;
    if !open {
        return Ok(Round::default());
    }
    let writer_path =
        std::env::var_os(SETTINGS).ok_or("scale create-only provider settings missing")?;
    let writer = Turnkey::load(&config.environment, Path::new(&writer_path))?;
    let mut jobs = db::query_as::<_, Job>(CANDIDATES)
        .bind(&approval.workspaces)
        .bind(*cursor)
        .bind(ADMISSION_LIMIT)
        .fetch_all(pool)
        .await
        .map_err(|_| "scale eligible queue unavailable")?;
    if jobs.is_empty() && cursor.take().is_some() {
        jobs = db::query_as::<_, Job>(CANDIDATES)
            .bind(&approval.workspaces)
            .bind(None::<Uuid>)
            .bind(ADMISSION_LIMIT)
            .fetch_all(pool)
            .await
            .map_err(|_| "scale eligible queue unavailable")?;
    }
    let mut round = Round {
        window_open: true,
        ..Round::default()
    };
    for job in jobs {
        *cursor = Some(job.enrollment.id);
        round.checked += 1;
        match tokio::time::timeout(
            std::time::Duration::from_secs(75),
            process(pool, config, approval, sha, reader, &writer, &job),
        )
        .await
        {
            Ok(Ok(true)) => round.connected += 1,
            _ => round.held += 1,
        }
    }
    Ok(round)
}

pub(super) async fn configured_tick(
    pool: &PgPool,
    config: &Config,
    cursor: &mut Cursor,
) -> Run<Value> {
    if std::env::var("AZUMS_WALLET_SCALE_PROVISIONER_ENABLED").as_deref() != Ok("true") {
        return Err("explicit scale wallet provisioner activation required");
    }
    let (approval, sha) = Approval::load()?;
    if approval.legacy_clearance_scope_id.is_some() {
        return Err("legacy clearance cannot authorize scale jobs");
    }
    let reader_path =
        std::env::var_os(READER_SETTINGS).ok_or("scale read-only provider settings missing")?;
    let reader = Turnkey::load(&config.environment, Path::new(&reader_path))?;
    identity(&reader, approval.parent_id, approval.reader_user_id).await?;
    // Independent bounded lanes: an uncertain original read never prevents an
    // unrelated eligible job from progressing. Neither lane retries a POST.
    // Keyset cursors advance even over held items and wrap on the next round.
    let (recovery, admission) = tokio::join!(
        recovery_round(pool, &approval, &reader, &mut cursor.original),
        admission_round(
            pool,
            config,
            &approval,
            &sha,
            &reader,
            &mut cursor.candidate
        ),
    );
    let recovery_failed = recovery.is_err();
    let admission_failed = admission.is_err();
    let recovery = recovery.unwrap_or_default();
    let admission = admission.unwrap_or_default();
    Ok(
        json!({"state":if admission_failed{"held"}else if admission.window_open{"bounded_round_complete"}else{"creation_window_closed"},
      "checked_originals":recovery.checked,"connected":recovery.connected+admission.connected,
      "held":recovery.held+admission.held,"new_jobs_attempted":admission.checked,
      "reconciliation_lane_held":recovery_failed,"admission_lane_held":admission_failed,
      "candidate_limit":ADMISSION_LIMIT,"reconciliation_limit":RECONCILE_LIMIT,
      "parallel_provider_lanes":2,"automatic_creation_retries":false,"ownership_proof_performed":false}),
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn exercise_isolated(
    pool: &PgPool,
    config: &Config,
    workspace: Uuid,
    jobs: [Uuid; 2],
    reader: &Turnkey,
    writer: &Turnkey,
    parent_id: Uuid,
    reader_user_id: Uuid,
    service_user_id: Uuid,
    configure_policies: impl FnOnce(Value),
) -> Run<()> {
    let (issued_at,expires_at):(String,String)=db::query_as(r#"SELECT
      to_char((clock_timestamp()-interval '5 seconds') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"'),
      to_char((clock_timestamp()+interval '5 minutes') AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"')"#)
        .fetch_one(pool).await.map_err(|_| "isolated scale clock unavailable")?;
    let approval = Approval {
        id: Uuid::new_v4(),
        parent_id,
        service_user_id,
        reader_user_id,
        create_policy_id: Uuid::new_v4(),
        deny_policy_id: Uuid::new_v4(),
        issued_at,
        expires_at,
        maximum_creations: 2,
        workspaces: vec![workspace],
        legacy_clearance_scope_id: None,
    };
    approval.validate()?;
    let consensus = format!("approvers.any(user, user.id == '{}')", service_user_id);
    configure_policies(json!({"policies":[
      {"policyId":approval.create_policy_id,"effect":"EFFECT_ALLOW","consensus":consensus,
       "condition":format!("activity.type == '{CREATE}'"),"time":format!("time.now >= Timestamp('{}') && time.now < Timestamp('{}')",approval.issued_at,approval.expires_at)},
      {"policyId":approval.deny_policy_id,"effect":"EFFECT_DENY","consensus":consensus,"condition":format!("activity.type != '{CREATE}'")}
    ]}));
    let selected = db::query_as::<_, Job>(CANDIDATES)
        .bind(&approval.workspaces)
        .bind(None::<Uuid>)
        .bind(ADMISSION_LIMIT)
        .fetch_all(pool)
        .await
        .map_err(|_| "isolated scale candidates unavailable")?;
    if selected.len() != 2
        || !jobs
            .iter()
            .all(|id| selected.iter().any(|job| job.enrollment.id == *id))
    {
        return Err("exact two isolated customer-proved jobs required");
    }
    let first = &selected[0];
    let second = &selected[1];
    let sha = crypto::hash("isolated two-wallet scale provisioning allowance");
    let (left, right) = tokio::join!(
        process(pool, config, &approval, &sha, reader, writer, first),
        process(pool, config, &approval, &sha, reader, writer, first),
    );
    assert!(
        matches!(left, Ok(true)) && right.is_err() || matches!(right, Ok(true)) && left.is_err(),
        "isolated scale duplicate reservation: {left:?}, {right:?}"
    );
    // Retrying the same job after a lost provider reply is never a second POST.
    assert!(
        process(pool, config, &approval, &sha, reader, writer, first)
            .await
            .is_err()
    );
    assert!(process(pool, config, &approval, &sha, reader, writer, second).await?);
    let counts:(i64,i64,i64)=db::query_as("SELECT (SELECT count(*) FROM native_wallet_scale_dispatches WHERE organization_id=$1),(SELECT count(*) FROM native_wallet_scale_resolutions WHERE organization_id=$1),(SELECT count(*) FROM native_wallet_accounts WHERE organization_id=$1)")
        .bind(workspace).fetch_one(pool).await.map_err(|_| "isolated scale canonical counts unavailable")?;
    assert_eq!(counts, (2, 2, 4));
    let pending = db::query_as::<_, Original>(ORIGINALS)
        .bind(parent_id)
        .bind(&approval.workspaces)
        .bind(None::<Uuid>)
        .bind(RECONCILE_LIMIT)
        .fetch_all(pool)
        .await
        .map_err(|_| "isolated scale original queue unavailable")?;
    assert!(pending.is_empty());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_claim_preserves_per_job_original_key_request_and_authority() {
        let key = "04".to_owned() + &"a".repeat(128);
        let mut original = Original {
            job_id: Uuid::new_v4(),
            organization_id: Uuid::new_v4(),
            owner_id: Uuid::new_v4(),
            parent_id: Uuid::new_v4(),
            service_user_id: Uuid::new_v4(),
            approval_id: Uuid::new_v4(),
            approval_sha256: crypto::hash("approval"),
            limit_id: Uuid::new_v4(),
            provider_budget_id: Uuid::new_v4(),
            request_document: "{}".into(),
            request_sha256: crypto::hash("{}"),
            public_key_sha256: crypto::hash(&key),
            registration_sha256: crypto::hash("registration"),
            public_key: key,
        };
        assert!(original_body(&original).is_ok());
        original.request_sha256 = crypto::hash("different");
        assert!(original_body(&original).is_err());
        original.request_sha256 = crypto::hash("{}");
        original.public_key_sha256 = crypto::hash("different");
        assert!(original_body(&original).is_err());
    }
}
