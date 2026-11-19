//! Private staging operator fence. This module cannot create a Turnkey policy,
//! credential, wallet, activity, signature or transaction. Device submission is
//! separate and must consume the original reservation first.
use super::*;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    id: Uuid,
    enrollment_id: Uuid,
    organization_id: Uuid,
    owner_id: Uuid,
    provider_parent: Uuid,
    parameters: Value,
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
    let changed=db::query("UPDATE turnkey_oneoff_creations SET state='reserved',dispatch_attempts=1,reserved_at=clock_timestamp() WHERE id=$1 AND intent_sha256=$2 AND state='prepared' AND dispatch_attempts=0 AND closed_at IS NULL AND clock_timestamp()>=armed_at AND clock_timestamp()<expires_at")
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
    match args.first().map(String::as_str) {
        Some("prepare") if args.len() == 2 => {
            if std::env::var("AZUMS_ONEOFF_TIMEOUT_WATCHDOG_READY").as_deref() != Ok("true") {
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
            let attestation = serde_json::to_string(
                &plan.parameters["rootUsers"][0]["authenticators"][0]["attestation"],
            )
            .map_err(|_| "customer attestation encoding failed")?;
            let customer_bound: bool = db::query_scalar("SELECT EXISTS(SELECT 1 FROM native_wallet_enrollments WHERE id=$1 AND organization_id=$2 AND created_by=$3 AND environment='staging' AND state='awaiting_manual_approval' AND dispatch_attempts=0 AND attestation_sha256=$4 AND expected_origin='https://staging.getazums.com' AND expires_at>now())")
                .bind(plan.enrollment_id).bind(plan.organization_id).bind(plan.owner_id).bind(crypto::hash(&attestation)).fetch_one(pool).await.map_err(|_| "customer enrollment verification unavailable")?;
            if !customer_bound {
                return Err(
                    "customer-bound manual passkey handoff is not ready; no arming or provider creation permitted",
                );
            }
            let file = std::env::var("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
                .map_err(|_| "read-only provider identity unavailable")?;
            let provider = azums_providers::turnkey::Turnkey::load("staging", Path::new(&file))?;
            provider.validate_platform_identity().await?;
            if provider.organization != plan.provider_parent {
                return Err("parent differs from reviewed plan");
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
            let mut tx = pool
                .begin()
                .await
                .map_err(|_| "guard storage unavailable")?;
            let owner:bool=db::query_scalar("SELECT EXISTS(SELECT 1 FROM organizations o JOIN iam_memberships m ON m.organization_id=o.id JOIN iam_users u ON u.id=m.user_id WHERE o.id=$1 AND o.status='active' AND m.user_id=$2 AND m.active AND m.role='owner' AND u.email_verified AND u.mfa_cipher IS NOT NULL)").bind(plan.organization_id).bind(plan.owner_id).fetch_one(&mut *tx).await.map_err(|_|"owner verification unavailable")?;
            if !owner {
                return Err("reviewed active owner with verified email and MFA required");
            }
            db::query("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,expires_at) VALUES($1,$2,$3,$4,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',$5,$6,$7,$8::text::jsonb,$9,clock_timestamp()+interval '15 minutes')").bind(plan.id).bind(plan.organization_id).bind(plan.owner_id).bind(plan.provider_parent).bind(plan.parameters["subOrganizationName"].as_str()).bind(document).bind(&sha).bind(&snapshot).bind(crypto::hash(&snapshot)).execute(&mut *tx).await.map_err(|_|"one-off target already exists or reviewed intent changed")?;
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
        _ => {
            Err("provider-oneoff <prepare file|reserve id intent-sha|close id|expire id|status id>")
        }
    }
}
async fn print_status(pool: &PgPool, id: Uuid) -> std::result::Result<(), &'static str> {
    let raw:String=db::query_scalar("SELECT jsonb_build_object('id',id,'organization_id',organization_id,'provider_parent',provider_parent,'activity_type',activity_type,'child_name',child_name,'intent_sha256',intent_sha256,'armed_at_utc',armed_at AT TIME ZONE 'UTC','expires_at_utc',expires_at AT TIME ZONE 'UTC','expires_at_lagos',(expires_at AT TIME ZONE 'Africa/Lagos'),'state',state,'dispatch_attempts',dispatch_attempts,'closed_at',closed_at,'dispatch_eligible',state='prepared' AND dispatch_attempts=0 AND closed_at IS NULL AND clock_timestamp()<expires_at,'new_provider_permission_granted',false,'provider_creation_submitted_by_operator',false)::text FROM turnkey_oneoff_creations WHERE id=$1").bind(id).fetch_one(pool).await.map_err(|_|"original guard record unavailable")?;
    println!("{raw}");
    Ok(())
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
    need(db::query("INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,expires_at) VALUES($1,$2,$3,$4,'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8',$5,'{}',$6,'[]',$6,clock_timestamp()+interval '15 minutes')").bind(id).bind(org).bind(owner).bind(parent).bind(format!("Isolated one-off {id}")).bind(&sha).execute(pool).await);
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
