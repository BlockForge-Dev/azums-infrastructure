//! Separate ordinary service startup from schema and wallet-review authority.
use super::*;

#[derive(Clone, Copy)]
pub enum Access {
    Runtime,
    WalletOperator,
    WalletProvisioner,
}
const WALLET_PROVISIONER: &str = "azums_staging_wallet_provisioner";
const PROVISIONER_TABLES: [&str; 4] = [
    "native_browser_provisioner_dispatches",
    "native_browser_provisioner_resolutions",
    "native_wallet_scale_dispatches",
    "native_wallet_scale_resolutions",
];
fn roles(
    environment: &str,
) -> Result<(&'static str, &'static str, &'static str, &'static str), &'static str> {
    match environment {
        "staging" => Ok((
            "azums_staging_runtime",
            "azums_staging_wallet_operator",
            "azums_staging_migrator",
            "azums_staging_owner",
        )),
        "production" => Ok((
            "azums_production_runtime",
            "azums_production_wallet_operator",
            "azums_production_migrator",
            "azums_production_owner",
        )),
        _ => Err("separate database authority requires a real-service environment"),
    }
}
fn checked_journal(rows: &[(i64, bool, Vec<u8>)]) -> Result<(), &'static str> {
    let expected = super::migrator();
    if rows.len() != expected.migrations.len() {
        return Err("database schema revision requires explicit migration review");
    }
    for ((version, success, checksum), migration) in rows.iter().zip(expected.migrations.iter()) {
        if !success
            || *version != migration.version
            || checksum.as_slice() != migration.checksum.as_ref()
        {
            return Err(
                "database schema checksum or successful revision does not match this release",
            );
        }
    }
    Ok(())
}
pub async fn verify_schema(pool: &PgPool, environment: &str) -> Result<(), &'static str> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "schema verification unavailable")?;
    sqlx::query("SET TRANSACTION READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(|_| "read-only schema verification unavailable")?;
    let rows: Vec<(i64, bool, Vec<u8>)> = sqlx::query_as(
        "SELECT version,success,checksum FROM public._sqlx_migrations ORDER BY version",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| "migration journal unavailable; run the explicit migrator")?;
    checked_journal(&rows)?;
    let bound: String =
        sqlx::query_scalar("SELECT environment FROM public.azums_environment WHERE singleton=true")
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| "environment binding unavailable")?;
    if bound != environment {
        return Err("database belongs to a different environment");
    }
    tx.commit()
        .await
        .map_err(|_| "schema verification incomplete")?;
    Ok(())
}
async fn verify_access(
    pool: &PgPool,
    environment: &str,
    access: Access,
) -> Result<(), &'static str> {
    let (runtime, operator, migrator, owner) = roles(environment)?;
    let expected = match access {
        Access::Runtime => runtime,
        Access::WalletOperator => operator,
        Access::WalletProvisioner if environment == "staging" => WALLET_PROVISIONER,
        Access::WalletProvisioner => return Err("wallet provisioner is staging-only"),
    };
    let safe:bool=sqlx::query_scalar(r#"SELECT current_user=$1 AND session_user=$1
      AND NOT (r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR r.rolinherit)
      AND NOT pg_catalog.pg_has_role(current_user,$2,'MEMBER')
      AND NOT pg_catalog.pg_has_role(current_user,$3,'MEMBER')
      AND NOT pg_catalog.has_schema_privilege(current_user,'public','CREATE')
      AND NOT pg_catalog.has_database_privilege(current_user,current_database(),'CREATE')
      AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_auth_members m WHERE m.member=r.oid)
      AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relowner=r.oid)
      AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.proowner=r.oid)
      AND NOT EXISTS(SELECT 1 FROM pg_catalog.pg_proc p JOIN pg_catalog.pg_namespace n ON n.oid=p.pronamespace WHERE n.nspname='public' AND p.prosecdef AND pg_catalog.has_function_privilege(current_user,p.oid,'EXECUTE'))
      FROM pg_catalog.pg_roles r WHERE r.rolname=current_user"#).bind(expected).bind(owner).bind(migrator).fetch_one(pool).await.map_err(|_|"database authority verification unavailable")?;
    if !safe {
        return Err(
            "database principal must have separate bounded service or wallet-operator authority",
        );
    }
    if matches!(access, Access::WalletProvisioner) {
        return verify_provisioner_access(pool).await;
    }
    // Older deployments need not have provisioner roles/tables yet. If either
    // exists, ordinary runtime/operator credentials must not gain that authority.
    let isolated: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS(SELECT 1 FROM pg_catalog.pg_roles r WHERE r.rolname=$1 AND pg_catalog.pg_has_role(current_user,r.oid,'MEMBER'))",
    )
    .bind(WALLET_PROVISIONER)
    .fetch_one(pool)
    .await
    .map_err(|_| "wallet provisioner role isolation unavailable")?;
    if !isolated {
        return Err("ordinary runtime and wallet operator cannot assume provisioner authority");
    }
    for table in PROVISIONER_TABLES {
        let denied: bool = sqlx::query_scalar(
            "SELECT c.oid IS NULL OR NOT (pg_catalog.has_table_privilege(current_user,c.oid,'INSERT') OR pg_catalog.has_any_column_privilege(current_user,c.oid,'INSERT') OR pg_catalog.has_table_privilege(current_user,c.oid,'UPDATE') OR pg_catalog.has_any_column_privilege(current_user,c.oid,'UPDATE') OR pg_catalog.has_table_privilege(current_user,c.oid,'DELETE') OR pg_catalog.has_table_privilege(current_user,c.oid,'TRUNCATE') OR pg_catalog.has_table_privilege(current_user,c.oid,'TRIGGER')) FROM (SELECT pg_catalog.to_regclass($1)::oid AS oid)c",
        )
        .bind(format!("public.{table}"))
        .fetch_one(pool)
        .await
        .map_err(|_| "wallet provisioner table isolation unavailable")?;
        if !denied {
            return Err("ordinary runtime and wallet operator cannot write provisioner history");
        }
    }
    for table in [
        "turnkey_original_case_dispositions",
        "turnkey_continuation_approvals",
        "turnkey_continuation_intents",
        "turnkey_preparation_abandonments",
        "turnkey_registration_reopens",
        "turnkey_device_request_dispositions",
        "turnkey_native_provider_replies",
        "turnkey_native_unused_preparation_reviews",
        "turnkey_native_setup_sessions",
        "turnkey_native_setup_preparations",
        "native_browser_oneoff_replies",
        "native_browser_oneoff_resolutions",
    ] {
        let deny:bool=sqlx::query_scalar("SELECT NOT (pg_catalog.has_table_privilege(current_user,$1,'UPDATE') OR pg_catalog.has_table_privilege(current_user,$1,'DELETE') OR pg_catalog.has_table_privilege(current_user,$1,'TRUNCATE') OR pg_catalog.has_table_privilege(current_user,$1,'TRIGGER') OR ($2 AND pg_catalog.has_table_privilege(current_user,$1,'INSERT')))")
            .bind(format!("public.{table}")).bind(matches!(access,Access::Runtime)).fetch_one(pool).await.map_err(|_|"operator table authority unavailable")?;
        if !deny {
            return Err(
                "ordinary services cannot write operator reviews; operator history cannot be rewritten",
            );
        }
    }
    let browser_safe:bool=sqlx::query_scalar("SELECT NOT (pg_catalog.has_table_privilege(current_user,'public.native_browser_oneoff_scopes','DELETE') OR pg_catalog.has_table_privilege(current_user,'public.native_browser_oneoff_scopes','TRUNCATE') OR pg_catalog.has_table_privilege(current_user,'public.native_browser_oneoff_scopes','TRIGGER') OR ($1 AND (pg_catalog.has_table_privilege(current_user,'public.native_browser_oneoff_scopes','INSERT') OR pg_catalog.has_any_column_privilege(current_user,'public.native_browser_oneoff_scopes','UPDATE'))))")
        .bind(matches!(access,Access::Runtime)).fetch_one(pool).await.map_err(|_|"browser oneoff role verification unavailable")?;
    if !browser_safe {
        return Err("ordinary services cannot arm, dispatch or alter browser oneoff scopes");
    }
    let native_safe:bool=sqlx::query_scalar("SELECT NOT (pg_catalog.has_table_privilege(current_user,'public.turnkey_native_device_windows','DELETE') OR pg_catalog.has_table_privilege(current_user,'public.turnkey_native_device_windows','TRUNCATE') OR pg_catalog.has_table_privilege(current_user,'public.turnkey_native_device_windows','TRIGGER') OR ($1 AND pg_catalog.has_table_privilege(current_user,'public.turnkey_native_device_windows','INSERT')))")
        .bind(matches!(access,Access::Runtime)).fetch_one(pool).await.map_err(|_|"native window role verification unavailable")?;
    if !native_safe {
        return Err("native window history requires bounded separate authority");
    }
    if matches!(access, Access::Runtime) {
        for column in [
            "id",
            "attempt_id",
            "disposition_id",
            "enrollment_id",
            "organization_id",
            "owner_id",
            "provider_parent",
            "native_origin",
            "intent_sha256",
            "registration_sha256",
            "root_credential_sha256",
            "transport_evidence_sha256",
            "founder_decision_sha256",
            "request_document",
            "request_sha256",
            "issued_epoch",
            "expires_epoch",
            "dispatch_attempts",
            "reserved_at",
            "dispatch_started_at",
            "provider_activity",
            "created_at",
        ] {
            let denied:bool=sqlx::query_scalar("SELECT NOT pg_catalog.has_column_privilege(current_user,'public.turnkey_native_device_windows',$1,'UPDATE')").bind(column).fetch_one(pool).await.map_err(|_|"native runtime column authority unavailable")?;
            if !denied {
                return Err("ordinary services cannot arm or dispatch a native device window");
            }
        }
    }
    if matches!(access, Access::Runtime) {
        let denied:bool=sqlx::query_scalar("SELECT NOT pg_catalog.pg_has_role(current_user,$1,'MEMBER')
            AND NOT (pg_catalog.has_table_privilege(current_user,'public._sqlx_migrations','INSERT') OR pg_catalog.has_table_privilege(current_user,'public._sqlx_migrations','UPDATE') OR pg_catalog.has_table_privilege(current_user,'public._sqlx_migrations','DELETE') OR pg_catalog.has_table_privilege(current_user,'public._sqlx_migrations','TRUNCATE'))")
            .bind(operator).fetch_one(pool).await.map_err(|_|"runtime authority unavailable")?;
        if !denied {
            return Err("runtime cannot assume operator or migration authority");
        }
    }
    Ok(())
}

async fn verify_provisioner_access(pool: &PgPool) -> Result<(), &'static str> {
    // Require all reads used by the guarded canonical workflow, rather than
    // allowing a misconfigured principal to dispatch before discovering a gap.
    for table in [
        "_sqlx_migrations",
        "azums_environment",
        "organizations",
        "organization_financial_admission",
        "native_wallet_enrollments",
        "native_browser_wallet_registrations",
        "native_wallet_accounts",
        "turnkey_oneoff_creations",
        "native_browser_oneoff_scopes",
        "native_browser_oneoff_resolutions",
        "native_browser_provisioner_dispatches",
        "native_browser_provisioner_resolutions",
        "native_wallet_scale_limits",
        "native_wallet_scale_provider_budgets",
        "native_wallet_scale_batches",
        "native_wallet_scale_jobs",
        "native_wallet_scale_dispatches",
        "native_wallet_scale_resolutions",
    ] {
        let readable: bool = sqlx::query_scalar(
            "SELECT COALESCE(pg_catalog.has_table_privilege(current_user,pg_catalog.to_regclass($1),'SELECT'),false)",
        )
        .bind(format!("public.{table}"))
        .fetch_one(pool)
        .await
        .map_err(|_| "wallet provisioner read authority unavailable")?;
        if !readable {
            return Err("wallet provisioner requires exact canonical read grants");
        }
    }
    for (table, required) in [
        ("iam_users", &["id", "email_verified", "mfa_cipher"][..]),
        (
            "iam_memberships",
            &["organization_id", "user_id", "role", "active"][..],
        ),
    ] {
        let reads: Vec<(String, bool)> = sqlx::query_as(
            "SELECT a.attname::text,pg_catalog.has_column_privilege(current_user,c.oid,a.attnum,'SELECT') FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid WHERE n.nspname='public' AND c.relname=$1 AND a.attnum>0 AND NOT a.attisdropped",
        )
        .bind(table)
        .fetch_all(pool)
        .await
        .map_err(|_| "wallet provisioner IAM read authority unavailable")?;
        if reads.is_empty()
            || reads
                .iter()
                .any(|(column, granted)| *granted != required.contains(&column.as_str()))
            || required.iter().any(|column| {
                !reads
                    .iter()
                    .any(|(actual, granted)| actual.as_str() == *column && *granted)
            })
        {
            return Err("wallet provisioner requires exact limited IAM column reads");
        }
    }
    // Legacy reconciliation and paid-plan checks need bounded reads.
    // Exact columns exclude authorization material and buyer details.
    for (table, required) in [
        ("native_browser_oneoff_replies", &["scope_id"][..]),
        (
            "turnkey_native_device_windows",
            &["attempt_id", "expires_epoch", "closed_at"][..],
        ),
        (
            "turnkey_native_setup_sessions",
            &["id", "attempt_id", "expires_epoch"][..],
        ),
        (
            "turnkey_native_setup_preparations",
            &["session_id", "expires_epoch"][..],
        ),
        (
            "commercial_checkouts",
            &["id", "organization_id", "environment"][..],
        ),
        (
            "commercial_access_grants",
            &[
                "id",
                "organization_id",
                "valid_from",
                "valid_until",
                "plan_document",
                "plan_sha256",
                "receipt_id",
            ][..],
        ),
    ] {
        let reads: Vec<(String, bool)> = sqlx::query_as(
            "SELECT a.attname::text,pg_catalog.has_column_privilege(current_user,c.oid,a.attnum,'SELECT') FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid WHERE n.nspname='public' AND c.relname=$1 AND a.attnum>0 AND NOT a.attisdropped",
        )
        .bind(table)
        .fetch_all(pool)
        .await
        .map_err(|_| "wallet provisioner restricted read authority unavailable")?;
        if reads.is_empty()
            || reads
                .iter()
                .any(|(column, granted)| *granted != required.contains(&column.as_str()))
            || required.iter().any(|column| {
                !reads
                    .iter()
                    .any(|(actual, granted)| actual.as_str() == *column && *granted)
            })
        {
            return Err("wallet provisioner requires exact restricted column reads");
        }
    }
    for table in [
        "native_browser_provisioner_dispatches",
        "native_browser_provisioner_resolutions",
        "native_wallet_scale_dispatches",
        "native_wallet_scale_resolutions",
        "native_wallet_accounts",
    ] {
        let insertable: bool = sqlx::query_scalar(
            "SELECT COALESCE(pg_catalog.has_table_privilege(current_user,pg_catalog.to_regclass($1),'INSERT'),false)",
        )
        .bind(format!("public.{table}"))
        .fetch_one(pool)
        .await
        .map_err(|_| "wallet provisioner append authority unavailable")?;
        if !insertable {
            return Err("wallet provisioner requires exact append-only grants");
        }
    }
    // Every UPDATE capability is column-scoped. This also denies sidecar
    // rewrites, old manual/native approvals, migration writes and all unrelated
    // financial tables, including accidental column-only INSERT/UPDATE grants.
    let writes: Vec<(String, bool, bool, bool, bool, bool)> = sqlx::query_as(
        "SELECT c.relname::text,(pg_catalog.has_table_privilege(current_user,c.oid,'INSERT') OR pg_catalog.has_any_column_privilege(current_user,c.oid,'INSERT')),(pg_catalog.has_table_privilege(current_user,c.oid,'UPDATE') OR pg_catalog.has_any_column_privilege(current_user,c.oid,'UPDATE')),pg_catalog.has_table_privilege(current_user,c.oid,'DELETE'),pg_catalog.has_table_privilege(current_user,c.oid,'TRUNCATE'),pg_catalog.has_table_privilege(current_user,c.oid,'TRIGGER') FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname='public' AND c.relkind IN ('r','p','v','m','f')",
    )
    .fetch_all(pool)
    .await
    .map_err(|_| "wallet provisioner write inventory unavailable")?;
    for (table, insert, update, delete, truncate, trigger) in writes {
        if delete || truncate || trigger {
            return Err("wallet provisioner cannot delete, truncate or alter table triggers");
        }
        let can_insert = PROVISIONER_TABLES.contains(&table.as_str())
            || matches!(
                table.as_str(),
                "native_wallet_accounts" | "native_wallet_polling"
            );
        let can_update = matches!(
            table.as_str(),
            "organizations" | "native_wallet_enrollments"
        );
        if (insert && !can_insert) || (update && !can_update) {
            return Err("wallet provisioner cannot write manual approvals or unrelated records");
        }
    }
    for (table, columns) in [
        ("organizations", &["id"][..]),
        (
            "native_wallet_enrollments",
            &[
                "id",
                "state",
                "provider_suborganization",
                "provider_wallet",
                "provider_customer_root",
                "provider_activity",
                "last_code",
                "updated_at",
            ][..],
        ),
    ] {
        let updates: Vec<(String, bool)> = sqlx::query_as(
            "SELECT a.attname::text,pg_catalog.has_column_privilege(current_user,c.oid,a.attnum,'UPDATE') FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid WHERE n.nspname='public' AND c.relname=$1 AND a.attnum>0 AND NOT a.attisdropped",
        )
        .bind(table)
        .fetch_all(pool)
        .await
        .map_err(|_| "wallet provisioner canonical update authority unavailable")?;
        if updates.is_empty()
            || updates
                .iter()
                .any(|(column, granted)| *granted != columns.contains(&column.as_str()))
            || columns.iter().any(|column| {
                !updates
                    .iter()
                    .any(|(actual, granted)| actual.as_str() == *column && *granted)
            })
        {
            return Err("wallet provisioner requires exact canonical column update grants");
        }
    }
    // The canonical account AFTER INSERT trigger schedules observation by
    // inserting these two fields only. It must not grant polling leases or
    // permit the provisioner to modify observation state.
    let polling_inserts: Vec<(String, bool)> = sqlx::query_as(
        "SELECT a.attname::text,pg_catalog.has_column_privilege(current_user,c.oid,a.attnum,'INSERT') FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace JOIN pg_catalog.pg_attribute a ON a.attrelid=c.oid WHERE n.nspname='public' AND c.relname='native_wallet_polling' AND a.attnum>0 AND NOT a.attisdropped",
    )
    .fetch_all(pool)
    .await
    .map_err(|_| "wallet provisioner canonical observation scheduling unavailable")?;
    let polling_columns = ["organization_id", "wallet_id"];
    if polling_inserts.is_empty()
        || polling_inserts
            .iter()
            .any(|(column, granted)| *granted != polling_columns.contains(&column.as_str()))
        || polling_columns.iter().any(|column| {
            !polling_inserts
                .iter()
                .any(|(actual, granted)| actual.as_str() == *column && *granted)
        })
    {
        return Err("wallet provisioner requires exact observation scheduling column grants");
    }
    Ok(())
}
pub(super) async fn connect(config: &Config, access: Access) -> Result<PgPool, &'static str> {
    let pool = PgPoolOptions::new()
        .max_connections(if matches!(access, Access::WalletProvisioner) {
            2
        } else {
            8
        })
        .acquire_timeout(Duration::from_secs(2))
        .connect(&config.database_url)
        .await
        .map_err(|_| "database connection failed")?;
    let checked=async {
        if config.real_service() {
            verify_schema(&pool,&config.environment).await?;
            verify_access(&pool,&config.environment,access).await?;
        } else {
            if !matches!(access,Access::Runtime){return Err("private wallet authority requires staging configuration");}
            super::migrator().run(&pool).await.map_err(|_|"database migration failed")?;
            sqlx::query("INSERT INTO public.azums_environment(singleton,environment) VALUES(true,$1) ON CONFLICT DO NOTHING")
                .bind(&config.environment).execute(&pool).await.map_err(|_|"environment binding failed")?;
            verify_schema(&pool,&config.environment).await?;
        }
        Ok(())
    }.await;
    if let Err(error) = checked {
        pool.close().await;
        return Err(error);
    }
    Ok(pool)
}
pub async fn connect_wallet_operator(config: &Config) -> Result<PgPool, &'static str> {
    if config.environment != "staging" {
        return Err("wallet operator is staging-only");
    }
    connect(config, Access::WalletOperator).await
}
pub async fn connect_wallet_provisioner(config: &Config) -> Result<PgPool, &'static str> {
    if config.environment != "staging" {
        return Err("wallet provisioner is staging-only");
    }
    connect(config, Access::WalletProvisioner).await
}
pub async fn migrate(config: &Config) -> Result<(), &'static str> {
    let (_, _, migrator, owner) = roles(&config.environment)?;
    let pool=PgPoolOptions::new().max_connections(1).acquire_timeout(Duration::from_secs(2))
        .after_connect(move |conn,_|Box::pin(async move {
            let safe:bool=sqlx::query_scalar("SELECT current_user=$1 AND session_user=$1 AND NOT (r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR r.rolinherit) AND pg_catalog.pg_has_role(current_user,$2,'MEMBER') FROM pg_catalog.pg_roles r WHERE r.rolname=current_user")
                .bind(migrator).bind(owner).fetch_one(&mut *conn).await?;
            if !safe {return Err(sqlx_core::error::Error::Protocol("explicit restricted migration principal required".into()));}
            let role=match owner {"azums_staging_owner"=>"SET ROLE azums_staging_owner",_=>"SET ROLE azums_production_owner"};
            sqlx::query(role).execute(&mut *conn).await?;
            sqlx::query("SET search_path TO public,pg_catalog").execute(&mut *conn).await?;Ok(())
        })).connect(&config.database_url).await.map_err(|_|"migration principal connection failed")?;
    let result=async {
        let exists:bool=sqlx::query_scalar("SELECT pg_catalog.to_regclass('public.azums_environment') IS NOT NULL").fetch_one(&pool).await.map_err(|_|"environment preflight unavailable")?;
        if exists {
            let bound:Option<String>=sqlx::query_scalar("SELECT environment FROM public.azums_environment WHERE singleton=true").fetch_optional(&pool).await.map_err(|_|"environment preflight unavailable")?;
            if bound.as_deref().is_some_and(|e|e!=config.environment){return Err("database belongs to a different environment");}
        }
        super::migrator().run(&pool).await.map_err(|_|"explicit migration failed; inspect retained migration journal")?;
        sqlx::query("INSERT INTO public.azums_environment(singleton,environment) VALUES(true,$1) ON CONFLICT DO NOTHING").bind(&config.environment).execute(&pool).await.map_err(|_|"environment binding failed")?;
        verify_schema(&pool,&config.environment).await
    }.await;
    pool.close().await;
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    fn journal() -> Vec<(i64, bool, Vec<u8>)> {
        super::super::migrator()
            .migrations
            .iter()
            .map(|m| (m.version, true, m.checksum.to_vec()))
            .collect()
    }
    #[test]
    fn exact_successful_schema_is_read_only_verifiable() {
        assert!(checked_journal(&journal()).is_ok());
    }
    #[test]
    fn missing_unknown_dirty_reordered_and_changed_checksums_fail_closed() {
        let good = journal();
        let mut variants = Vec::new();
        let mut missing = good.clone();
        missing.pop();
        variants.push(missing);
        let mut extra = good.clone();
        extra.push((999, true, vec![0; 48]));
        variants.push(extra);
        let mut dirty = good.clone();
        dirty[0].1 = false;
        variants.push(dirty);
        let mut changed = good.clone();
        changed[0].2[0] ^= 1;
        variants.push(changed);
        let mut reordered = good;
        reordered.swap(0, 1);
        variants.push(reordered);
        for rows in variants {
            assert!(checked_journal(&rows).is_err());
        }
    }
    #[test]
    fn deployment_principals_are_fixed_and_distinct() {
        for env in ["staging", "production"] {
            let (a, b, c, d) = roles(env).unwrap_or_else(|_| panic!("fixture"));
            assert_eq!(std::collections::BTreeSet::from([a, b, c, d]).len(), 4);
        }
        assert!(roles("local").is_err());
        assert!(roles("staging; SET ROLE postgres").is_err());
        let (runtime, operator, migrator, owner) = roles("staging").unwrap();
        assert_eq!(
            std::collections::BTreeSet::from([
                runtime,
                operator,
                migrator,
                owner,
                WALLET_PROVISIONER
            ])
            .len(),
            5
        );
    }
    #[tokio::test]
    async fn provisioner_rejects_every_non_staging_environment_before_connection() {
        for environment in [
            "local",
            "sandbox",
            "production",
            "staging; SET ROLE postgres",
        ] {
            let config = Config {
                environment: environment.into(),
                database_url: "postgres://unreachable.invalid/never_connect".into(),
                sandbox_token: "fixture-only-token-not-used-by-this-test".into(),
                api_bind: "127.0.0.1:0".parse().unwrap(),
                faults_enabled: false,
                identity_key: [0; 32],
                browser_origin: "http://127.0.0.1:18080".into(),
                browser_boundary: browser::BrowserBoundary::configure(
                    "local",
                    "http://127.0.0.1:18080",
                    None,
                    None,
                )
                .unwrap(),
                smtp_delivery: false,
                pilot_emails: Vec::new(),
            };
            assert_eq!(
                connect_wallet_provisioner(&config).await.err(),
                Some("wallet provisioner is staging-only")
            );
        }
    }
}
