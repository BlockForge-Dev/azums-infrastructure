//! Explicit local provider emulator. It is not compiled into Azums services.
use super::*;
use axum::{Json, extract::State, routing::post};
use ring::signature::{self, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use std::{collections::BTreeMap, sync::Mutex};
mod chain;
mod custody;
mod streams;
use chain::Chain;
pub(super) fn screen_public() -> Vec<u8> {
    need(Ed25519KeyPair::from_seed_unchecked(&[0x51; 32]))
        .public_key()
        .as_ref()
        .to_vec()
}
pub(super) struct Customer {
    child: Uuid,
    wallet: Uuid,
    root: Uuid,
    sol_account: Uuid,
    base_account: Uuid,
    credential: String,
    registered: Option<azums_providers::passkey::RegisteredCredential>,
    counter: u32,
    sol: Ed25519KeyPair,
    evm: secp256k1::SecretKey,
}
impl Customer {
    fn sol_address(&self) -> String {
        azums_providers::native::base58(self.sol.public_key().as_ref())
    }
    fn base_address(&self) -> String {
        azums_providers::native::ethereum_public_address(&secp256k1::PublicKey::from_secret_key(
            &secp256k1::Secp256k1::signing_only(),
            &self.evm,
        ))
    }
}
pub(super) struct Provider {
    token: String,
    parent: Uuid,
    platform: Uuid,
    admin: Uuid,
    policy: Uuid,
    policy_time: String,
    platform_public: Vec<u8>,
    platform_compressed: String,
    browser_provisioner: Option<(Uuid, Vec<u8>, String)>,
    platform_read_only: bool,
    browser_provisioning_policy_response: Option<Value>,
    customers: BTreeMap<Uuid, Customer>,
    activities: BTreeMap<Uuid, Value>,
    pub(super) chain: Chain,
    creations: usize,
    maximum_creations: usize,
    platform_sign_denials: usize,
    customer_signatures: usize,
    screen_mode: String,
    rpc_fault: Option<(String, String)>,
    custody_denied: bool,
    custody_fault: Option<(String, String)>,
    screen_requests: usize,
    streams: streams::Streams,
}
#[derive(Clone)]
pub(super) struct Shared(pub(super) Arc<Mutex<Provider>>);
pub(super) struct Server {
    pub(super) shared: Shared,
    pub(super) endpoint: LocalEndpoint,
    pub(super) transport: Value,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Server {
    pub(super) fn stream_finality(&self, hold: bool) {
        need(self.shared.0.lock()).streams.hold_finality = hold;
    }
    pub(super) fn stream(
        &self,
        account: &azums_providers::collections::ReceivingAccount,
        count: usize,
        seed: u8,
    ) {
        need(self.shared.0.lock()).streams.add(account, count, seed);
    }
    pub(super) async fn configured(folder: &std::path::Path) -> (Self, BTreeMap<String, PathBuf>) {
        use data_encoding::BASE64;
        use ring::{
            rand::SystemRandom,
            signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair},
        };
        let parent = Uuid::new_v4();
        let platform = Uuid::new_v4();
        let policy = Uuid::new_v4();
        let key_bytes = need(EcdsaKeyPair::generate_pkcs8(
            &ECDSA_P256_SHA256_ASN1_SIGNING,
            &SystemRandom::new(),
        ));
        let key = need(EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_ASN1_SIGNING,
            key_bytes.as_ref(),
            &SystemRandom::new(),
        ));
        let public = key.public_key().as_ref().to_vec();
        let compressed = [vec![2 + (public[64] & 1)], public[1..33].to_vec()].concat();
        let time = "true".to_string();
        let mut settings = BTreeMap::new();
        for (name, file, document) in [
            (
                "AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE",
                "generated-local-provider.json",
                json!({"role":"platform_staging","organization_id":parent,"public_key":azums_providers::native::hex(&compressed),"private_key_pkcs8":BASE64.encode(key_bytes.as_ref())}),
            ),
            (
                "AZUMS_TURNKEY_PROVISIONING_APPROVAL_FILE",
                "generated-local-approval.json",
                json!({"id":Uuid::new_v4(),"environment":"staging","parent_organization":parent,"platform_user":platform,"policy_id":policy,"issued_epoch":now(),"expires_epoch":now()+600,"maximum_creations":1,"policy_time":time}),
            ),
        ] {
            let path = folder.join(file);
            need(std::fs::write(&path, need(serde_json::to_vec(&document))));
            settings.insert(name.into(), path);
        }
        let p = Provider {
            token: format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()),
            parent,
            platform,
            admin: Uuid::new_v4(),
            policy,
            policy_time: time,
            platform_public: public,
            platform_compressed: azums_providers::native::hex(&compressed),
            browser_provisioner: None,
            platform_read_only: false,
            browser_provisioning_policy_response: None,
            customers: BTreeMap::new(),
            activities: BTreeMap::new(),
            chain: Chain::default(),
            creations: 0,
            maximum_creations: 2,
            platform_sign_denials: 0,
            customer_signatures: 0,
            screen_mode: "clear".into(),
            rpc_fault: None,
            custody_denied: false,
            custody_fault: None,
            screen_requests: 0,
            streams: streams::Streams::default(),
        };
        settings.insert(
            "AZUMS_SOLANA_COMPANY_FEES_FILE".into(),
            folder.join("generated-local-company-fees.json"),
        );
        let issuer = folder.join("generated-local-receipt-issuer.json");
        need(azums_providers::native_receipts::Issuer::generate(&issuer));
        settings.insert("AZUMS_NATIVE_RECEIPT_ISSUER_FILE".into(), issuer);
        (Self::start(p).await, settings)
    }
    /// Explicit disposable-HTTP fixture for the normal browser provisioner.
    /// The reader cannot submit; the distinct service key can only create the
    /// exact browser-key child shape checked by the provider adapter/emulator.
    pub(super) async fn browser_provisioning_fixture(
        folder: &std::path::Path,
    ) -> (Self, Turnkey, Turnkey, Uuid, Uuid, Uuid) {
        use data_encoding::BASE64;
        use ring::{
            rand::SystemRandom,
            signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair},
        };
        let (server, settings) = Self::configured(folder).await;
        let reader_path = need(
            settings
                .get("AZUMS_TURNKEY_PLATFORM_SETTINGS_FILE")
                .ok_or("fixture reader"),
        );
        let rng = SystemRandom::new();
        let bytes = need(EcdsaKeyPair::generate_pkcs8(
            &ECDSA_P256_SHA256_ASN1_SIGNING,
            &rng,
        ));
        let key = need(EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_ASN1_SIGNING,
            bytes.as_ref(),
            &rng,
        ));
        let public = key.public_key().as_ref().to_vec();
        let compressed = azums_providers::native::hex(
            &[vec![2 + (public[64] & 1)], public[1..33].to_vec()].concat(),
        );
        let service = Uuid::new_v4();
        let (parent, reader_user) = {
            let mut p = need(server.shared.0.lock());
            p.platform_read_only = true;
            p.browser_provisioner = Some((service, public, compressed.clone()));
            (p.parent, p.platform)
        };
        let writer_path = folder.join("generated-local-browser-provisioner.json");
        need(std::fs::write(
            &writer_path,
            need(serde_json::to_vec(&json!({
                "role":"platform_staging","organization_id":parent,"public_key":compressed,
                "private_key_pkcs8":BASE64.encode(bytes.as_ref())
            }))),
        ));
        let reader =
            need(Turnkey::load("staging", reader_path)).with_isolated_lab(server.endpoint.clone());
        let writer =
            need(Turnkey::load("staging", &writer_path)).with_isolated_lab(server.endpoint.clone());
        (server, reader, writer, parent, reader_user, service)
    }
    pub(super) fn set_browser_provisioning_policies(&self, policies: Value) {
        assert!(
            policies["policies"]
                .as_array()
                .is_some_and(|v| v.len() <= 10)
        );
        need(self.shared.0.lock()).browser_provisioning_policy_response = Some(policies);
    }
    pub(super) fn fund(
        &self,
        owner: &str,
        asset: azums_providers::native::solana_asset::SolanaAsset,
        amount: u64,
    ) -> String {
        let mut p = need(self.shared.0.lock());
        let token = p.chain.account(owner, asset);
        p.chain
            .tokens
            .get_mut(&token)
            .unwrap_or_else(|| panic!("test token"))
            .amount = amount;
        p.chain.native.insert(owner.into(), 1_000_000_000);
        token
    }
    pub(super) fn screening_mode(&self, mode: &str) {
        need(self.shared.0.lock()).screen_mode = mode.into();
    }
    pub(super) fn rpc_fault(&self, method: &str, mode: &str) {
        need(self.shared.0.lock()).rpc_fault = Some((method.into(), mode.into()));
    }
    pub(super) fn custody_denied(&self, denied: bool) {
        need(self.shared.0.lock()).custody_denied = denied;
    }
    pub(super) fn custody_fault(&self, target: &str, mode: &str) {
        need(self.shared.0.lock()).custody_fault = Some((target.into(), mode.into()));
    }
    pub(super) fn custody_fault_pending(&self) -> bool {
        need(self.shared.0.lock()).custody_fault.is_some()
    }
    pub(super) fn replace_creation_policy(&self) -> Uuid {
        let mut provider = need(self.shared.0.lock());
        provider.policy = Uuid::new_v4();
        provider.policy
    }
    pub(super) fn fault(&self, lost_ack: bool, failed: bool, finalized: bool) {
        let mut p = need(self.shared.0.lock());
        p.chain.lose_next_ack = lost_ack;
        p.chain.fail_next = failed;
        p.chain.finalize_next = finalized;
    }
    pub(super) fn finalize(&self, id: &str) {
        need(self.shared.0.lock()).chain.finalize(id);
    }
    pub(super) fn original_signing_activity(&self, original: &Value) -> Value {
        let p = need(self.shared.0.lock());
        let rows: Vec<_> = p
            .activities
            .values()
            .filter(|v| {
                v["activity"]["organizationId"] == original["organizationId"]
                    && v["activity"]["intent"]["signRawPayloadIntentV2"] == original["parameters"]
            })
            .cloned()
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "one original provider activity, never a new signature"
        );
        rows[0].clone()
    }
    pub(super) fn snapshot(&self) -> Value {
        let p = need(self.shared.0.lock());
        let mut totals: BTreeMap<String, u128> = BTreeMap::new();
        for account in p.chain.tokens.values() {
            *totals.entry(account.mint.clone()).or_default() += u128::from(account.amount);
        }
        let totals: BTreeMap<String, String> = totals
            .into_iter()
            .map(|(mint, raw)| (mint, raw.to_string()))
            .collect();
        json!({"token_totals":totals,"simulated_provider":true,"customer_workspaces_created":p.creations,"platform_signature_denials":p.platform_sign_denials,"customer_signatures":p.customer_signatures,"submission_calls":p.chain.sends,"ledger_effects":p.chain.effects,"duplicate_submissions":p.chain.duplicate_sends,"screening_requests":p.screen_requests})
    }
    pub(super) async fn start(provider: Provider) -> Self {
        let listener = need(tokio::net::TcpListener::bind("127.0.0.1:0").await);
        let endpoint = need(LocalEndpoint::new(
            need(listener.local_addr()),
            provider.token.clone(),
        ));
        let transport =
            json!({"address":need(listener.local_addr()).to_string(),"token":provider.token});
        let shared = Shared(Arc::new(Mutex::new(provider)));
        let app = Router::new()
            .route("/rpc", post(rpc))
            .route("/turnkey", post(turnkey))
            .route("/screen", post(screen))
            .with_state(shared.clone());
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Self {
            shared,
            endpoint,
            transport,
            task,
        }
    }
}
fn authorized(p: &Provider, headers: &HeaderMap) -> bool {
    headers
        .get("X-Azums-Isolated-Lab")
        .and_then(|h| h.to_str().ok())
        == Some(p.token.as_str())
}
async fn rpc(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let (status, value, delay) = {
        let mut p = need(shared.0.lock());
        if !authorized(&p, &headers) {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error":"isolated lab authentication required"})),
            );
        }
        let method = body["method"].as_str().unwrap_or("");
        let mode = if p.rpc_fault.as_ref().is_some_and(|(m, _)| m == method) {
            p.rpc_fault.take().map(|(_, mode)| mode).unwrap_or_default()
        } else {
            String::new()
        };
        let network = headers
            .get("X-Azums-Test-Network")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if matches!(mode.as_str(), "rate_limited" | "unavailable" | "slow") {
            (
                if mode == "rate_limited" {
                    StatusCode::TOO_MANY_REQUESTS
                } else {
                    StatusCode::SERVICE_UNAVAILABLE
                },
                json!({"error":"injected local provider outage"}),
                if mode == "slow" { 4000 } else { 0 },
            )
        } else {
            let result = if let Some(value) = p.streams.rpc(network, method, &body["params"]) {
                Ok(value)
            } else {
                p.chain.rpc(network, method, &body["params"])
            };
            match result {
                Ok(mut value) => {
                    if mode == "malformed" {
                        value = json!({"invalid":"provider result"});
                    }
                    if mode == "stale" {
                        value["context"]["slot"] = json!(0);
                    }
                    if mode == "wrong_network" {
                        value = json!("wrong-network");
                    }
                    if mode == "missing_history" {
                        value = Value::Null;
                    }
                    (
                        StatusCode::OK,
                        json!({"jsonrpc":"2.0","id":1,"result":value}),
                        if mode == "crash_after_submission" {
                            4000
                        } else {
                            0
                        },
                    )
                }
                Err("drop_ack_after_commit") => (
                    StatusCode::GATEWAY_TIMEOUT,
                    json!({"error":"isolated lost acknowledgement after durable effect"}),
                    0,
                ),
                Err(_) => (
                    StatusCode::OK,
                    json!({"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"isolated provider rejected original request"}}),
                    0,
                ),
            }
        }
    };
    if delay > 0 {
        tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
    }
    (status, Json(value))
}
async fn turnkey(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let (status, value, delayed) = {
        let mut p = need(shared.0.lock());
        if !authorized(&p, &headers) {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error":"isolated lab authentication required"})),
            );
        }
        let target = if body["mode"] == "browser_customer" {
            "browser_customer"
        } else if body["mode"] == "customer_assertion" {
            "customer_assertion"
        } else {
            body["path"].as_str().unwrap_or("")
        };
        let mode = if p
            .custody_fault
            .as_ref()
            .is_some_and(|(t, _)| t == "*" || t == target)
        {
            p.custody_fault.take().map(|(_, m)| m).unwrap_or_default()
        } else {
            String::new()
        };
        if matches!(mode.as_str(), "stale_credentials" | "revoked" | "outage") {
            (
                match mode.as_str() {
                    "stale_credentials" => StatusCode::UNAUTHORIZED,
                    "revoked" => StatusCode::FORBIDDEN,
                    _ => StatusCode::SERVICE_UNAVAILABLE,
                },
                json!({"error":"injected isolated custody failure"}),
                false,
            )
        } else {
            let result = if p.custody_denied {
                Err("injected local permission revocation")
            } else if target == "browser_customer" {
                p.browser_sign(&body)
            } else if target == "customer_assertion" {
                p.customer_sign(&body)
            } else {
                p.api_request(&body)
            };
            match result {
                Ok(value) => (StatusCode::OK, value, mode == "after_commit_timeout"),
                Err(_) => (
                    StatusCode::OK,
                    json!({"status":403,"body":{"code":7,"message":"isolated provider permission denied","details":[{"turnkeyErrorCode":"REQUEST_NOT_AUTHORIZED"}]}}),
                    false,
                ),
            }
        }
    };
    if delayed {
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    }
    (status, Json(value))
}

async fn screen(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let timeout = {
        let mut p = need(shared.0.lock());
        if !authorized(&p, &headers) {
            return (StatusCode::UNAUTHORIZED, Json(json!({})));
        }
        p.screen_requests += 1;
        p.screen_mode == "timeout"
    };
    if timeout {
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({})));
    }
    let p = need(shared.0.lock());
    if !authorized(&p, &headers) {
        return (StatusCode::UNAUTHORIZED, Json(json!({})));
    }
    if matches!(
        p.screen_mode.as_str(),
        "unavailable" | "credits_exhausted" | "missing_coverage"
    ) {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({})));
    }
    let mut scope: azums_providers::local_lab::screening::Scope =
        need(serde_json::from_value(body));
    if p.screen_mode == "foreign_tenant" {
        scope.organization_id = Uuid::new_v4();
    }
    if p.screen_mode == "wrong_network" {
        scope.network = "ethereum_mainnet".into();
    }
    let epoch = if p.screen_mode == "expired" {
        now() - 600
    } else {
        now()
    };
    let score = match p.screen_mode.as_str() {
        "review" => 40,
        "block" => 90,
        _ => 0,
    };
    let key = need(Ed25519KeyPair::from_seed_unchecked(&[0x51; 32]));
    let mut signed = need(azums_providers::local_lab::screening::Signed::issue(
        scope, epoch, score, &key,
    ));
    if p.screen_mode == "invalid_signature" {
        signed.signature = "00".repeat(64);
    }
    (StatusCode::OK, Json(need(serde_json::to_value(signed))))
}
