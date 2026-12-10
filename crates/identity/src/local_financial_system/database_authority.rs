//! Test-only role/bootstrap proof. Cannot be entered from normal services.
use super::*;

pub(super) async fn restrict(state: &mut IdentityState) -> Option<PgPool> {
    let owner = state.pool.clone();
    crate::browser_oneoff::check_original_query_mapping(&owner).await;
    let database: String = need(
        db::query_scalar("SELECT current_database()")
            .fetch_one(&owner)
            .await,
    );
    assert_eq!(database, "azums_commercial_qa");
    let mut config = (*state.config).clone();
    let mut url = need(reqwest::Url::parse(&config.database_url));
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    need(db::query("INSERT INTO public.azums_environment(singleton,environment) VALUES(true,'staging') ON CONFLICT DO NOTHING").execute(&owner).await);
    let bootstrap = include_str!("../../../../infra/rsg02/staging-database-roles.bootstrap.sql");
    let grants = include_str!("../../../../infra/rsg02/staging-database-roles.grants.sql");
    let tables = include_str!("../../../../infra/rsg02/staging-runtime-tables.sql");
    let check = "current_database()<>'azums_staging'";
    assert_eq!(bootstrap.matches(check).count(), 1);
    assert_eq!(grants.matches(check).count(), 1);
    let migrator = azums_platform::migrator();
    let schema_version = migrator.iter().count();
    assert!(
        migrator
            .iter()
            .enumerate()
            .all(|(index, migration)| { usize::try_from(migration.version) == Ok(index + 1) })
    );
    assert_eq!(grants.matches("<>76").count(), 2);
    need(
        db::raw_sql(&bootstrap.replace(check, "current_database()<>'azums_commercial_qa'"))
            .execute(&owner)
            .await,
    );
    need(
        db::raw_sql(
            &(grants
                .replace(check, "current_database()<>'azums_commercial_qa'")
                .replace("<>76", &format!("<>{schema_version}"))
                + tables
                + include_str!("../../../../infra/rsg02/browser-oneoff-grants.sql")
                + include_str!("../../../../infra/rsg02/browser-wallet-provisioner-grants.sql")
                + include_str!("../../../../infra/rsg02/wallet-scale-grants.sql")
                + "\nCOMMIT;"),
        )
        .execute(&owner)
        .await,
    );
    let password = crypto::random_token();
    assert!(
        password
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    );
    need(
        db::query(&format!(
            "ALTER ROLE azums_staging_runtime PASSWORD '{password}'"
        ))
        .execute(&owner)
        .await,
    );
    need(url.set_username("azums_staging_runtime"));
    need(url.set_password(Some(&password)));
    config.database_url = url.to_string();
    let pool = azums_platform::connect(&config)
        .await
        .unwrap_or_else(|e| panic!("restricted runtime startup failed: {e}"));
    let principal: (String, String) = need(
        db::query_as("SELECT current_user::text,session_user::text")
            .fetch_one(&pool)
            .await,
    );
    assert_eq!(
        principal,
        (
            "azums_staging_runtime".into(),
            "azums_staging_runtime".into()
        )
    );
    for table in [
        "turnkey_original_case_dispositions",
        "turnkey_continuation_approvals",
        "turnkey_continuation_intents",
        "turnkey_preparation_abandonments",
        "_sqlx_migrations",
    ] {
        for privilege in ["INSERT", "UPDATE", "DELETE", "TRUNCATE", "TRIGGER"] {
            let allowed: bool = need(
                db::query_scalar("SELECT has_table_privilege(current_user,$1,$2)")
                    .bind(format!("public.{table}"))
                    .bind(privilege)
                    .fetch_one(&pool)
                    .await,
            );
            assert!(!allowed, "restricted runtime has {privilege} on {table}");
        }
    }
    for sql in [
        "CREATE TABLE public.forbidden_runtime(id integer)",
        "SET ROLE azums_staging_owner",
        "ALTER ROLE azums_staging_runtime SUPERUSER",
        "SET session_replication_role='replica'",
        "CREATE ROLE forbidden_runtime_role",
    ] {
        assert!(db::query(sql).execute(&pool).await.is_err());
    }
    let evidence = PathBuf::from(need(std::env::var("AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE")));
    let folder = evidence
        .parent()
        .unwrap_or_else(|| panic!("isolated evidence folder"));
    need(std::fs::write(folder.join("restricted-database.json"),json!({"status":"PASS_RESTRICTED_NORMAL_STARTUP_AND_PRIVILEGES","current_user":"azums_staging_runtime","session_user":"azums_staging_runtime","operator_table_write_grants":false,"migrations_issued_at_runtime":false,"external_providers":false}).to_string()));
    let provisioner = if std::env::var("AZUMS_TEST_BROWSER_PROVISIONER").as_deref() == Ok("true") {
        let mut separate = config.clone();
        need(url.set_username("azums_staging_wallet_provisioner"));
        need(url.set_password(None));
        separate.database_url = url.to_string();
        Some(need(
            azums_platform::database::connect_wallet_provisioner(&separate).await,
        ))
    } else {
        None
    };
    state.pool = pool;
    state.config = Arc::new(config);
    provisioner
}
