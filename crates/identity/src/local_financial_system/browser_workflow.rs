//! Customer API-key custody acceptance against a disposable provider and real SQL.
use super::*;
use azums_providers::{browser_key::BrowserProof, native, native::solana_asset::SolanaAsset};
use data_encoding::BASE64URL_NOPAD;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use workflows::{api, headers, uuid, wallet};

struct CustomerKey(EcdsaKeyPair);
impl CustomerKey {
    fn new() -> Self {
        let rng = SystemRandom::new();
        let bytes = need(EcdsaKeyPair::generate_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &rng,
        ));
        Self(need(EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            bytes.as_ref(),
            &rng,
        )))
    }
    fn public(&self) -> String {
        native::hex(self.0.public_key().as_ref())
    }
    fn proof(&self, original: &str) -> Value {
        need(serde_json::to_value(BrowserProof {
            public_key: self.public(),
            signature: BASE64URL_NOPAD
                .encode(need(self.0.sign(&SystemRandom::new(), original.as_bytes())).as_ref()),
        }))
    }
}
async fn rejected(state: &IdentityState, h: &HeaderMap, org: Uuid, path: &[&str], body: Value) {
    assert!(
        native_wallets::route(state, &Method::POST, org, path, h, body, Uuid::new_v4())
            .await
            .is_err()
    );
}
pub(super) async fn run(
    state: &IdentityState,
    server: &server::Server,
    folder: &std::path::Path,
    provisioner: Option<&PgPool>,
) {
    eprintln!("isolated browser wallet workflow started");
    let org = Uuid::new_v4();
    let user = Uuid::new_v4();
    need(
        db::query("INSERT INTO organizations(id,name) VALUES($1,'ISOLATED BROWSER WALLET QA')")
            .bind(org)
            .execute(&state.pool)
            .await,
    );
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'Browser QA','unusable-test-hash',true,$3)").bind(user).bind(format!("browser-{user}@example.test")).bind(vec![1u8]).execute(&state.pool).await);
    need(
        db::query(
            "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
        )
        .bind(org)
        .bind(user)
        .execute(&state.pool)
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
        .execute(&state.pool)
        .await,
    );
    let cookie = format!("__Host-azums_staging_session={token}");
    let h = headers(&cookie, "browser");
    let key = CustomerKey::new();
    let wrong = CustomerKey::new();
    let enrollment = Uuid::new_v4();
    let eid = enrollment.to_string();
    let begin = json!({"customer_reference":"browser_customer_qa","authorization_method":"browser_key","enrollment_id":enrollment,"browser_public_key":key.public()});
    let began = wallet(
        state,
        &h,
        org,
        Method::POST,
        &["wallet-enrollments"],
        begin.clone(),
    )
    .await;
    assert_eq!(began["id"], eid);
    assert!(began["creation_options"].is_null());
    assert_eq!(
        wallet(state, &h, org, Method::POST, &["wallet-enrollments"], begin).await["id"],
        eid
    );
    let original = need(
        began["registration_body"]
            .as_str()
            .ok_or("public original body"),
    );
    rejected(
        state,
        &h,
        org,
        &["wallet-enrollments", &eid, "credential"],
        wrong.proof(original),
    )
    .await;
    rejected(
        state,
        &h,
        org,
        &["wallet-enrollments", &eid, "credential"],
        key.proof(&format!("{original} ")),
    )
    .await;
    assert_eq!(server.snapshot()["customer_workspaces_created"], 0);
    let proof = key.proof(original);
    if std::env::var("AZUMS_TEST_BROWSER_MANUAL_REGISTRATION_ONLY").as_deref() == Ok("true") {
        // Denied provider transport demonstrates that a customer registration
        // needs no platform provisioning permission and does not create anything.
        server.custody_denied(true);
        let registered = wallet(
            state,
            &h,
            org,
            Method::POST,
            &["wallet-enrollments", &eid, "credential"],
            proof.clone(),
        )
        .await;
        assert_eq!(registered["state"], "awaiting_manual_approval");
        assert_eq!(registered["dispatch_attempts"], 0);
        let replay = wallet(
            state,
            &h,
            org,
            Method::POST,
            &["wallet-enrollments", &eid, "credential"],
            proof.clone(),
        )
        .await;
        assert_eq!(replay["state"], "awaiting_manual_approval");
        assert_eq!(
            wallet(
                state,
                &h,
                org,
                Method::POST,
                &["wallet-enrollments", &eid, "reconcile"],
                json!({})
            )
            .await["state"],
            "awaiting_manual_approval"
        );
        let records:(i64,i64,i64)=need(db::query_as("SELECT (SELECT count(*) FROM native_browser_wallet_registrations WHERE organization_id=$1),(SELECT count(*) FROM native_browser_oneoff_scopes WHERE organization_id=$1),(SELECT count(*) FROM native_provisioning_approvals)").bind(org).fetch_one(&state.pool).await);
        assert_eq!(records, (1, 0, 0));
        assert_eq!(server.snapshot()["customer_workspaces_created"], 0);
        assert_eq!(server.snapshot()["customer_signatures"], 0);
        rejected(
            state,
            &h,
            org,
            &["wallet-enrollments", &eid, "credential"],
            wrong.proof(original),
        )
        .await;
        need(std::fs::write(
            folder.join("browser-manual-registration.json"),
            need(serde_json::to_vec_pretty(
                &json!({"status":"PASS_LOCAL_BROWSER_MANUAL_REGISTRATION","scope":"REAL_RUST_HANDLERS_AND_POSTGRESQL_PROVIDER_TRANSPORT_DENIED","creation":registered,"provider":server.snapshot(),"accepted_public_registrations":1,"private_scopes_armed":0,"provider_creation_permissions":0,"real_provider_requests":0,"genuine_customer_provider_acceptance":false,"private_customer_key_sent_to_backend":false}),
            )),
        ));
        return;
    }
    let automated = if let Some(pool) = provisioner {
        let registered = wallet(
            state,
            &h,
            org,
            Method::POST,
            &["wallet-enrollments", &eid, "credential"],
            proof.clone(),
        )
        .await;
        assert_eq!(registered["state"], "awaiting_manual_approval");
        assert_eq!(server.snapshot()["customer_workspaces_created"], 0);
        let fixture = folder.join("automated-provider");
        need(std::fs::create_dir(&fixture));
        let (provider, reader, writer, parent, reader_user, writer_user) =
            server::Server::browser_provisioning_fixture(&fixture).await;
        provider.custody_fault(
            "/public/v1/submit/create_sub_organization",
            "after_commit_timeout",
        );
        need(
            crate::browser_wallet_provisioner::exercise_isolated(
                pool,
                &state.config,
                org,
                &reader,
                &writer,
                parent,
                reader_user,
                writer_user,
                |policies| provider.set_browser_provisioning_policies(policies),
            )
            .await,
        );
        let snapshot = provider.snapshot();
        assert_eq!(snapshot["customer_workspaces_created"], 1);
        assert_eq!(snapshot["customer_signatures"], 0);
        assert_eq!(snapshot["ledger_effects"], 0);
        Some(snapshot)
    } else {
        // The simulated provider commits, but its response is lost. Concurrent
        // replays may read dispatching and cannot submit another creation.
        server.custody_fault(
            "/public/v1/submit/create_sub_organization",
            "after_commit_timeout",
        );
        let credential_path = ["wallet-enrollments", &eid, "credential"];
        let (a, b) = tokio::join!(
            wallet(
                state,
                &h,
                org,
                Method::POST,
                &credential_path,
                proof.clone()
            ),
            wallet(
                state,
                &h,
                org,
                Method::POST,
                &credential_path,
                proof.clone()
            ),
        );
        assert_eq!(a["dispatch_attempts"], 1);
        assert_eq!(b["dispatch_attempts"], 1);
        assert_eq!(server.snapshot()["customer_workspaces_created"], 1);
        None
    };
    let connected = if automated.is_some() {
        wallet(
            state,
            &h,
            org,
            Method::GET,
            &["wallet-enrollments", &eid],
            Value::Null,
        )
        .await
    } else {
        wallet(
            state,
            &h,
            org,
            Method::POST,
            &["wallet-enrollments", &eid, "reconcile"],
            json!({}),
        )
        .await
    };
    assert_eq!(connected["state"], "connected", "{connected}");
    assert_eq!(connected["dispatch_attempts"], 1);
    wallet(
        state,
        &h,
        org,
        Method::POST,
        &["wallet-enrollments", &eid, "credential"],
        proof,
    )
    .await;
    let accounts:Vec<(Uuid,String,String)>=need(db::query_as("SELECT id,address,network FROM native_wallet_accounts WHERE organization_id=$1 AND enrollment_id=$2 ORDER BY network").bind(org).bind(enrollment).fetch_all(&state.pool).await);
    assert_eq!(accounts.len(), 2);
    let mut ownership = Vec::new();
    for (id, _, _) in &accounts {
        let wid = id.to_string();
        let oh = headers(&cookie, &wid);
        let request = wallet(
            state,
            &oh,
            org,
            Method::POST,
            &["wallets", &wid, "ownership-request"],
            json!({}),
        )
        .await;
        assert_eq!(request["requires_customer_passkey"], false);
        let original = need(
            request["request"]["original_body"]
                .as_str()
                .ok_or("ownership original"),
        );
        rejected(
            state,
            &h,
            org,
            &["wallets", &wid, "ownership"],
            json!({"request_id":request["request"]["id"],"proof":wrong.proof(original)}),
        )
        .await;
        let body = json!({"request_id":request["request"]["id"],"proof":key.proof(original)});
        let result = wallet(
            state,
            &h,
            org,
            Method::POST,
            &["wallets", &wid, "ownership"],
            body.clone(),
        )
        .await;
        assert_eq!(result["ownership_verified"], true);
        assert_eq!(
            wallet(
                state,
                &h,
                org,
                Method::POST,
                &["wallets", &wid, "ownership"],
                body
            )
            .await["ownership_verified"],
            true
        );
        ownership.push(result);
    }
    if let Some(snapshot) = automated {
        need(std::fs::write(
            folder.join("browser-provisioner-workflow.json"),
            need(serde_json::to_vec_pretty(&json!({
                "status":"PASS_ISOLATED_AUTOMATED_BROWSER_PROVISIONING",
                "creation":connected,"provider":snapshot,"ownership":ownership,
                "database_role":"azums_staging_wallet_provisioner","real_provider_requests":0,
            }))),
        ));
        return;
    }
    let (wallet_id, address, _) = need(
        accounts
            .iter()
            .find(|(_, _, n)| n == "solana_devnet")
            .ok_or("Solana account"),
    );
    let source = server.fund(address, SolanaAsset::Usdc, 10_000_000);
    let recipient = native::base58(
        need(ring::signature::Ed25519KeyPair::from_seed_unchecked(
            &[0x76; 32],
        ))
        .public_key()
        .as_ref(),
    );
    let destination = server.fund(&recipient, SolanaAsset::Usdc, 0);
    let balance = wallet(
        state,
        &h,
        org,
        Method::POST,
        &["wallets", &wallet_id.to_string(), "reconcile"],
        json!({}),
    )
    .await;
    api(state,&h,org,Method::POST,"policy",json!({"expected_revision":0,"enabled":true,"max_operation_raw":"10000000","max_daily_raw":"100000000","recipients":[recipient],"wallet_ids":[wallet_id],"testnet_unscreened_acknowledged":true,"valid_for_seconds":3600})).await;
    let mut transfers = Vec::new();
    for (index, lost_sign) in [false, true].into_iter().enumerate() {
        let th = headers(&cookie, &format!("browser_transfer_{index}"));
        let input = json!({"wallet_id":wallet_id,"asset":"USDC","merchant_reference":format!("browser_{index}"),"recipient":recipient,"amount_raw":"1000001","max_fee_raw":"5000","source_token_account":source,"destination_token_account":destination});
        let admitted = api(state, &th, org, Method::POST, "payouts", input.clone()).await;
        let id = uuid(&admitted["transfers"][0]["id"]);
        assert_eq!(
            api(state, &th, org, Method::POST, "payouts", input).await["transfers"][0]["id"],
            id.to_string()
        );
        let request = api(
            state,
            &th,
            org,
            Method::GET,
            &format!("payouts/{id}/signing-request"),
            json!({}),
        )
        .await;
        assert_eq!(request["authorization_method"], "browser_key");
        assert_eq!(request["requires_customer_passkey"], false);
        let original = need(request["original_body"].as_str().ok_or("signing original"));
        assert!(
            native_financial::route(
                state,
                &Method::POST,
                &format!("/v1/organizations/{org}/native/payouts/{id}/sign"),
                &th,
                wrong.proof(original),
                Uuid::new_v4()
            )
            .await
            .is_err()
        );
        if lost_sign {
            server.custody_fault("browser_customer", "after_commit_timeout");
        }
        if lost_sign {
            assert!(
                native_financial::route(
                    state,
                    &Method::POST,
                    &format!("/v1/organizations/{org}/native/payouts/{id}/sign"),
                    &th,
                    key.proof(original),
                    Uuid::new_v4()
                )
                .await
                .is_err()
            );
            let status: String = need(
                db::query_scalar(
                    "SELECT state FROM native_transfers WHERE organization_id=$1 AND id=$2",
                )
                .bind(org)
                .bind(id)
                .fetch_one(&state.pool)
                .await,
            );
            assert_eq!(status, "signing_unknown");
            // Reconcile the original provider activity/signature, never sign again.
            let activity = server.original_signing_activity(&need(serde_json::from_str(original)));
            api(
                state,
                &th,
                org,
                Method::POST,
                &format!("payouts/{id}/signature"),
                activity["activity"]["result"]["signRawPayloadResult"].clone(),
            )
            .await;
        } else {
            let signed = api(
                state,
                &th,
                org,
                Method::POST,
                &format!("payouts/{id}/sign"),
                key.proof(original),
            )
            .await;
            assert_eq!(signed["transfers"][0]["state"], "signed");
        }
        api(
            state,
            &th,
            org,
            Method::POST,
            &format!("payouts/{id}/dispatch"),
            json!({}),
        )
        .await;
        let settled = api(
            state,
            &th,
            org,
            Method::POST,
            &format!("payouts/{id}/reconcile"),
            json!({}),
        )
        .await;
        assert_eq!(settled["transfers"][0]["state"], "finalized");
        // An already finalized dispatch may return its original record or a
        // safe closed-intent rejection. Neither permits another external effect.
        let replay = native_financial::route(
            state,
            &Method::POST,
            &format!("/v1/organizations/{org}/native/payouts/{id}/dispatch"),
            &th,
            json!({}),
            Uuid::new_v4(),
        )
        .await;
        match replay {
            Ok(value) => assert_eq!(value["transfers"][0]["state"], "finalized"),
            Err(error) => assert!(matches!(
                error.0,
                StatusCode::FORBIDDEN | StatusCode::CONFLICT
            )),
        }
        api(
            state,
            &th,
            org,
            Method::POST,
            &format!("payouts/{id}/reconcile"),
            json!({}),
        )
        .await;
        transfers.push(settled);
    }
    let summary = server.snapshot();
    assert_eq!(summary["customer_workspaces_created"], 1);
    assert_eq!(summary["customer_signatures"], 2);
    assert_eq!(summary["ledger_effects"], 2);
    let counts:(i64,i64)=need(db::query_as("SELECT (SELECT count(*) FROM native_browser_wallet_registrations WHERE organization_id=$1),(SELECT count(*) FROM native_browser_wallet_ownership_proofs WHERE organization_id=$1)").bind(org).fetch_one(&state.pool).await);
    assert_eq!(counts, (1, 2));
    need(std::fs::write(
        folder.join("browser-wallet-workflow.json"),
        need(serde_json::to_vec_pretty(
            &json!({"status":"PASS_ISOLATED_BROWSER_WALLET_WORKFLOW","legacy_platform_mode_compatibility_fixture":true,"scope":"LOCAL_SIMULATED_PROVIDERS_REAL_RUST_HANDLERS_AND_POSTGRESQL","real_provider_requests":0,"genuine_customer_browser_acceptance":false,"creation":connected,"ownership":ownership,"balances":balance,"transfers":transfers,"provider":summary,"private_customer_key_sent_to_backend":false}),
        )),
    ));
}
