//! Private staging operator fence. Preparation/readback never submit.
//! Separately enabled native-window commands alone forward a device-approved
//! frozen unfunded creation after a committed single-use dispatch claim.
//! No reusable policy/credential, transaction signing or funds authority.
use super::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    id: Uuid,
    enrollment_id: Uuid,
    organization_id: Uuid,
    owner_id: Uuid,
    provider_parent: Uuid,
    parameters: Value,
}
async fn customer_bound(pool: &PgPool, plan: &Plan) -> std::result::Result<bool, &'static str> {
    let attestation: azums_providers::passkey::Attestation = serde_json::from_value(
        plan.parameters["rootUsers"][0]["authenticators"][0]["attestation"].clone(),
    )
    .map_err(|_| "customer public registration invalid")?;
    let original = attestation.registration_json()?;
    db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE id=$1 AND organization_id=$2 AND created_by=$3 AND environment='staging' AND dispatch_attempts=0 AND attestation_sha256=$4 AND expected_origin='https://staging.getazums.com' AND manual_attempt_id=$5 AND manual_parent=$6 AND ((state='awaiting_manual_approval' AND expires_at>clock_timestamp()) OR (state IN ('awaiting_manual_approval','expired') AND turnkey_accepted_registration(native_wallet_enrollments) AND provider_suborganization IS NULL AND provider_wallet IS NULL AND provider_customer_root IS NULL AND provider_activity IS NULL)))")
        .bind(plan.enrollment_id).bind(plan.organization_id).bind(plan.owner_id).bind(crypto::hash(&original)).bind(plan.id).bind(plan.provider_parent)
        .fetch_one(pool).await.map_err(|_| "customer enrollment verification unavailable")
}
async fn inspect_registration(
    pool: &PgPool,
    plan: &Plan,
) -> std::result::Result<Value, &'static str> {
    let attestation: azums_providers::passkey::Attestation = serde_json::from_value(
        plan.parameters["rootUsers"][0]["authenticators"][0]["attestation"].clone(),
    )
    .map_err(|_| "customer public registration invalid")?;
    let sha = crypto::hash(&attestation.registration_json()?);
    let raw: String = db::query_scalar("SELECT json_build_object('original_registration_matches',organization_id=$2 AND created_by=$3 AND attestation_sha256=$4 AND manual_attempt_id=$5 AND manual_parent=$6,'original_enrollment_unexpired',expires_at>clock_timestamp(),'state',state,'provider_dispatch_attempts',dispatch_attempts,'provider_request_submitted',false,'creation_authorized_by_this_check',false)::text FROM native_wallet_enrollments WHERE id=$1 AND environment='staging'")
        .bind(plan.enrollment_id).bind(plan.organization_id).bind(plan.owner_id).bind(sha).bind(plan.id).bind(plan.provider_parent)
        .fetch_one(pool).await.map_err(|_| "original registration inspection unavailable")?;
    serde_json::from_str(&raw).map_err(|_| "registration inspection encoding failed")
}
fn valid_intent(p: &Plan) -> std::result::Result<String, &'static str> {
    let v = &p.parameters;
    if v["subOrganizationName"] != format!("Azums staging control proof {}", p.id)
        || v["rootQuorumThreshold"] != 1
        || [
            "disableEmailRecovery",
            "disableEmailAuth",
            "disableSmsAuth",
            "disableOtpEmailAuth",
        ]
        .iter()
        .any(|k| v[*k] != true)
    {
        return Err("reviewed one-off identity and recovery boundaries required");
    }
    let users = v["rootUsers"]
        .as_array()
        .filter(|u| u.len() == 1)
        .ok_or("one customer root required")?;
    let user = &users[0];
    if user.as_object().is_none_or(|o| {
        o.keys().any(|k| {
            !["userName", "apiKeys", "authenticators", "oauthProviders"].contains(&k.as_str())
        })
    }) {
        return Err("unreviewed customer root parameter");
    }
    if user["apiKeys"] != json!([])
        || user["oauthProviders"] != json!([])
        || user["authenticators"]
            .as_array()
            .is_none_or(|a| a.len() != 1)
    {
        return Err("customer passkey only; no reusable platform authority");
    }
    let authenticator = &user["authenticators"][0];
    let challenge = authenticator["challenge"]
        .as_str()
        .filter(|s| s.len() == 64)
        .ok_or("exact customer challenge required")?;
    let bytes = data_encoding::HEXLOWER
        .decode(challenge.as_bytes())
        .map_err(|_| "canonical customer challenge required")?;
    let attestation: azums_providers::passkey::Attestation =
        serde_json::from_value(authenticator["attestation"].clone())
            .map_err(|_| "customer passkey attestation required")?;
    attestation.validate(
        &data_encoding::BASE64URL_NOPAD.encode(&bytes),
        "https://staging.getazums.com",
    )?;
    let expected_authenticator =
        attestation.root_authenticator(&data_encoding::BASE64URL_NOPAD.encode(&bytes))?;
    if authenticator != &expected_authenticator
        || user
            != &json!({"userName":"Customer wallet owner","apiKeys":[],"authenticators":[expected_authenticator],"oauthProviders":[]})
    {
        return Err("only the original exact customer root and public authenticator are allowed");
    }
    let allowed = [
        "subOrganizationName",
        "rootQuorumThreshold",
        "rootUsers",
        "disableEmailRecovery",
        "disableEmailAuth",
        "disableSmsAuth",
        "disableOtpEmailAuth",
        "wallet",
    ];
    if v.as_object()
        .is_none_or(|o| o.keys().any(|k| !allowed.contains(&k.as_str())))
    {
        return Err("unreviewed creation parameter");
    }
    let accounts = json!([
        {"curve":"CURVE_ED25519","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/501'/0'/0'","addressFormat":"ADDRESS_FORMAT_SOLANA"},
        {"curve":"CURVE_SECP256K1","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/60'/0'/0/0","addressFormat":"ADDRESS_FORMAT_ETHEREUM"}
    ]);
    if v["wallet"] != json!({"walletName":"Customer wallets","accounts":accounts}) {
        return Err("only reviewed Solana and EVM account derivations permitted");
    }
    serde_json::to_string(v).map_err(|_| "intent encoding failed")
}
async fn reserve(pool: &PgPool, id: Uuid, sha: &str) -> std::result::Result<(), &'static str> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "guard storage unavailable")?;
    let changed=db::query("UPDATE turnkey_oneoff_creations g SET state='reserved',dispatch_attempts=1,reserved_at=clock_timestamp() WHERE id=$1 AND intent_sha256=$2 AND state='prepared' AND dispatch_attempts=0 AND closed_at IS NULL AND clock_timestamp()>=armed_at AND clock_timestamp()<expires_at AND turnkey_continuation_dispatch_allowed(g.id) AND EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '30 seconds' AND observed_at<=clock_timestamp()) AND EXISTS(SELECT 1 FROM native_wallet_enrollments e WHERE e.manual_attempt_id=g.id AND e.organization_id=g.organization_id AND e.created_by=g.owner_id AND e.manual_parent=g.provider_parent AND e.dispatch_attempts=0 AND ((e.state='awaiting_manual_approval' AND e.expires_at>clock_timestamp()) OR turnkey_finalization_registration_ready(e)))")
        .bind(id).bind(sha).execute(&mut *tx).await.map_err(|_|"reservation rejected")?.rows_affected();
    if changed != 1 {
        return Err("original allowance consumed, expired or changed; reconcile without retry");
    }
    db::query("INSERT INTO turnkey_oneoff_events(attempt_id,event,evidence_sha256) VALUES($1,'reserved',$2)").bind(id).bind(sha).execute(&mut *tx).await.map_err(|_|"reservation audit unavailable")?;
    tx.commit()
        .await
        .map_err(|_| "reservation outcome uncertain; do not dispatch")
}
pub async fn run(
    pool: &PgPool,
    config: &Config,
    args: Vec<String>,
) -> std::result::Result<(), &'static str> {
    if config.environment != "staging" {
        return Err("one-off operator is staging-only");
    }
    if args
        .first()
        .is_some_and(|s| s.starts_with("native-window-"))
    {
        return super::native_device_window::run(pool, config, &args).await;
    }
    match args.first().map(String::as_str) {
        Some("continuation-reopen-registration") if args.len() == 2 => {
            super::wallet_continuation::reopen_registration(pool, config, Path::new(&args[1])).await
        }
        Some("continuation-replace-preparation") if args.len() == 2 => {
            super::wallet_continuation::replace_preparation(pool, config, Path::new(&args[1])).await
        }
        Some("continuation-authorize") if args.len() == 2 => {
            super::wallet_continuation::authorize(pool, config, Path::new(&args[1])).await
        }
        Some("review-original") if args.len() == 2 => {
            super::wallet_continuation::review_original(pool, config, Path::new(&args[1])).await
        }
        Some("inspect-intent") if args.len() == 2 => {
            let raw = std::fs::read(&args[1]).map_err(|_| "private original intent unavailable")?;
            if raw.len() > 32768 {
                return Err("original intent exceeds bound");
            }
            let plan: Plan = serde_json::from_slice(&raw).map_err(|_| "invalid original intent")?;
            valid_intent(&plan)?;
            println!("{}", inspect_registration(pool, &plan).await?);
            Ok(())
        }
        Some("reconcile") if args.len() == 3 => {
            super::manual_reconciliation::run(pool, config, &args[1], &args[2]).await
        }
        Some("export-intent") if args.len() == 3 => {
            export_intent(pool, config, &args[1], Path::new(&args[2])).await
        }
        Some("watchdog") if args.len() == 1 => super::manual_wallets::watchdog(pool, config).await,
        Some("prepare") if args.len() == 2 => {
            let watchdog:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM turnkey_oneoff_watchdog_ticks WHERE observed_at>clock_timestamp()-interval '30 seconds' AND observed_at<=clock_timestamp())").fetch_one(pool).await.map_err(|_|"watchdog verification unavailable")?;
            if !watchdog
                || std::env::var("AZUMS_ONEOFF_TIMEOUT_WATCHDOG_READY").as_deref() != Ok("true")
            {
                return Err("install and verify the independent timeout watchdog before arming");
            }
            let raw = std::fs::read(&args[1]).map_err(|_| "private reviewed plan unavailable")?;
            if raw.len() > 32768 {
                return Err("reviewed intent exceeds bound");
            }
            let plan: Plan = serde_json::from_slice(&raw).map_err(|_| "invalid reviewed plan")?;
            let document = valid_intent(&plan)?;
            let sha = crypto::hash(&document);
            // Only a customer-session-bound manual enrollment may be armed.
            // The legacy automatic provisioning states cannot satisfy this
            // predicate. Until the manual customer handoff is connected, this
            // operator deliberately refuses live arming.
            if !customer_bound(pool, &plan).await? {
                return Err(
                    "customer-bound manual passkey handoff is not ready; no arming or provider creation permitted",
                );
            }
            let attestation: azums_providers::passkey::Attestation = serde_json::from_value(
                plan.parameters["rootUsers"][0]["authenticators"][0]["attestation"].clone(),
            )
            .map_err(|_| "original customer registration missing")?;
            let registration_sha = crypto::hash(&attestation.registration_json()?);
            // Reject an unactivated/changed continuation before any provider read.
            let pending_continuation = super::wallet_continuation::preflight_intent(
                pool,
                config,
                plan.id,
                &sha,
                &registration_sha,
            )
            .await?;
            let file = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
                .map_err(|_| "read-only provider identity unavailable")?;
            let provider = azums_providers::turnkey::Turnkey::load("staging", Path::new(&file))?;
            provider.validate_platform_identity().await?;
            if provider.organization != plan.provider_parent {
                return Err("parent differs from reviewed plan");
            }
            let parent_config = provider.configs(plan.provider_parent).await?;
            let roots = parent_config
                .pointer("/configs/quorum/userIds")
                .and_then(Value::as_array)
                .filter(|v| v.len() == 1)
                .ok_or("one reviewed parent device owner required")?;
            let provider_root = Uuid::parse_str(roots[0].as_str().ok_or("parent root missing")?)
                .map_err(|_| "invalid parent root")?;
            if provider_root.to_string() != "97c7d707-69c2-4a17-9bca-0e9b5cf67f2e" {
                return Err("original founder provider device owner changed");
            }
            let policies = provider.policies().await?;
            if policies["policies"]
                .as_array()
                .is_none_or(|p| p.iter().any(|p| p["effect"] == "EFFECT_ALLOW"))
            {
                return Err("unresolved delegated policy; no arming permitted");
            }
            let children = provider.suborganization_snapshot().await?;
            let snapshot =
                serde_json::to_string(&children).map_err(|_| "snapshot encoding failed")?;
            let continuation = match pending_continuation {
                Some(pending) => Some(pending.reconcile(pool, &provider).await?),
                None => None,
            };
            let mut tx = pool
                .begin()
                .await
                .map_err(|_| "guard storage unavailable")?;
            let owner:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM organizations o JOIN iam_memberships m ON m.organization_id=o.id JOIN iam_users u ON u.id=m.user_id WHERE o.id=$1 AND o.status='active' AND m.user_id=$2 AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL)").bind(plan.organization_id).bind(plan.owner_id).fetch_one(&mut *tx).await.map_err(|_|"owner verification unavailable")?;
            if !owner {
                return Err("reviewed active owner with verified email and MFA required");
            }
            if let Some(ref approval) = continuation {
                approval.persist(&mut tx).await?;
            }
            db::query("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,expires_at,provider_root) SELECT $1,$2,$3,$4,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',$5,$6,$7,$8::text::jsonb,$9,LEAST(clock_timestamp()+interval '15 minutes',CASE WHEN EXISTS(SELECT 1 FROM turnkey_continuation_intents i WHERE i.candidate_id=$1 AND turnkey_finalization_intent_matches(native_wallet_enrollments,i)) THEN to_timestamp($12::bigint) ELSE expires_at END,COALESCE(to_timestamp($12::bigint),expires_at)),$11 FROM native_wallet_enrollments WHERE id=$10 AND (expires_at>clock_timestamp() OR turnkey_finalization_registration_ready(native_wallet_enrollments))").bind(plan.id).bind(plan.organization_id).bind(plan.owner_id).bind(plan.provider_parent).bind(plan.parameters["subOrganizationName"].as_str()).bind(document).bind(&sha).bind(&snapshot).bind(crypto::hash(&snapshot)).bind(plan.enrollment_id).bind(provider_root).bind(continuation.as_ref().map(|a|a.expires_epoch())).execute(&mut *tx).await.map_err(|_|"one-off target already exists or reviewed intent changed")?;
            db::query("INSERT INTO turnkey_oneoff_events(attempt_id,event,evidence_sha256) VALUES($1,'armed',$2)").bind(plan.id).bind(sha).execute(&mut *tx).await.map_err(|_|"arming audit unavailable")?;
            tx.commit()
                .await
                .map_err(|_| "arming outcome uncertain; inspect original record")?;
            print_status(pool, plan.id).await
        }
        Some("reserve") if args.len() == 3 => {
            let id = Uuid::parse_str(&args[1]).map_err(|_| "valid original attempt required")?;
            reserve(pool, id, &args[2]).await?;
            println!(
                "Original allowance durably reserved. No provider request was submitted; founder device approval is still required."
            );
            Ok(())
        }
        Some("close" | "expire") if args.len() == 2 => {
            let id = Uuid::parse_str(&args[1]).map_err(|_| "valid original attempt required")?;
            let timeout = args[0] == "expire";
            let mut tx = pool
                .begin()
                .await
                .map_err(|_| "guard storage unavailable")?;
            let state:Option<(String,String)>=db::query_as("UPDATE turnkey_oneoff_creations SET state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,closed_at=clock_timestamp(),closure_sha256=intent_sha256 WHERE id=$1 AND state IN ('prepared','reserved') AND (NOT $2 OR clock_timestamp()>=expires_at) RETURNING state,intent_sha256").bind(id).bind(timeout).fetch_optional(&mut *tx).await.map_err(|_|"guard closure unavailable")?;
            if let Some((state, sha)) = state {
                db::query("INSERT INTO turnkey_oneoff_events(attempt_id,event,evidence_sha256) VALUES($1,$2,$3)").bind(id).bind(state).bind(sha).execute(&mut *tx).await.map_err(|_|"closure audit unavailable")?;
            }
            tx.commit().await.map_err(|_| "closure outcome uncertain")?;
            print_status(pool, id).await
        }
        Some("status") if args.len() == 2 => {
            print_status(
                pool,
                Uuid::parse_str(&args[1]).map_err(|_| "valid original attempt required")?,
            )
            .await
        }
        _ => Err(
            "provider-oneoff <prepare file|reserve id intent-sha|close id|expire id|status id|continuation-authorize approval-file|review-original approval-file>",
        ),
    }
}
async fn export_intent(
    pool: &PgPool,
    config: &Config,
    enrollment: &str,
    path: &Path,
) -> std::result::Result<(), &'static str> {
    let id = Uuid::parse_str(enrollment).map_err(|_| "original enrollment id required")?;
    let row=db::query("SELECT * FROM native_wallet_enrollments WHERE id=$1 AND manual_attempt_id IS NOT NULL AND environment='staging' AND state='awaiting_manual_approval' AND expires_at>clock_timestamp() AND dispatch_attempts=0")
        .bind(id).fetch_optional(pool).await.map_err(|_|"original enrollment unavailable")?.ok_or("customer passkey handoff required")?;
    let org: Uuid = row
        .try_get("organization_id")
        .map_err(|_| "organization missing")?;
    let owner: Uuid = row.try_get("created_by").map_err(|_| "owner missing")?;
    let (scope, sha) = super::manual_wallets::target(config, org, owner)
        .ok_or("bounded manual scope unavailable")?;
    if row
        .try_get::<Option<String>, _>("manual_scope_sha256")
        .map_err(|_| "scope missing")?
        .as_deref()
        != Some(&sha)
    {
        return Err("original scope changed");
    }
    let encrypted: Vec<u8> = row
        .try_get("attestation_cipher")
        .map_err(|_| "customer attestation missing")?;
    let bytes = crypto::unseal(
        &config.identity_key,
        &format!("wallet-attestation:{org}:{id}"),
        &encrypted,
    )?;
    let attestation: azums_providers::passkey::Attestation =
        serde_json::from_slice(&bytes).map_err(|_| "customer attestation invalid")?;
    let challenge: String = row.try_get("challenge").map_err(|_| "challenge missing")?;
    attestation.validate(&challenge, &config.browser_origin)?;
    let parameters = json!({"subOrganizationName":format!("Azums staging control proof {}",scope.attempt_id),"rootQuorumThreshold":1,"rootUsers":[{"userName":"Customer wallet owner","apiKeys":[],"authenticators":[attestation.root_authenticator(&challenge)?],"oauthProviders":[]}],"disableEmailRecovery":true,"disableEmailAuth":true,"disableSmsAuth":true,"disableOtpEmailAuth":true,"wallet":{"walletName":"Customer wallets","accounts":[{"curve":"CURVE_ED25519","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/501'/0'/0'","addressFormat":"ADDRESS_FORMAT_SOLANA"},{"curve":"CURVE_SECP256K1","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/60'/0'/0/0","addressFormat":"ADDRESS_FORMAT_ETHEREUM"}]}});
    let plan = Plan {
        id: scope.attempt_id,
        enrollment_id: id,
        organization_id: org,
        owner_id: owner,
        provider_parent: scope.provider_parent,
        parameters,
    };
    let intent = valid_intent(&plan)?;
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|_| "new private intent destination required; do not overwrite original")?;
    file.write_all(&serde_json::to_vec_pretty(&plan).map_err(|_| "intent encoding failed")?)
        .map_err(|_| "intent persistence unavailable")?;
    file.sync_all()
        .map_err(|_| "intent persistence uncertain")?;
    println!(
        "{}",
        json!({"attempt_id":plan.id,"enrollment_id":id,"intent_sha256":crypto::hash(&intent),"provider_permission_granted":false,"provider_request_submitted":false})
    );
    Ok(())
}
async fn print_status(pool: &PgPool, id: Uuid) -> std::result::Result<(), &'static str> {
    let raw:String=db::query_scalar(r#"SELECT jsonb_build_object(
      'id',g.id,'organization_id',g.organization_id,'provider_parent',g.provider_parent,
      'activity_type',g.activity_type,'child_name',g.child_name,'intent_sha256',g.intent_sha256,
      'armed_at_utc',g.armed_at AT TIME ZONE 'UTC','expires_at_utc',g.expires_at AT TIME ZONE 'UTC',
      'expires_at_lagos',g.expires_at AT TIME ZONE 'Africa/Lagos','state',g.state,
      'dispatch_attempts',g.dispatch_attempts,'closed_at',g.closed_at,
      'dispatch_eligible',g.state='prepared' AND g.dispatch_attempts=0 AND g.closed_at IS NULL
          AND clock_timestamp()<g.expires_at AND turnkey_continuation_dispatch_allowed(g.id),
      'new_provider_permission_granted',false,'this_status_command_submits_provider_request',false,
      'reservation_consumed',g.dispatch_attempts=1,
      'continuation',(SELECT jsonb_build_object(
        'authorization_id',a.id,'predecessor_id',a.predecessor_id,'candidate_id',a.candidate_id,
        'organization_id',a.organization_id,'owner_id',a.owner_id,'provider_parent',a.provider_parent,
        'proof_kind',a.proof_kind,'original_state',p.state,'original_dispatch_attempts',p.dispatch_attempts,
        'original_activity_id',a.provider_activity,'original_activity_status',i.evidence_document::jsonb->>'activity_status',
        'predecessor_closed',p.closed_at IS NOT NULL,
        'complete_activity_inventory',i.evidence_document::jsonb->'complete_activity_inventory',
        'complete_child_inventory',i.evidence_document::jsonb->'complete_child_inventory',
        'credential_lookup_empty',i.evidence_document::jsonb->'credential_lookup_empty',
        'all_activity_states_checked',i.evidence_document::jsonb->'all_activity_states_checked',
        'includes_parent_inception_activity',i.evidence_document::jsonb->'includes_parent_inception_activity',
        'provider_date_header',i.evidence_document::jsonb->>'provider_date_header',
        'provider_clock_epoch',i.evidence_document::jsonb->'provider_clock_epoch',
        'dispatcher_audit_sha256',i.evidence_document::jsonb->>'dispatcher_audit_sha256',
        'request_timestamp_upper_bound_ms',i.evidence_document::jsonb->'request_timestamp_upper_bound_ms',
        'original_case_disposition_id',i.evidence_document::jsonb->>'original_case_disposition_id',
        'disposition_approval_sha256',i.evidence_document::jsonb->>'disposition_approval_sha256',
        'evidence_sha256',i.evidence_sha256,'registration_sha256',i.registration_sha256,
        'scope_approval_sha256',a.founder_approval_sha256,'intent_approval_sha256',i.founder_approval_sha256,
        'intent_sha256',i.intent_sha256,'scope_expires_epoch',a.expires_epoch,'intent_expires_epoch',i.expires_epoch,
        'accepted_registration_finalization',i.accepted_registration_finalization,'finalization_issued_epoch',i.issued_epoch,
        'finalization_expires_epoch',i.expires_epoch,'finalization_original_scope_expired',i.issued_epoch>=a.expires_epoch
      ) FROM turnkey_continuation_approvals a JOIN turnkey_continuation_intents i ON i.continuation_id=a.id
        JOIN turnkey_oneoff_creations p ON p.id=a.predecessor_id WHERE a.candidate_id=g.id)
    )::text FROM turnkey_oneoff_creations g WHERE g.id=$1"#).bind(id).fetch_one(pool).await.map_err(|_|"original guard record unavailable")?;
    println!("{raw}");
    Ok(())
}

#[cfg(test)]
pub(super) async fn assert_exported_registration_binding(state: &IdentityState, enrollment: Uuid) {
    #[track_caller]
    fn need<T, E>(value: std::result::Result<T, E>) -> T {
        value.unwrap_or_else(|_| panic!("isolated exported registration binding"))
    }
    let file = std::env::temp_dir().join(format!(
        "azums-public-wallet-export-{}.json",
        Uuid::new_v4()
    ));
    need(export_intent(&state.pool, &state.config, &enrollment.to_string(), &file).await);
    let mut plan: Plan = need(serde_json::from_slice(&need(std::fs::read(&file))));
    need(valid_intent(&plan));
    assert!(
        need(customer_bound(&state.pool, &plan).await),
        "the actual exported intent must bind the accepted customer registration"
    );
    let checked = need(inspect_registration(&state.pool, &plan).await);
    assert_eq!(checked["original_registration_matches"], true);
    assert_eq!(checked["creation_authorized_by_this_check"], false);
    let original = plan.parameters.clone();
    plan.parameters["rootUsers"][0]["authenticators"][0]["attestation"]["credentialId"] =
        json!(data_encoding::BASE64URL_NOPAD.encode(&[6u8; 32]));
    assert!(
        !need(customer_bound(&state.pool, &plan).await),
        "another public credential cannot reuse the customer binding"
    );
    plan.parameters = original;
    let parent = plan.provider_parent;
    plan.provider_parent = Uuid::new_v4();
    assert!(
        !need(customer_bound(&state.pool, &plan).await),
        "another provider parent is rejected"
    );
    plan.provider_parent = parent;
    let owner = plan.owner_id;
    plan.owner_id = Uuid::new_v4();
    assert!(
        !need(customer_bound(&state.pool, &plan).await),
        "another customer owner is rejected"
    );
    plan.owner_id = owner;
    assert!(need(customer_bound(&state.pool, &plan).await));
    let count: i64 = need(
        db::query_scalar("SELECT count(*) FROM turnkey_oneoff_creations WHERE id=$1")
            .bind(plan.id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(
        count, 0,
        "export and binding validation cannot arm or submit a provider creation"
    );
    need(std::fs::remove_file(file));
}

#[cfg(test)]
pub(super) async fn assert_guard_boundaries(pool: &PgPool, org: Uuid, owner: Uuid) {
    #[track_caller]
    fn need<T, E>(r: std::result::Result<T, E>) -> T {
        match r {
            Ok(v) => v,
            Err(_) => panic!("one-off storage boundary failed"),
        }
    }
    let id = Uuid::new_v4();
    let parent = Uuid::new_v4();
    let sha = crypto::hash("isolated intent");
    need(
        db::query("INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES($1)")
            .bind(Uuid::new_v4())
            .execute(pool)
            .await,
    );
    need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,manual_attempt_id,manual_parent,manual_scope_sha256,credential_id,attestation_sha256,attestation_cipher) VALUES($1,$2,$3,'staging',$4,$5,$5,'isolated-challenge','https://staging.getazums.com','awaiting_manual_approval',$6,$7,$5,$4,$5,$8)").bind(Uuid::new_v4()).bind(org).bind(owner).bind(id.to_string()).bind(&sha).bind(id).bind(parent).bind(vec![1u8]).execute(pool).await);
    need(db::query("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at) SELECT $1,$2,$3,$4,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',$5,'{}',$6,'[]',$6,stamp,stamp+interval '15 minutes' FROM (SELECT clock_timestamp() AS stamp) instant").bind(id).bind(org).bind(owner).bind(parent).bind(format!("Isolated one-off {id}")).bind(&sha).execute(pool).await);
    assert!(
        reserve(pool, id, &crypto::hash("changed intent"))
            .await
            .is_err()
    );
    let (a, b) = tokio::join!(reserve(pool, id, &sha), reserve(pool, id, &sha));
    assert_eq!(
        usize::from(a.is_ok()) + usize::from(b.is_ok()),
        1,
        "concurrent operators consume one original reservation"
    );
    let attempts: i32 = need(
        db::query_scalar("SELECT dispatch_attempts FROM turnkey_oneoff_creations WHERE id=$1")
            .bind(id)
            .fetch_one(pool)
            .await,
    );
    assert_eq!(attempts, 1);
    assert!(db::query("UPDATE turnkey_oneoff_creations SET dispatch_attempts=0,state='prepared',reserved_at=NULL WHERE id=$1").bind(id).execute(pool).await.is_err());
    assert!(
        db::query("UPDATE turnkey_oneoff_creations SET organization_id=$2 WHERE id=$1")
            .bind(id)
            .bind(Uuid::new_v4())
            .execute(pool)
            .await
            .is_err()
    );
    assert!(db::query("UPDATE turnkey_oneoff_creations SET expires_at=expires_at+interval '1 minute' WHERE id=$1").bind(id).execute(pool).await.is_err());
    assert!(db::query("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,expires_at) SELECT $2,organization_id,owner_id,provider_parent,activity_type,$3,intent_document,intent_sha256,before_child_ids,before_sha256,expires_at FROM turnkey_oneoff_creations WHERE id=$1").bind(id).bind(Uuid::new_v4()).bind("Duplicate forbidden").execute(pool).await.is_err());
    need(db::query("UPDATE turnkey_oneoff_creations SET state='unknown',closed_at=clock_timestamp(),closure_sha256=intent_sha256 WHERE id=$1").bind(id).execute(pool).await);
    assert!(
        reserve(pool, id, &sha).await.is_err(),
        "uncertain provider outcome never creates retry permission"
    );
    assert!(
        db::query("DELETE FROM turnkey_oneoff_creations WHERE id=$1")
            .bind(id)
            .execute(pool)
            .await
            .is_err()
    );
    assert!(
        db::query("DELETE FROM turnkey_oneoff_events WHERE attempt_id=$1")
            .bind(id)
            .execute(pool)
            .await
            .is_err()
    );
    let second_org = Uuid::new_v4();
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated expired one-off')")
            .bind(second_org)
            .execute(pool)
            .await,
    );
    let expired = Uuid::new_v4();
    need(db::query("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at) VALUES($1,$2,$3,$4,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',$5,'{}',$6,'[]',$6,statement_timestamp()-interval '16 minutes',statement_timestamp()-interval '1 minute')").bind(expired).bind(second_org).bind(owner).bind(parent).bind(format!("Expired {expired}")).bind(&sha).execute(pool).await);
    assert!(
        reserve(pool, expired, &sha).await.is_err(),
        "deadline denies dispatch even before cleanup runs"
    );
}
