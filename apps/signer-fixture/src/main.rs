//! Isolated development protocol signer. Never connected to a blockchain or funded wallet.
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Request, State, rejection::JsonRejection},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use azums_signer::{self as protocol, Approval, CustomerProof, Kind, Receipt, SignedCapabilities};
use ring::{rand::SystemRandom, signature::Ed25519KeyPair};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::{Path as FsPath, PathBuf},
    sync::Arc,
};
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
struct Binding {
    control: Approval,
    revoked: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Journal {
    environment: String,
    bindings: BTreeMap<Uuid, Binding>,
    operations: BTreeMap<Uuid, Receipt>,
    #[serde(default)]
    wallets: BTreeMap<Uuid, protocol::wallet::WalletReceipt>,
    #[serde(default)]
    payouts: BTreeMap<Uuid, protocol::payout::Signed>,
    #[serde(default)]
    outcome_receipts: BTreeMap<Uuid, protocol::evidence::Signed>,
}
struct Signer {
    environment: String,
    token: String,
    key: Ed25519KeyPair,
    sponsor_key: Ed25519KeyPair,
    base_sponsor_key: Ed25519KeyPair,
    receipt_key: Option<Ed25519KeyPair>,
    journal: Mutex<Journal>,
    path: PathBuf,
}
struct Error(StatusCode, &'static str);
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({"message":self.1,"mode":"fixture_protocol_only","live_signing":false})),
        )
            .into_response()
    }
}
fn invalid(message: &'static str) -> Error {
    Error(StatusCode::BAD_REQUEST, message)
}
fn reject(message: &'static str) -> Error {
    Error(StatusCode::FORBIDDEN, message)
}
async fn guard(State(s): State<Arc<Signer>>, request: Request, next: Next) -> Response {
    let token = request
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "));
    if !token.is_some_and(|v| {
        bool::from(Sha256::digest(v.as_bytes()).ct_eq(&Sha256::digest(s.token.as_bytes())))
    }) {
        return Error(
            StatusCode::UNAUTHORIZED,
            "fixture transport credential required",
        )
        .into_response();
    }
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert("cache-control", HeaderValue::from_static("no-store"));
    response
}
fn persist(path: &FsPath, journal: &Journal) -> Result<(), Error> {
    let bytes = serde_json::to_vec(journal).map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "fixture persistence unavailable",
        )
    })?;
    let temp = path.with_extension("new");
    let mut file = std::fs::File::create(&temp).map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "fixture persistence unavailable",
        )
    })?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| {
            Error(
                StatusCode::SERVICE_UNAVAILABLE,
                "fixture persistence unavailable",
            )
        })?;
    std::fs::rename(&temp, path).map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "fixture persistence unavailable",
        )
    })?;
    #[cfg(unix)]
    std::fs::File::open(
        path.parent()
            .ok_or_else(|| invalid("fixture state path invalid"))?,
    )
    .and_then(|d| d.sync_all())
    .map_err(|_| {
        Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "fixture persistence unavailable",
        )
    })?;
    Ok(())
}
async fn capabilities(
    State(s): State<Arc<Signer>>,
    Path(profile): Path<String>,
) -> Result<Json<SignedCapabilities>, Error> {
    Ok(Json(
        SignedCapabilities::issue(&s.key, &s.environment, &profile).map_err(invalid)?,
    ))
}
async fn execute(
    State(s): State<Arc<Signer>>,
    body: Result<Json<CustomerProof>, JsonRejection>,
) -> Result<Json<Receipt>, Error> {
    let Json(proof) = body.map_err(|_| invalid("strict customer approval package required"))?;
    proof
        .verify(&s.environment, protocol::now())
        .map_err(reject)?;
    let a = &proof.approval;
    if a.customer_public_key == protocol::public(&s.key) {
        return Err(reject(
            "customer and provider protocol keys must be distinct",
        ));
    }
    let mut current = s.journal.lock().await;
    if let Some(previous) = current.operations.get(&a.operation_id) {
        if previous.proof.approval != *a {
            return Err(Error(
                StatusCode::CONFLICT,
                "operation identity already binds different approval",
            ));
        }
        if a.kind == Kind::Sign
            && current
                .bindings
                .get(&a.binding_id)
                .is_none_or(|b| b.revoked)
        {
            return Err(reject("binding revoked"));
        }
        return Ok(Json(previous.clone()));
    }
    let mut next = current.clone();
    match a.kind {
        Kind::Connect => {
            if next.bindings.contains_key(&a.binding_id) {
                return Err(Error(
                    StatusCode::CONFLICT,
                    "binding identity already exists",
                ));
            }
            next.bindings.insert(
                a.binding_id,
                Binding {
                    control: a.clone(),
                    revoked: false,
                },
            );
        }
        Kind::Sign | Kind::Revoke => {
            let binding = next
                .bindings
                .get_mut(&a.binding_id)
                .ok_or_else(|| reject("binding not connected"))?;
            if binding.revoked || !a.same_binding(&binding.control) {
                return Err(reject("binding revoked or control context changed"));
            }
            if a.kind == Kind::Sign && a.profile != "fixture_strict" {
                return Err(reject(
                    "observe-only signer cannot issue protocol signing results",
                ));
            }
            if a.kind == Kind::Revoke {
                binding.revoked = true;
            }
        }
    }
    let receipt = Receipt::issue(proof, &s.key).map_err(invalid)?;
    next.operations
        .insert(receipt.proof.approval.operation_id, receipt.clone());
    persist(&s.path, &next)?;
    *current = next;
    Ok(Json(receipt))
}
async fn lookup(
    State(s): State<Arc<Signer>>,
    Path(id): Path<Uuid>,
) -> Result<Json<Receipt>, Error> {
    s.journal
        .lock()
        .await
        .operations
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "fixture operation not observed",
        ))
}
async fn health(State(s): State<Arc<Signer>>) -> Json<Value> {
    Json(
        json!({"status":"ready","environment":s.environment,"service":"azums-signer-fixture","live_signing":false,"independent_custody_certified":false}),
    )
}
async fn provision_wallet(
    State(s): State<Arc<Signer>>,
    body: Result<Json<protocol::wallet::Provision>, JsonRejection>,
) -> Result<Json<protocol::wallet::WalletReceipt>, Error> {
    let Json(request) = body.map_err(|_| invalid("strict fixture wallet request required"))?;
    request.validate(&s.environment).map_err(invalid)?;
    let mut current = s.journal.lock().await;
    if let Some(prior) = current.wallets.get(&request.wallet_id) {
        if prior.request != request {
            return Err(Error(
                StatusCode::CONFLICT,
                "wallet identity binds different request",
            ));
        }
        return Ok(Json(prior.clone()));
    }
    let binding = current
        .bindings
        .get(&request.binding_id)
        .ok_or_else(|| reject("customer control binding required"))?;
    if binding.revoked || !request.matches_control(&binding.control) {
        return Err(reject("binding revoked, observe-only or context mismatch"));
    }
    if current.wallets.values().any(|w| {
        w.request.organization_id == request.organization_id
            && w.request.network_id == request.network_id
            && w.request.customer_reference == request.customer_reference
    }) {
        return Err(Error(
            StatusCode::CONFLICT,
            "customer already mapped on this network",
        ));
    }
    if request.fixture_scenario == "unavailable_before_create" {
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "simulated unavailable result; outcome not asserted",
        ));
    }
    let receipt = protocol::wallet::WalletReceipt::issue(request, &s.key).map_err(invalid)?;
    let mut next = current.clone();
    next.wallets
        .insert(receipt.request.wallet_id, receipt.clone());
    persist(&s.path, &next)?;
    *current = next;
    if receipt.request.fixture_scenario == "commit_then_timeout" {
        // Persist first, release the journal, then exceed the adapter's actual
        // three-second HTTP timeout. Lookup remains available during the delay.
        drop(current);
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        return Err(Error(
            StatusCode::SERVICE_UNAVAILABLE,
            "simulated response lost after persistence",
        ));
    }
    Ok(Json(receipt))
}
async fn lookup_wallet(
    State(s): State<Arc<Signer>>,
    Path(id): Path<Uuid>,
) -> Result<Json<protocol::wallet::WalletReceipt>, Error> {
    s.journal
        .lock()
        .await
        .wallets
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "fixture wallet record not observed",
        ))
}
fn read_key(path: &FsPath) -> Result<Ed25519KeyPair, &'static str> {
    let raw = std::fs::read(path).map_err(|_| "fixture protocol key unavailable")?;
    Ed25519KeyPair::from_pkcs8(&raw).map_err(|_| "invalid fixture protocol key")
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CctpSource {
    source_payout_id: Uuid,
}
async fn issue_outcome_receipt(
    State(s): State<Arc<Signer>>,
    body: Result<Json<protocol::evidence::Material>, JsonRejection>,
) -> Result<Json<protocol::evidence::Signed>, Error> {
    let Json(material) = body.map_err(|_| invalid("strict receipt material required"))?;
    material.validate(&s.environment).map_err(invalid)?;
    if material.statement.issued_at_epoch > protocol::now().saturating_add(30) {
        return Err(invalid("receipt capture time is in the future"));
    }
    let key = s.receipt_key.as_ref().ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "receipt issuer unavailable",
    ))?;
    if protocol::public(key) == protocol::public(&s.key)
        || protocol::public(key) == protocol::public(&s.sponsor_key)
        || protocol::public(key) == protocol::public(&s.base_sponsor_key)
    {
        return Err(reject(
            "receipt key must be separate from provider and fee keys",
        ));
    }
    let mut current = s.journal.lock().await;
    if let Some(old) = current.outcome_receipts.get(&material.statement.receipt_id) {
        if old.statement != material.statement {
            return Err(Error(
                StatusCode::CONFLICT,
                "receipt identity already binds another statement",
            ));
        }
        return Ok(Json(old.clone()));
    }
    let signed = protocol::evidence::Signed::issue(material.statement, key, &s.environment)
        .map_err(invalid)?;
    let mut next = current.clone();
    next.outcome_receipts
        .insert(signed.statement.receipt_id, signed.clone());
    persist(&s.path, &next)?;
    *current = next;
    Ok(Json(signed))
}
async fn lookup_outcome_receipt(
    State(s): State<Arc<Signer>>,
    Path(id): Path<Uuid>,
) -> Result<Json<protocol::evidence::Signed>, Error> {
    s.journal
        .lock()
        .await
        .outcome_receipts
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "receipt not retained at issuer",
        ))
}
async fn attest_cctp(
    State(s): State<Arc<Signer>>,
    body: std::result::Result<Json<CctpSource>, JsonRejection>,
) -> Result<Json<protocol::cctp::Attestation>, Error> {
    let Json(v) = body.map_err(|_| invalid("strict CCTP source required"))?;
    let journal = s.journal.lock().await;
    let source = journal
        .payouts
        .get(&v.source_payout_id)
        .ok_or_else(|| reject("retained signed source required"))?;
    Ok(Json(
        protocol::cctp::Attestation::issue(source, &s.key).map_err(invalid)?,
    ))
}
async fn sign_payout(
    State(s): State<Arc<Signer>>,
    body: std::result::Result<Json<protocol::payout::Proof>, JsonRejection>,
) -> Result<Json<protocol::payout::Signed>, Error> {
    let Json(proof) = body.map_err(|_| invalid("strict payout proof required"))?;
    proof
        .verify(&s.environment, protocol::now())
        .map_err(invalid)?;
    let mut current = s.journal.lock().await;
    if let Some(prior) = current.payouts.get(&proof.template.payout_id) {
        if prior.proof != proof {
            return Err(Error(
                StatusCode::CONFLICT,
                "payout identity binds different proof",
            ));
        }
        return Ok(Json(prior.clone()));
    }
    let binding = current
        .bindings
        .get(&proof.template.binding_id)
        .ok_or_else(|| reject("customer binding required"))?;
    let wallet = current
        .wallets
        .get(&proof.template.wallet_id)
        .ok_or_else(|| reject("customer wallet required"))?;
    if binding.revoked
        || !proof.template.matches_control(&binding.control)
        || wallet.request.binding_id != proof.template.binding_id
        || wallet.request.organization_id != proof.template.organization_id
        || wallet.request.network_id != proof.template.network_id
        || wallet.request.customer_public_key != proof.template.customer_public_key
    {
        return Err(reject(
            "payout customer mapping, binding or authority differs",
        ));
    }
    if current.payouts.values().any(|p| {
        p.proof.template.organization_id == proof.template.organization_id
            && p.proof.template.wallet_id == proof.template.wallet_id
            && p.proof.template.sequence == proof.template.sequence
    }) {
        return Err(Error(
            StatusCode::CONFLICT,
            "fixture wallet sequence already signed",
        ));
    }
    let signed = if proof.template.base_sponsorship.is_some() {
        protocol::payout::Signed::issue_sponsored(proof, &s.key, &s.base_sponsor_key)
    } else if proof.template.sponsorship.is_some() {
        protocol::payout::Signed::issue_sponsored(proof, &s.key, &s.sponsor_key)
    } else {
        protocol::payout::Signed::issue(proof, &s.key)
    }
    .map_err(invalid)?;
    let mut next = current.clone();
    next.payouts
        .insert(signed.proof.template.payout_id, signed.clone());
    persist(&s.path, &next)?;
    *current = next;
    Ok(Json(signed))
}
fn init(directory: &str, prefix: &str) -> Result<(), &'static str> {
    let directory = FsPath::new(directory);
    std::fs::create_dir_all(directory).map_err(|_| "fixture key directory unavailable")?;
    let private = directory.join(format!("{prefix}_private.pk8"));
    let public = directory.join(format!("{prefix}_public.hex"));
    if !private.exists() {
        let bytes = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| "fixture key generation unavailable")?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&private)
            .map_err(|_| "fixture key file unavailable")?;
        file.write_all(bytes.as_ref())
            .and_then(|_| file.sync_all())
            .map_err(|_| "fixture key write failed")?;
    }
    let key = read_key(&private)?;
    let value = protocol::public(&key);
    if public.exists() {
        if std::fs::read_to_string(&public)
            .map_err(|_| "fixture public key unavailable")?
            .trim()
            != value
        {
            return Err("fixture public/private key mismatch");
        }
    } else {
        std::fs::write(&public, &value).map_err(|_| "fixture public key write failed")?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for path in [&private, &public] {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o444))
                .map_err(|_| "fixture permissions failed")?;
        }
    }
    println!(
        "{}",
        json!({"public_key":value,"key_kind":"fixture_protocol_ed25519","customer_asset_key":false})
    );
    Ok(())
}
#[tokio::main]
async fn main() -> Result<(), &'static str> {
    let command = std::env::args().nth(1).unwrap_or_else(|| "serve".into());
    if command == "init-receipt" {
        return init(
            &std::env::args()
                .nth(2)
                .ok_or("receipt key output directory required")?,
            "receipt",
        );
    }
    if command == "init-base-sponsor" {
        return init(
            &std::env::args()
                .nth(2)
                .ok_or("fixture output directory required")?,
            "base_sponsor",
        );
    }
    if command == "init-sponsor" {
        return init(
            &std::env::args()
                .nth(2)
                .ok_or("fixture output directory required")?,
            "sponsor",
        );
    }
    if command == "init-provider" || command == "init-customer" {
        return init(
            &std::env::args()
                .nth(2)
                .ok_or("fixture output directory required")?,
            if command == "init-provider" {
                "provider"
            } else {
                "customer"
            },
        );
    }
    let environment = std::env::var("AZUMS_ENV").map_err(|_| "fixture environment required")?;
    if !matches!(environment.as_str(), "local" | "sandbox")
        || std::env::var("AZUMS_SIGNER_FIXTURE_ENABLED").as_deref() != Ok("true")
    {
        return Err("signer fixture restricted to explicitly enabled development");
    }
    if command == "approve-cctp-mint-offline" {
        let mut raw = Vec::new();
        std::io::stdin()
            .take(4097)
            .read_to_end(&mut raw)
            .map_err(|_| "mint input unavailable")?;
        if raw.len() > 4096 {
            return Err("mint input exceeds limit");
        }
        let template: protocol::cctp::Mint =
            serde_json::from_slice(&raw).map_err(|_| "strict CCTP mint template required")?;
        let path = std::env::var("AZUMS_CUSTOMER_PROTOCOL_KEY_FILE")
            .unwrap_or_else(|_| "/run/customer.pk8".into());
        let proof = protocol::cctp::approve_mint(
            template,
            &read_key(FsPath::new(&path))?,
            &environment,
            protocol::now(),
        )?;
        println!(
            "{}",
            serde_json::to_string(&proof).map_err(|_| "mint proof serialization")?
        );
        return Ok(());
    }
    if command == "approve-treasury-offline" {
        let mut raw = Vec::new();
        std::io::stdin()
            .take(4097)
            .read_to_end(&mut raw)
            .map_err(|_| "challenge input unavailable")?;
        if raw.len() > 4096 {
            return Err("treasury challenge exceeds limit");
        }
        let challenge: protocol::treasury::Challenge =
            serde_json::from_slice(&raw).map_err(|_| "strict treasury challenge required")?;
        let key_path = std::env::var("AZUMS_CUSTOMER_PROTOCOL_KEY_FILE")
            .unwrap_or_else(|_| "/run/customer.pk8".into());
        let key = read_key(FsPath::new(&key_path))?;
        let signature = challenge.sign(&key, &environment, protocol::now())?;
        println!("{}", serde_json::json!({"customer_signature":signature}));
        return Ok(());
    }
    if matches!(
        command.as_str(),
        "approve" | "approve-offline" | "lookup" | "approve-payout" | "approve-payout-offline"
    ) {
        let adapter = protocol::client::Adapter::load(&environment)?;
        if command == "lookup" {
            let id = Uuid::parse_str(&std::env::args().nth(2).ok_or("operation UUID required")?)
                .map_err(|_| "invalid operation UUID")?;
            let receipt = adapter.lookup(id).await?;
            println!(
                "{}",
                serde_json::to_string(&receipt).map_err(|_| "fixture output failed")?
            );
            return Ok(());
        }
        let mut raw = Vec::new();
        std::io::stdin()
            .take(4097)
            .read_to_end(&mut raw)
            .map_err(|_| "approval input unavailable")?;
        if raw.len() > 4096 {
            return Err("approval package exceeds limit");
        }
        if command.starts_with("approve-payout") {
            let template: protocol::payout::Template =
                serde_json::from_slice(&raw).map_err(|_| "strict payout template required")?;
            template.validate(&environment, protocol::now())?;
            let key = read_key(FsPath::new(
                &std::env::var("AZUMS_CUSTOMER_PROTOCOL_KEY_FILE")
                    .unwrap_or_else(|_| "/run/customer.pk8".into()),
            ))?;
            if template.customer_public_key != protocol::public(&key) {
                return Err("payout belongs to another customer");
            }
            let proof = protocol::payout::Proof {
                customer_signature: protocol::sign(&key, "payout-template-v1", &template)?,
                template,
            };
            let result = if command == "approve-payout-offline" {
                serde_json::to_value(proof)
            } else {
                serde_json::to_value(adapter.sign_payout(proof).await?)
            }
            .map_err(|_| "payout output failed")?;
            println!("{result}");
            return Ok(());
        }
        let approval: Approval =
            serde_json::from_slice(&raw).map_err(|_| "strict approval package required")?;
        approval.validate(&environment, protocol::now())?;
        let key = read_key(FsPath::new(
            &std::env::var("AZUMS_CUSTOMER_PROTOCOL_KEY_FILE")
                .unwrap_or_else(|_| "/run/customer.pk8".into()),
        ))?;
        if approval.customer_public_key != protocol::public(&key) {
            return Err("approval does not belong to this customer fixture key");
        }
        let proof = CustomerProof {
            customer_signature: protocol::sign(&key, "approval", &approval)?,
            approval,
        };
        let result = if command == "approve-offline" {
            serde_json::to_value(proof)
        } else {
            serde_json::to_value(adapter.execute(proof).await?)
        }
        .map_err(|_| "fixture output failed")?;
        println!("{result}");
        return Ok(());
    }
    if command != "serve" {
        return Err("unsupported fixture command");
    }
    let key = read_key(FsPath::new(
        &std::env::var("AZUMS_SIGNER_PRIVATE_KEY_FILE")
            .map_err(|_| "provider fixture key required")?,
    ))?;
    let token = std::fs::read_to_string(
        std::env::var("AZUMS_SIGNER_TRANSPORT_TOKEN_FILE")
            .map_err(|_| "fixture transport credential required")?,
    )
    .map_err(|_| "fixture credential unavailable")?;
    protocol::decode(token.trim(), 32)?;
    let path = PathBuf::from(
        std::env::var("AZUMS_SIGNER_JOURNAL_FILE")
            .unwrap_or_else(|_| "/var/lib/azums-signer/journal.json".into()),
    );
    let journal = if path.exists() {
        serde_json::from_slice::<Journal>(
            &std::fs::read(&path).map_err(|_| "fixture journal unavailable")?,
        )
        .map_err(|_| "fixture journal invalid")?
    } else {
        Journal {
            environment: environment.clone(),
            bindings: BTreeMap::new(),
            operations: BTreeMap::new(),
            wallets: BTreeMap::new(),
            payouts: BTreeMap::new(),
            outcome_receipts: BTreeMap::new(),
        }
    };
    if journal.environment != environment {
        return Err("fixture journal environment mismatch");
    }
    let state = Arc::new(Signer {
        environment,
        token: token.trim().into(),
        key,
        receipt_key: std::env::var("AZUMS_RECEIPT_PRIVATE_KEY_FILE")
            .ok()
            .map(|p| read_key(FsPath::new(&p)))
            .transpose()?,
        base_sponsor_key: read_key(FsPath::new(
            &std::env::var("AZUMS_BASE_SPONSOR_PRIVATE_KEY_FILE")
                .map_err(|_| "Base sponsor key configuration required")?,
        ))?,
        sponsor_key: read_key(FsPath::new(
            &std::env::var("AZUMS_SPONSOR_PRIVATE_KEY_FILE")
                .map_err(|_| "sponsor key configuration required")?,
        ))?,
        journal: Mutex::new(journal),
        path,
    });
    let protected = Router::new()
        .route("/v1/capabilities/{profile}", get(capabilities))
        .route("/v1/execute", post(execute))
        .route("/v1/operations/{id}", get(lookup))
        .route("/v1/wallets/provision", post(provision_wallet))
        .route("/v1/wallets/{id}", get(lookup_wallet))
        .route("/v1/payouts/sign", post(sign_payout))
        .route("/v1/cctp/attest", post(attest_cctp))
        .route(
            "/v1/outcome-receipts",
            post(issue_outcome_receipt).layer(DefaultBodyLimit::max(2_097_152)),
        )
        .route("/v1/outcome-receipts/{id}", get(lookup_outcome_receipt))
        .route_layer(middleware::from_fn_with_state(state.clone(), guard));
    let app = Router::new()
        .route("/health/ready", get(health))
        .merge(protected)
        .with_state(state)
        .layer(DefaultBodyLimit::max(4096));
    let listener = tokio::net::TcpListener::bind(
        std::env::var("AZUMS_SIGNER_BIND").unwrap_or_else(|_| "0.0.0.0:8082".into()),
    )
    .await
    .map_err(|_| "fixture bind failed")?;
    axum::serve(listener, app)
        .await
        .map_err(|_| "fixture server failed")
}
