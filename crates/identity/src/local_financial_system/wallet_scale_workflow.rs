//! Actual Rust API + PostgreSQL + simulated Turnkey round trip. No real provider.
use super::*;
use azums_providers::{browser_key::BrowserProof, native};
use data_encoding::BASE64URL_NOPAD;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};

struct Holder(EcdsaKeyPair);
impl Holder {
    fn new() -> Self {
        let random = SystemRandom::new();
        let raw = need(EcdsaKeyPair::generate_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &random,
        ));
        Self(need(EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            raw.as_ref(),
            &random,
        )))
    }
    fn public(&self) -> String {
        native::hex(self.0.public_key().as_ref())
    }
    fn proof(&self, body: &str) -> Value {
        need(serde_json::to_value(BrowserProof {
            public_key: self.public(),
            signature: BASE64URL_NOPAD
                .encode(need(self.0.sign(&SystemRandom::new(), body.as_bytes())).as_ref()),
        }))
    }
}

async fn call(
    state: &IdentityState,
    headers: &HeaderMap,
    org: Uuid,
    method: Method,
    suffix: &str,
    body: Value,
) -> Value {
    need(
        crate::wallet_provisioning::route(
            state,
            &method,
            &format!("/v1/organizations/{org}/wallet-provisioning/{suffix}"),
            headers,
            body,
            Uuid::new_v4(),
        )
        .await,
    )
}

pub(super) async fn run(
    state: &IdentityState,
    admin: &PgPool,
    folder: &std::path::Path,
    provisioner: &PgPool,
) {
    let org = Uuid::new_v4();
    let user = Uuid::new_v4();
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'ISOLATED TWO-HOLDER SCALE QA')")
            .bind(org)
            .execute(admin)
            .await,
    );
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'Scale QA','unusable-test-hash',true,decode('01','hex'))").bind(user).bind(format!("scale-{user}@example.invalid")).execute(admin).await);
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(org)
        .bind(user)
        .execute(admin)
        .await,
    );
    let token = crypto::random_token();
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(user)
        .bind(crypto::hash(&token))
        .execute(admin)
        .await,
    );
    need(db::query("INSERT INTO native_wallet_scale_limits(id,organization_id,starts_at,expires_at,max_wallets,max_provider_creations) VALUES($1,$2,clock_timestamp()-interval '1 minute',clock_timestamp()+interval '10 minutes',2,2)").bind(Uuid::new_v4()).bind(org).execute(admin).await);
    need(db::query("INSERT INTO native_wallet_scale_provider_budgets(id,starts_at,expires_at,max_provider_creations) VALUES($1,clock_timestamp()-interval '1 minute',clock_timestamp()+interval '10 minutes',2)").bind(Uuid::new_v4()).execute(admin).await);
    let headers = workflows::headers(
        &format!("__Host-azums_staging_session={token}"),
        "two_holder_scale_batch",
    );
    let holders = [Holder::new(), Holder::new()];
    let input = json!({"items":[
      {"customer_reference":"scale_business_qa","ownership_kind":"business_owned","public_key":holders[0].public()},
      {"customer_reference":"scale_customer_qa","ownership_kind":"customer_owned","public_key":holders[1].public()}
    ]});
    let batch = call(state, &headers, org, Method::POST, "batches", input.clone()).await;
    let replay = call(state, &headers, org, Method::POST, "batches", input).await;
    assert_eq!(batch["id"], replay["id"]);
    assert_eq!(batch["items"], replay["items"]);
    let items = need(batch["items"].as_array().ok_or("two scale jobs"));
    assert_eq!(items.len(), 2);
    let mut job_ids = [Uuid::nil(); 2];
    for (ordinal, item) in items.iter().enumerate() {
        let i = if item["customer_reference"] == "scale_business_qa" {
            0
        } else if item["customer_reference"] == "scale_customer_qa" {
            1
        } else {
            panic!("unexpected scale customer reference")
        };
        job_ids[ordinal] = need(Uuid::parse_str(need(
            item["id"].as_str().ok_or("scale job id"),
        )));
        let suffix = format!("jobs/{}/credential", job_ids[ordinal]);
        let original = need(item["original_body"].as_str().ok_or("holder challenge"));
        assert!(
            crate::wallet_provisioning::route(
                state,
                &Method::POST,
                &format!("/v1/organizations/{org}/wallet-provisioning/{suffix}"),
                &headers,
                holders[1 - i].proof(original),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        let proof = holders[i].proof(original);
        let registered = call(state, &headers, org, Method::POST, &suffix, proof.clone()).await;
        assert_eq!(registered["state"], "queued");
        assert_eq!(registered["holder_key_proven"], true);
        assert_eq!(
            registered,
            call(state, &headers, org, Method::POST, &suffix, proof).await
        );
    }
    let provider_folder = folder.join("scale-provider-emulator");
    need(std::fs::create_dir(&provider_folder));
    let (server, reader, writer, parent, reader_user, writer_user) =
        server::Server::browser_provisioning_fixture(&provider_folder).await;
    server.custody_fault(
        "/public/v1/submit/create_sub_organization",
        "after_commit_timeout",
    );
    need(
        crate::browser_wallet_provisioner::exercise_scale_isolated(
            provisioner,
            &state.config,
            org,
            job_ids,
            &reader,
            &writer,
            parent,
            reader_user,
            writer_user,
            |policies| server.set_browser_provisioning_policies(policies),
        )
        .await,
    );
    assert!(!server.custody_fault_pending());
    let connected = call(
        state,
        &headers,
        org,
        Method::GET,
        &format!("batches/{}", need(batch["id"].as_str().ok_or("batch id"))),
        json!({}),
    )
    .await;
    let items = need(connected["items"].as_array().ok_or("connected scale jobs"));
    assert_eq!(items.len(), 2);
    for item in items {
        assert_eq!(item["state"], "connected");
        assert_eq!(item["accounts"].as_array().map(Vec::len), Some(2));
    }
    let (child,address):(Uuid,String)=need(db::query_as("SELECT e.provider_suborganization,a.address FROM native_wallet_enrollments e JOIN native_wallet_accounts a ON a.enrollment_id=e.id AND a.organization_id=e.organization_id WHERE e.organization_id=$1 AND a.network='solana_devnet' LIMIT 1").bind(org).fetch_one(provisioner).await);
    need(
        reader
            .test_platform_signature_denial(
                child,
                &address,
                b"AZUMS_ISOLATED_SCALE_CUSTODY_PROBE_NOT_A_TRANSACTION",
                false,
            )
            .await,
    );
    let provider = server.snapshot();
    assert_eq!(provider["customer_workspaces_created"], 2);
    assert_eq!(provider["customer_signatures"], 0);
    assert_eq!(provider["ledger_effects"], 0);
    assert_eq!(provider["submission_calls"], 0);
    // This separate reader identity rejects submit before any signing handler.
    // It is a provider permission denial, not a customer signature or transfer.
    let result = json!({"status":"PASS_LOCAL_TWO_HOLDER_SCALE_API_AND_PROVIDER_EMULATOR","organization_id":org,"batch":connected,
      "provider":provider,"duplicate_job_dispatches_refused":true,"original_after_commit_timeout_reconciled":true,
      "same_workspace_wallets":2,"accounts":4,"wrong_holder_proofs_refused":true,"platform_customer_signing_denied":true,
      "real_provider_requests":0,"real_funds_used":false,"production_ready":false,"independent_customer_device_acceptance":false});
    need(std::fs::write(
        folder.join("wallet-scale-provider-emulator.json"),
        need(serde_json::to_vec_pretty(&result)),
    ));
}
