//! Turnkey request stamping and customer-isolated test provisioning.
//! Platform credentials cannot be used by the customer signing interface.
use crate::{Result, bounded_json_body, client, native::hex, test_environment};
use data_encoding::{BASE64, BASE64URL_NOPAD};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::OpenOptions,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

// Turnkey's documented P256 X-Stamp protocol, using ring instead of the SDK's
// vulnerable crypto-bigint dependency. No custom elliptic-curve arithmetic.
struct TurnkeyP256ApiKey {
    key: EcdsaKeyPair,
}
struct StampHeader {
    name: &'static str,
    value: String,
}
impl TurnkeyP256ApiKey {
    fn from_credential(c: &Credential) -> Result<Self> {
        let bytes = BASE64
            .decode(c.private_key_pkcs8.as_bytes())
            .map_err(|_| "invalid Turnkey private credential encoding")?;
        let key = EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_ASN1_SIGNING,
            &bytes,
            &SystemRandom::new(),
        )
        .map_err(|_| "invalid Turnkey P256 credential")?;
        let value = Self { key };
        if hex(&value.compressed_public_key()) != c.public_key {
            return Err("Turnkey public and private credential mismatch");
        }
        Ok(value)
    }
    fn compressed_public_key(&self) -> Vec<u8> {
        let point = self.key.public_key().as_ref();
        let mut out = vec![2 + (point[64] & 1)];
        out.extend_from_slice(&point[1..33]);
        out
    }
    fn stamp(&self, body: &[u8]) -> Result<StampHeader> {
        let signature = self
            .key
            .sign(&SystemRandom::new(), body)
            .map_err(|_| "Turnkey request stamping failed")?;
        let stamp = json!({"publicKey":hex(&self.compressed_public_key()),"signature":hex(signature.as_ref()),"scheme":"SIGNATURE_SCHEME_TK_API_P256"});
        let bytes = serde_json::to_vec(&stamp).map_err(|_| "Turnkey stamp encoding failed")?;
        Ok(StampHeader {
            name: "X-Stamp",
            value: BASE64URL_NOPAD.encode(&bytes),
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Credential {
    role: String,
    organization_id: Option<uuid::Uuid>,
    public_key: String,
    private_key_pkcs8: String,
}

pub fn generate_key(path: &Path, role: &str) -> Result<()> {
    if !matches!(role, "platform_staging" | "customer_local") {
        return Err("explicit staging platform or local customer credential role required");
    }
    let document =
        EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new())
            .map_err(|_| "Turnkey local credential generation failed")?;
    let key = EcdsaKeyPair::from_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        document.as_ref(),
        &SystemRandom::new(),
    )
    .map_err(|_| "generated credential invalid")?;
    let key = TurnkeyP256ApiKey { key };
    let credential = Credential {
        role: role.to_owned(),
        organization_id: None,
        public_key: hex(&key.compressed_public_key()),
        private_key_pkcs8: BASE64.encode(document.as_ref()),
    };
    let raw = serde_json::to_vec(&credential).map_err(|_| "credential encoding failed")?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|_| "private credential path must be new and accessible")?;
    file.write_all(&raw)
        .map_err(|_| "private credential could not be saved")?;
    Ok(())
}

pub struct Turnkey {
    http: reqwest::Client,
    key: TurnkeyP256ApiKey,
    pub organization: uuid::Uuid,
    role: String,
    #[cfg(feature = "local-lab")]
    lab: Option<crate::local_lab::LocalEndpoint>,
}
impl Turnkey {
    pub fn load(environment: &str, path: &Path) -> Result<Self> {
        test_environment(environment)?;
        let raw = std::fs::read(path).map_err(|_| "Turnkey credential unavailable")?;
        if raw.len() > 8192 {
            return Err("Turnkey configuration exceeds bound");
        }
        let c: Credential =
            serde_json::from_slice(&raw).map_err(|_| "invalid Turnkey private configuration")?;
        if !matches!(c.role.as_str(), "platform_staging" | "customer_local") {
            return Err("unknown Turnkey credential role");
        }
        let key = TurnkeyP256ApiKey::from_credential(&c)
            .map_err(|_| "Turnkey credential validation failed")?;
        Ok(Self {
            http: client()?,
            key,
            organization: c
                .organization_id
                .ok_or("Turnkey organization binding required")?,
            role: c.role,
            #[cfg(feature = "local-lab")]
            lab: None,
        })
    }
    async fn response(&self, path: &str, body: Value) -> Result<(u16, Value)> {
        let (status, value, _) = self.response_with_clock(path, body).await?;
        Ok((status, value))
    }
    async fn response_with_clock(
        &self,
        path: &str,
        body: Value,
    ) -> Result<(u16, Value, Option<String>)> {
        let bytes = serde_json::to_vec(&body).map_err(|_| "Turnkey request encoding failed")?;
        if bytes.len() > 32768 {
            return Err("Turnkey request exceeds bound");
        }
        let stamp = self
            .key
            .stamp(&bytes)
            .map_err(|_| "Turnkey request authorization failed")?;
        #[cfg(feature = "local-lab")]
        if let Some(lab) = &self.lab {
            let response=lab.request("/turnkey",None,serde_json::json!({"path":path,"body":body,"stamp_name":stamp.name,"stamp":stamp.value})).await?;
            let status = response["status"]
                .as_u64()
                .filter(|v| (100..=599).contains(v))
                .ok_or("isolated provider status missing")?;
            return Ok((
                status as u16,
                response["body"].clone(),
                response["date_header"].as_str().map(str::to_owned),
            ));
        }
        let response = self
            .http
            .post(format!("https://api.turnkey.com{path}"))
            .header(stamp.name, stamp.value)
            .header("content-type", "application/json")
            .body(bytes)
            .send()
            .await
            .map_err(|_| "Turnkey transport unavailable")?;
        let status = response.status();
        let date = response
            .headers()
            .get(reqwest::header::DATE)
            .and_then(|v| v.to_str().ok())
            .filter(|v| v.len() <= 64)
            .map(str::to_owned);
        let value = bounded_json_body(response).await?;
        Ok((status.as_u16(), value, date))
    }
    /// One authenticated query, never a submit. Date remains tied to the fixed
    /// HTTPS provider response; callers must validate its clock and identity.
    pub async fn platform_clock_observation(&self) -> Result<(Value, String)> {
        if self.role != "platform_staging" {
            return Err("platform staging reader required");
        }
        let (status, value, date) = self
            .response_with_clock(
                "/public/v1/query/whoami",
                json!({"organizationId":self.organization}),
            )
            .await?;
        if status != 200 || value["organizationId"] != self.organization.to_string() {
            return Err("authenticated provider clock identity unavailable");
        }
        Ok((
            value,
            date.ok_or("authenticated provider Date header unavailable")?,
        ))
    }
    pub(crate) async fn request(&self, path: &str, body: Value) -> Result<Value> {
        let (status, value) = self.response(path, body).await?;
        if !(200..300).contains(&status) {
            if permission_rejection(status, &value) {
                return Err("Turnkey operation denied for authenticated principal");
            }
            return Err("Turnkey request rejected without conclusive permission evidence");
        }
        Ok(value)
    }
    #[cfg(feature = "local-lab")]
    pub fn with_isolated_lab(mut self, endpoint: crate::local_lab::LocalEndpoint) -> Self {
        self.http = endpoint.client();
        self.lab = Some(endpoint);
        self
    }
    pub(crate) fn public_key(&self) -> String {
        hex(&self.key.compressed_public_key())
    }
    pub(crate) fn export_recipient_public(&self) -> String {
        hex(self.key.key.public_key().as_ref())
    }
    /// Bind only the separate device-local credential to the original child.
    pub(crate) fn bind_customer(
        path: &Path,
        child: uuid::Uuid,
        public_sha256: &str,
    ) -> Result<Self> {
        let raw = std::fs::read(path).map_err(|_| "customer credential unavailable")?;
        if raw.len() > 8192 {
            return Err("customer configuration exceeds bound");
        }
        let c: Credential =
            serde_json::from_slice(&raw).map_err(|_| "invalid customer-local configuration")?;
        if c.role != "customer_local"
            || crate::digest(c.public_key.as_bytes()) != public_sha256
            || c.organization_id.is_some_and(|v| v != child)
        {
            return Err("original independent customer credential binding required");
        }
        // Bind in this device-local proof only; never overwrite the original key.
        Ok(Self {
            http: client()?,
            key: TurnkeyP256ApiKey::from_credential(&c)?,
            organization: child,
            role: c.role,
            #[cfg(feature = "local-lab")]
            lab: None,
        })
    }
    /// Retains only status/error categories, never an unexpected export bundle.
    pub(crate) async fn denial_evidence(
        &self,
        child: uuid::Uuid,
        path: &str,
        kind: &str,
        params: Value,
    ) -> Result<Value> {
        if self.role != "platform_staging" || child == self.organization {
            return Err("independent authenticated platform denial context required");
        }
        let (status, value) = self
            .response(path, Self::activity(child, kind, params)?)
            .await?;
        let codes: Vec<&str> = value
            .get("details")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.get("turnkeyErrorCode").and_then(Value::as_str))
            .filter(|v| v.len() <= 80 && v.bytes().all(|b| b.is_ascii_uppercase() || b == b'_'))
            .collect();
        Ok(json!({
            "http_status":status,
            "error_codes":codes,
            "conclusive_permission_denial":permission_rejection(status,&value),
            "activity_status":value.pointer("/activity/status").and_then(Value::as_str),
            "activity_id":value.pointer("/activity/id").and_then(Value::as_str),
            "export_bundle_retained":false
        }))
    }
    pub async fn whoami(&self) -> Result<Value> {
        self.request(
            "/public/v1/query/whoami",
            json!({"organizationId":self.organization}),
        )
        .await
    }
    pub async fn read_activity(&self, id: uuid::Uuid) -> Result<Value> {
        self.request(
            "/public/v1/query/get_activity",
            json!({"organizationId":self.organization,"activityId":id}),
        )
        .await
    }
    /// Bounded reconciliation for the first staging customer only. A full page
    /// is incomplete: do not guess cursor ordering or authorize continuation.
    /// No submit, policy mutation, signing or financial operation occurs here.
    pub async fn continuation_inventory(&self) -> Result<(Vec<Value>, Vec<uuid::Uuid>)> {
        if self.role != "platform_staging" {
            return Err("platform read-only reconciliation identity required");
        }
        let activities = self
            .request(
                "/public/v1/query/list_activities",
                json!({"organizationId":self.organization,"paginationOptions":{"limit":"100"}}),
            )
            .await?;
        let children = self
            .request(
                "/public/v1/query/list_suborgs",
                json!({"organizationId":self.organization,"paginationOptions":{"limit":"100"}}),
            )
            .await?;
        continuation_inventory_values(self.organization, &activities, &children)
    }
    /// Read only. This never adds a child policy or grants signing permission.
    pub async fn read_customer_activity(&self, child: uuid::Uuid, id: uuid::Uuid) -> Result<Value> {
        if self.role != "platform_staging" || child == self.organization {
            return Err("customer read context required");
        }
        self.request(
            "/public/v1/query/get_activity",
            json!({"organizationId":child,"activityId":id}),
        )
        .await
    }
    pub async fn policies(&self) -> Result<Value> {
        self.request(
            "/public/v1/query/list_policies",
            json!({"organizationId":self.organization}),
        )
        .await
    }
    /// Read every child page before a manually authorized one-off operation.
    /// No creation, approval, signing or credential mutation is performed.
    pub async fn suborganization_snapshot(&self) -> Result<Vec<uuid::Uuid>> {
        let mut children = std::collections::BTreeSet::new();
        let mut cursor: Option<String> = None;
        for _ in 0..100 {
            let mut pagination = json!({"limit":"100"});
            if let Some(ref after) = cursor {
                pagination["after"] = json!(after);
            }
            let page = self
                .request(
                    "/public/v1/query/list_suborgs",
                    json!({"organizationId":self.organization,"paginationOptions":pagination}),
                )
                .await?;
            let ids = page["organizationIds"]
                .as_array()
                .filter(|v| v.len() <= 100)
                .ok_or("bounded complete child page required")?;
            for value in ids {
                let id = value
                    .as_str()
                    .and_then(|s| uuid::Uuid::parse_str(s).ok())
                    .ok_or("invalid provider child identity")?;
                if id == self.organization || !children.insert(id) {
                    return Err("provider pagination repeated an identity");
                }
            }
            if ids.len() < 100 {
                return Ok(children.into_iter().collect());
            }
            cursor = ids.last().and_then(Value::as_str).map(str::to_owned);
        }
        Err("child snapshot incomplete; do not authorize creation")
    }
    pub async fn accounts(&self, organization: uuid::Uuid, wallet: uuid::Uuid) -> Result<Value> {
        self.request(
            "/public/v1/query/list_wallet_accounts",
            json!({"organizationId":organization,"walletId":wallet}),
        )
        .await
    }
    pub async fn find_customer_credential(&self, credential: &str) -> Result<Value> {
        if credential.len() > 2048 {
            return Err("bounded customer credential ID required");
        }
        self.request("/public/v1/query/list_suborgs",json!({"organizationId":self.organization,"filterType":"CREDENTIAL_ID","filterValue":credential})).await
    }
    /// Reconcile API-key enrollment by the original registered public key.
    pub async fn find_browser_customer(&self, public_key: &str) -> Result<Value> {
        if public_key.len() != 66 || !public_key.bytes().all(|v| v.is_ascii_hexdigit()) {
            return Err("canonical compressed browser P256 key required");
        }
        self.request("/public/v1/query/list_suborgs",json!({"organizationId":self.organization,"filterType":"PUBLIC_KEY","filterValue":public_key})).await
    }
    /// Construct the one immutable customer-key provisioning request. The caller
    /// must durably retain this exact body before claiming a provider dispatch.
    /// Loading a staging credential does not itself grant a provider policy.
    pub fn browser_provisioning_body(
        &self,
        enrollment: uuid::Uuid,
        uncompressed_public: &str,
        timestamp_ms: u64,
    ) -> Result<Value> {
        if self.role != "platform_staging" || self.organization.is_nil() {
            return Err("restricted staging browser provisioning identity required");
        }
        let compressed = crate::browser_key::validate_public_key(uncompressed_public)?;
        if compressed == self.public_key() {
            return Err("browser customer key must be independent of the platform credential");
        }
        if !(1_000_000_000_000..10_000_000_000_000).contains(&timestamp_ms) {
            return Err("canonical browser provisioning timestamp required");
        }
        Ok(json!({"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8",
            "organizationId":self.organization,"timestampMs":timestamp_ms.to_string(),
            "parameters":crate::browser_oneoff::parameters(enrollment,uncompressed_public)?}))
    }
    /// Submit only the previously frozen browser-key creation body, once. This
    /// adapter has no retry, timestamp regeneration, policy mutation or signing
    /// operation. Uncertainty must be reconciled by the durable caller.
    pub async fn submit_browser_provisioning(
        &self,
        enrollment: uuid::Uuid,
        public: &str,
        body: &Value,
    ) -> Result<Value> {
        let timestamp = provisioning_timestamp(body)?;
        if body != &self.browser_provisioning_body(enrollment, public, timestamp)? {
            return Err("browser provisioning must retain the exact frozen creation body");
        }
        let bytes = serde_json::to_vec(body).map_err(|_| "browser provisioning encoding failed")?;
        if bytes.len() > 32768 {
            return Err("browser provisioning request exceeds bound");
        }
        let stamp = self.key.stamp(&bytes)?;
        #[cfg(feature = "local-lab")]
        const PATH: &str = "/public/v1/submit/create_sub_organization";
        #[cfg(feature = "local-lab")]
        if let Some(lab) = &self.lab {
            let response = lab
                .request(
                    "/turnkey",
                    None,
                    json!({"path":PATH,"body":body,"stamp_name":stamp.name,"stamp":stamp.value}),
                )
                .await?;
            let status = response["status"]
                .as_u64()
                .filter(|s| (100..=599).contains(s))
                .ok_or("isolated browser provisioning status missing")?;
            return provisioning_response(status as u16, response["body"].clone());
        }
        let http = reqwest::Client::builder()
            .https_only(true)
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("Azums-Customer-Browser-Provisioning/1")
            .build()
            .map_err(|_| "browser provisioning TLS client unavailable")?;
        let response = http
            .post("https://api.turnkey.com/public/v1/submit/create_sub_organization")
            .header(stamp.name, stamp.value)
            .header("content-type", "application/json")
            .body(bytes)
            .send()
            .await
            .map_err(
                |_| "browser provisioning result uncertain; reconcile the original without retry",
            )?;
        let status = response.status().as_u16();
        provisioning_response(status, bounded_json_body(response).await?)
    }
    /// Read at most ten documented 100-item pages of V8 creation activities.
    /// Duplicate IDs, a full final page or conflicting identities are incomplete
    /// evidence; callers must retain an uncertain outcome instead of recreating.
    pub async fn browser_provisioning_activities(&self) -> Result<Vec<Value>> {
        if self.role != "platform_staging" || self.organization.is_nil() {
            return Err("restricted browser provisioning reader required");
        }
        let mut output = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut cursor: Option<uuid::Uuid> = None;
        for _ in 0..10 {
            let mut pagination = json!({"limit":"100"});
            if let Some(after) = cursor {
                pagination["after"] = json!(after);
            }
            let page = self
                .request(
                    "/public/v1/query/list_activities",
                    json!({
                        "organizationId":self.organization,
                        "filterByType":["ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"],
                        "paginationOptions":pagination
                    }),
                )
                .await?;
            let rows = browser_provisioning_page(self.organization, &page, &mut seen)?;
            cursor = rows
                .last()
                .map(|v| provisioning_uuid(&v["id"]))
                .transpose()?;
            let complete = rows.len() < 100;
            output.extend(rows);
            if complete {
                return Ok(output);
            }
        }
        Err("browser provisioning activity inventory incomplete; preserve original outcome")
    }
    /// Scale recovery searches a bounded prefix for the exact original service
    /// activity after PUBLIC_KEY lookup has independently resolved one child.
    /// A verified match does not require enumerating unrelated older history.
    /// Missing/out-of-bound evidence remains unknown and never permits a POST.
    pub async fn find_browser_provisioning_activity(
        &self,
        body: &Value,
        service_user: uuid::Uuid,
        verified_child: uuid::Uuid,
    ) -> Result<Option<uuid::Uuid>> {
        if self.role != "platform_staging"
            || self.organization.is_nil()
            || service_user.is_nil()
            || verified_child.is_nil()
            || verified_child == self.organization
            || body["organizationId"] != self.organization.to_string()
            || body["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
        {
            return Err("exact scale recovery identity required");
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut cursor = None;
        for _ in 0..10 {
            let mut pagination = json!({"limit":"100"});
            if let Some(after) = cursor {
                pagination["after"] = json!(after);
            }
            let page=self.request("/public/v1/query/list_activities",json!({"organizationId":self.organization,
              "filterByType":["ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"],"paginationOptions":pagination})).await?;
            let rows = browser_provisioning_page(self.organization, &page, &mut seen)?;
            if let Some(found) = browser_provisioning_exact_match(
                self.organization,
                service_user,
                verified_child,
                body,
                &rows,
            )? {
                return Ok(Some(found));
            }
            if rows.len() < 100 {
                return Ok(None);
            }
            cursor = rows
                .last()
                .map(|v| provisioning_uuid(&v["id"]))
                .transpose()?;
        }
        Err("original scale activity outside bounded search; preserve unknown without retry")
    }
    /// Read-only child policy inspection, without a signing or mutation probe.
    pub async fn browser_provisioning_child_policies(&self, child: uuid::Uuid) -> Result<Value> {
        if self.role != "platform_staging" || child.is_nil() || child == self.organization {
            return Err("independent browser customer policy read required");
        }
        let value = self
            .request(
                "/public/v1/query/list_policies",
                json!({"organizationId":child}),
            )
            .await?;
        let rows = value["policies"]
            .as_array()
            .filter(|v| v.len() <= 1000)
            .ok_or("bounded child policy response required")?;
        let mut seen = std::collections::BTreeSet::new();
        for row in rows {
            let id = provisioning_uuid(&row["policyId"])?;
            if !seen.insert(id)
                || !matches!(row["effect"].as_str(), Some("EFFECT_ALLOW" | "EFFECT_DENY"))
            {
                return Err("child policy identity or effect ambiguous");
            }
        }
        Ok(value)
    }
    pub async fn create_passkey_customer(
        &self,
        enrollment: uuid::Uuid,
        challenge: &str,
        origin: &str,
        attestation: &crate::passkey::Attestation,
    ) -> Result<Value> {
        if self.role != "platform_staging" {
            return Err("restricted platform provisioning credential required");
        }
        self.validate_platform_identity().await?;
        attestation.validate(challenge, origin)?;
        let parameters = json!({"subOrganizationName":format!("Azums {enrollment}"),"rootQuorumThreshold":1,"rootUsers":[{"userName":"Customer wallet owner","apiKeys":[],"authenticators":[attestation.root_authenticator(challenge)?],"oauthProviders":[]}],"disableEmailRecovery":true,"disableEmailAuth":true,"disableSmsAuth":true,"disableOtpEmailAuth":true,"wallet":{"walletName":"Customer wallets","accounts":[{"curve":"CURVE_ED25519","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/501'/0'/0'","addressFormat":"ADDRESS_FORMAT_SOLANA"},{"curve":"CURVE_SECP256K1","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/60'/0'/0/0","addressFormat":"ADDRESS_FORMAT_ETHEREUM"}]}});
        self.request(
            "/public/v1/submit/create_sub_organization",
            Self::activity(
                self.organization,
                "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8",
                parameters,
            )?,
        )
        .await
    }
    pub async fn inspect_passkey_customer(
        &self,
        child: uuid::Uuid,
        credential: &str,
        known_wallet: Option<uuid::Uuid>,
    ) -> Result<Value> {
        self.validate_platform_identity().await?;
        if child == self.organization {
            return Err("independent customer organization required");
        }
        let config = self.configs(child).await?;
        let users = self.users(child).await?;
        let users = users["users"]
            .as_array()
            .filter(|v| v.len() == 1)
            .ok_or("one customer root identity required")?;
        let user = &users[0];
        let root = user["userId"]
            .as_str()
            .and_then(|v| uuid::Uuid::parse_str(v).ok())
            .ok_or("customer root missing")?;
        if config
            .pointer("/configs/quorum/threshold")
            .and_then(Value::as_u64)
            != Some(1)
            || config.pointer("/configs/quorum/userIds") != Some(&json!([root]))
        {
            return Err("customer-exclusive root quorum not verified");
        }
        for field in ["apiKeys", "oauthProviders", "walletAuthenticators"] {
            if !user[field].as_array().is_some_and(Vec::is_empty) {
                return Err("unexpected alternate customer authorization credential");
            }
        }
        let authenticators = user["authenticators"]
            .as_array()
            .filter(|v| v.len() == 1)
            .ok_or("one customer-owned passkey required")?;
        if authenticators[0]["credentialId"] != credential {
            return Err("customer passkey differs from original enrollment");
        }
        let forbidden = [
            "FEATURE_NAME_ROOT_USER_EMAIL_RECOVERY",
            "FEATURE_NAME_EMAIL_RECOVERY",
            "FEATURE_NAME_EMAIL_AUTH",
            "FEATURE_NAME_SMS_AUTH",
            "FEATURE_NAME_OTP_EMAIL_AUTH",
            "FEATURE_NAME_AUTH_PROXY",
        ];
        let features = config
            .pointer("/configs/features")
            .and_then(Value::as_array)
            .ok_or("customer recovery configuration unavailable")?;
        if features
            .iter()
            .any(|v| v["name"].as_str().is_some_and(|s| forbidden.contains(&s)))
        {
            return Err("customer recovery override detected");
        }
        let wallets = self
            .request(
                "/public/v1/query/list_wallets",
                json!({"organizationId":child}),
            )
            .await?;
        let wallets = wallets["wallets"]
            .as_array()
            .filter(|v| v.len() == 1)
            .ok_or("one original customer wallet required")?;
        let wallet = wallets[0]["walletId"]
            .as_str()
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .ok_or("customer wallet ID missing")?;
        if known_wallet.is_some_and(|w| w != wallet) {
            return Err("original customer wallet changed");
        }
        let accounts = self.accounts(child, wallet).await?;
        let accounts = accounts["accounts"]
            .as_array()
            .filter(|v| v.len() == 2)
            .ok_or("both original customer accounts required")?;
        let mut verified = Vec::new();
        for (network, format, curve, path) in [
            (
                crate::Network::SolanaDevnet,
                "ADDRESS_FORMAT_SOLANA",
                "CURVE_ED25519",
                "m/44'/501'/0'/0'",
            ),
            (
                crate::Network::BaseSepolia,
                "ADDRESS_FORMAT_ETHEREUM",
                "CURVE_SECP256K1",
                "m/44'/60'/0'/0/0",
            ),
        ] {
            let a = accounts
                .iter()
                .find(|v| v["addressFormat"] == format)
                .ok_or("original network account missing")?;
            if a["curve"] != curve
                || a["path"] != path
                || a["walletId"] != wallet.to_string()
                || a["organizationId"] != child.to_string()
            {
                return Err("customer account binding mismatch");
            }
            let address = a["address"].as_str().ok_or("customer address missing")?;
            match network {
                crate::Network::SolanaDevnet => {
                    crate::native::solana_public(address)?;
                }
                crate::Network::BaseSepolia => {
                    crate::native::evm_address(address)?;
                }
            }
            let account = a["walletAccountId"]
                .as_str()
                .and_then(|s| uuid::Uuid::parse_str(s).ok())
                .ok_or("provider account ID missing")?;
            verified
                .push(json!({"provider_account_id":account,"network":network,"address":address}));
        }
        Ok(
            json!({"provider_suborganization":child,"provider_wallet":wallet,"customer_root":root,"credential_id":credential,"accounts":verified,"customer_exclusive_root_verified":true,"recovery_overrides_absent":true}),
        )
    }
    /// Read-only browser-key identity inspection. The platform credential never
    /// becomes a root, customer key holder or transfer authorizer.
    pub async fn inspect_browser_customer(
        &self,
        child: uuid::Uuid,
        public_key_compressed: &str,
        known_wallet: Option<uuid::Uuid>,
    ) -> Result<Value> {
        self.validate_platform_identity().await?;
        if child == self.organization {
            return Err("independent browser customer organization required");
        }
        let config = self.configs(child).await?;
        let users = self.users(child).await?;
        let root = browser_customer_root(&config, &users, public_key_compressed)?;
        let wallets = self
            .request(
                "/public/v1/query/list_wallets",
                json!({"organizationId":child}),
            )
            .await?;
        let wallets = wallets["wallets"]
            .as_array()
            .filter(|v| v.len() == 1)
            .ok_or("one original browser customer wallet required")?;
        let wallet = wallets[0]["walletId"]
            .as_str()
            .and_then(|v| uuid::Uuid::parse_str(v).ok())
            .filter(|v| !v.is_nil())
            .ok_or("browser customer wallet ID missing")?;
        if known_wallet.is_some_and(|v| v != wallet) {
            return Err("original browser customer wallet changed");
        }
        let accounts = self.accounts(child, wallet).await?;
        let accounts = accounts["accounts"]
            .as_array()
            .filter(|v| v.len() == 2)
            .ok_or("both original browser customer accounts required")?;
        let mut verified = Vec::new();
        let mut ids = std::collections::BTreeSet::new();
        for (network, format, curve, path) in [
            (
                crate::Network::SolanaDevnet,
                "ADDRESS_FORMAT_SOLANA",
                "CURVE_ED25519",
                "m/44'/501'/0'/0'",
            ),
            (
                crate::Network::BaseSepolia,
                "ADDRESS_FORMAT_ETHEREUM",
                "CURVE_SECP256K1",
                "m/44'/60'/0'/0/0",
            ),
        ] {
            let account = accounts
                .iter()
                .find(|v| v["addressFormat"] == format)
                .ok_or("original browser customer network account missing")?;
            if account["curve"] != curve
                || account["path"] != path
                || account["pathFormat"] != "PATH_FORMAT_BIP32"
                || account["walletId"] != wallet.to_string()
                || account["organizationId"] != child.to_string()
            {
                return Err("browser customer account binding mismatch");
            }
            let address = account["address"]
                .as_str()
                .ok_or("browser customer address missing")?;
            match network {
                crate::Network::SolanaDevnet => {
                    crate::native::solana_public(address)?;
                }
                crate::Network::BaseSepolia => {
                    crate::native::evm_address(address)?;
                }
            }
            let id = account["walletAccountId"]
                .as_str()
                .and_then(|v| uuid::Uuid::parse_str(v).ok())
                .filter(|v| !v.is_nil())
                .ok_or("browser provider account ID missing")?;
            if !ids.insert(id) {
                return Err("duplicate browser provider account identity");
            }
            verified.push(json!({"provider_account_id":id,"network":network,"address":address}));
        }
        Ok(
            json!({"provider_suborganization":child,"provider_wallet":wallet,"customer_root":root,
            "credential_id":public_key_compressed,"public_key_compressed":public_key_compressed,
            "credential_mode":"browser_p256","accounts":verified,
            "customer_exclusive_root_verified":true,"recovery_overrides_absent":true}),
        )
    }

    pub async fn users(&self, organization: uuid::Uuid) -> Result<Value> {
        self.request(
            "/public/v1/query/list_users",
            json!({"organizationId":organization}),
        )
        .await
    }
    pub async fn configs(&self, organization: uuid::Uuid) -> Result<Value> {
        self.request(
            "/public/v1/query/get_organization_configs",
            json!({"organizationId":organization}),
        )
        .await
    }
    pub async fn validate_platform_identity(&self) -> Result<Value> {
        if self.role != "platform_staging" {
            return Err("platform staging credential required");
        }
        let identity = self.whoami().await?;
        if identity.get("organizationId").and_then(Value::as_str)
            != Some(self.organization.to_string().as_str())
        {
            return Err("Turnkey organization identity mismatch");
        }
        let user = identity
            .get("userId")
            .and_then(Value::as_str)
            .ok_or("Turnkey user identity missing")?;
        let config = self.configs(self.organization).await?;
        let roots = config
            .pointer("/configs/quorum/userIds")
            .and_then(Value::as_array)
            .ok_or("Turnkey root quorum could not be verified")?;
        if roots.iter().any(|v| v.as_str() == Some(user)) {
            return Err("platform provisioning credential must not be a root user");
        }
        Ok(
            json!({"authenticated":true,"platform_user_id":user,"platform_organization":self.organization,"platform_user_is_root":false,"source":"genuine_turnkey_api","production_approved":false}),
        )
    }
    fn activity(organization: uuid::Uuid, kind: &str, params: Value) -> Result<Value> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "system clock unavailable")?
            .as_millis();
        Ok(
            json!({"type":kind,"timestampMs":timestamp.to_string(),"organizationId":organization,"parameters":params}),
        )
    }
    pub async fn create_customer(&self, name: &str, customer_public_key: &str) -> Result<Value> {
        if self.role != "platform_staging" {
            return Err("only restricted platform staging provisioning is allowed");
        }
        if name.is_empty()
            || name.len() > 60
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_ ".contains(&b))
        {
            return Err("bounded customer label required");
        }
        self.validate_platform_identity().await?;
        let public = crate::native::unhex(customer_public_key)?;
        if public.len() != 33 || customer_public_key == hex(&self.key.compressed_public_key()) {
            return Err("independent customer-held P256 credential required");
        }
        let params = json!({"subOrganizationName":name,"rootQuorumThreshold":1,"rootUsers":[{"userName":"Customer-held test authorization","apiKeys":[{"apiKeyName":"Customer local test credential","publicKey":customer_public_key,"curveType":"API_KEY_CURVE_P256"}],"authenticators":[],"oauthProviders":[]}],"disableEmailRecovery":true,"disableEmailAuth":true,"disableSmsAuth":true,"disableOtpEmailAuth":true,"wallet":{"walletName":"Customer Testnet Wallet","accounts":[{"curve":"CURVE_ED25519","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/501'/0'/0'","addressFormat":"ADDRESS_FORMAT_SOLANA"},{"curve":"CURVE_SECP256K1","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/60'/0'/0/0","addressFormat":"ADDRESS_FORMAT_ETHEREUM"}]}});
        self.request(
            "/public/v1/submit/create_sub_organization",
            Self::activity(
                self.organization,
                "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8",
                params,
            )?,
        )
        .await
    }
    /// Only called by the device-local operator. No server route exposes this.
    pub async fn customer_sign(
        &self,
        address: &str,
        payload: &[u8],
        keccak: bool,
    ) -> Result<Value> {
        if self.role != "customer_local" {
            return Err("platform credentials cannot authorize customer signatures");
        }
        self.raw_sign(self.organization, address, payload, keccak)
            .await
    }
    async fn raw_sign(
        &self,
        organization: uuid::Uuid,
        address: &str,
        payload: &[u8],
        keccak: bool,
    ) -> Result<Value> {
        if payload.is_empty() || payload.len() > 2048 {
            return Err("bounded native payload required");
        }
        let params = json!({"signWith":address,"payload":hex(payload),"encoding":"PAYLOAD_ENCODING_HEXADECIMAL","hashFunction":if keccak{"HASH_FUNCTION_KECCAK256"}else{"HASH_FUNCTION_NOT_APPLICABLE"}});
        self.request(
            "/public/v1/submit/sign_raw_payload",
            Self::activity(organization, "ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2", params)?,
        )
        .await
    }
    /// Genuine provider denial test, distinct from our local role guard.
    pub async fn test_platform_signature_denial(
        &self,
        customer: uuid::Uuid,
        address: &str,
        payload: &[u8],
        keccak: bool,
    ) -> Result<Value> {
        if self.role != "platform_staging" || customer == self.organization {
            return Err("independent customer organization required for denial probe");
        }
        self.validate_platform_identity().await?;
        self.users(customer).await?;
        match self.raw_sign(customer, address, payload, keccak).await {
            Err("Turnkey operation denied for authenticated principal") => Ok(
                json!({"provider_rejected":true,"customer_organization":customer,"scope":"single_authenticated_signing_request_only","full_custody_certified":false,"production_approved":false}),
            ),
            _ => Err("denied customer signing was not conclusively demonstrated"),
        }
    }
}

fn provisioning_response(status: u16, value: Value) -> Result<Value> {
    if (200..300).contains(&status) {
        return Ok(value);
    }
    if permission_rejection(status, &value) {
        return Err("Turnkey operation denied for authenticated principal");
    }
    Err("browser provisioning result unaccepted; reconcile the original without retry")
}

fn provisioning_uuid(value: &Value) -> Result<uuid::Uuid> {
    value
        .as_str()
        .and_then(|v| uuid::Uuid::parse_str(v).ok())
        .filter(|v| !v.is_nil())
        .ok_or("browser provisioning identity missing")
}

fn provisioning_timestamp(body: &Value) -> Result<u64> {
    let raw = body["timestampMs"]
        .as_str()
        .filter(|s| s.len() == 13 && s.bytes().all(|c| c.is_ascii_digit()))
        .ok_or("canonical browser provisioning timestamp required")?;
    raw.parse()
        .map_err(|_| "browser provisioning timestamp invalid")
}

fn browser_provisioning_page(
    parent: uuid::Uuid,
    page: &Value,
    seen: &mut std::collections::BTreeSet<uuid::Uuid>,
) -> Result<Vec<Value>> {
    let rows = page["activities"]
        .as_array()
        .filter(|v| v.len() <= 100)
        .ok_or("bounded browser provisioning activity page required")?;
    for row in rows {
        let id = provisioning_uuid(&row["id"])?;
        if row["organizationId"] != parent.to_string()
            || row["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
            || !seen.insert(id)
        {
            return Err("browser provisioning activity inventory ambiguous");
        }
    }
    Ok(rows.clone())
}

fn browser_provisioning_exact_match(
    parent: uuid::Uuid,
    service_user: uuid::Uuid,
    verified_child: uuid::Uuid,
    body: &Value,
    rows: &[Value],
) -> Result<Option<uuid::Uuid>> {
    let mut found = None;
    for activity in rows.iter().filter(|v| {
        v.pointer("/intent/createSubOrganizationIntentV8") == body.get("parameters")
            && v["status"] == "ACTIVITY_STATUS_COMPLETED"
    }) {
        let (id, child, _) = inspect_browser_provisioning_activity(
            &json!({"activity":activity}),
            parent,
            service_user,
            body,
        )?;
        if child != verified_child || found.replace(id).is_some() {
            return Err("exact scale activity and unique child are ambiguous");
        }
    }
    Ok(found)
}

/// Parse a provider-authenticated readback of the immutable original request.
/// The caller must fetch this from Turnkey, not trust a customer's HTTP payload.
/// Official get_activity documents intent/result, P256 approval votes and
/// createdAt; timestampMs is compared whenever the provider echoes it.
pub fn inspect_browser_provisioning_activity(
    raw: &Value,
    parent: uuid::Uuid,
    user: uuid::Uuid,
    body: &Value,
) -> Result<(uuid::Uuid, uuid::Uuid, uuid::Uuid)> {
    let timestamp = provisioning_timestamp(body)?;
    if parent.is_nil()
        || user.is_nil()
        || body.as_object().is_none_or(|o| o.len() != 4)
        || body["organizationId"] != parent.to_string()
        || body["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
    {
        return Err("original browser provisioning request context required");
    }
    let activity = &raw["activity"];
    let id = provisioning_uuid(&activity["id"])?;
    if activity["organizationId"] != parent.to_string()
        || activity["status"] != "ACTIVITY_STATUS_COMPLETED"
        || activity["type"] != body["type"]
        || activity.pointer("/intent/createSubOrganizationIntentV8") != Some(&body["parameters"])
        || activity
            .get("timestampMs")
            .is_some_and(|v| v != &body["timestampMs"])
        || activity.get("failure").is_some_and(|v| !v.is_null())
    {
        return Err("completed exact original browser provisioning activity required");
    }
    if let Some(created) = activity.get("createdAt") {
        let number = |v: &Value| v.as_str().and_then(|v| v.parse::<u64>().ok());
        let seconds =
            number(&created["seconds"]).ok_or("provider activity creation time invalid")?;
        let nanos = match created.get("nanos") {
            Some(value) => number(value).ok_or("provider activity creation time invalid")?,
            None => 0,
        };
        if nanos >= 1_000_000_000 {
            return Err("provider activity creation time invalid");
        }
        let created_ms = seconds
            .checked_mul(1000)
            .and_then(|s| s.checked_add(nanos / 1_000_000))
            .ok_or("provider activity creation time invalid")?;
        if created_ms < timestamp.saturating_sub(300_000)
            || created_ms > timestamp.saturating_add(3_600_000)
        {
            return Err("provider activity time differs from original submission window");
        }
    }
    let votes = activity["votes"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("one exact service provisioning vote required")?;
    let vote = &votes[0];
    if vote["userId"] != user.to_string()
        || vote["activityId"] != id.to_string()
        || vote["selection"] != "VOTE_SELECTION_APPROVED"
        || vote["scheme"] != "SIGNATURE_SCHEME_TK_API_P256"
        || vote
            .pointer("/user/userId")
            .is_some_and(|v| v != &json!(user))
    {
        return Err("original service provisioning approval not verified");
    }
    let result = activity
        .pointer("/result/createSubOrganizationResultV8")
        .ok_or("original browser provisioning result unavailable")?;
    let child = provisioning_uuid(&result["subOrganizationId"])?;
    let wallet = provisioning_uuid(&result["wallet"]["walletId"])?;
    if child == parent || child == id || wallet == child || wallet == id || wallet == parent {
        return Err("independent browser provisioning identities required");
    }
    Ok((id, child, wallet))
}

fn permission_rejection(status: u16, value: &Value) -> bool {
    value
        .get("details")
        .and_then(Value::as_array)
        .is_some_and(|details| {
            details.iter().any(|detail| {
                match detail.get("turnkeyErrorCode").and_then(Value::as_str) {
                    Some("REQUEST_NOT_AUTHORIZED" | "FORBIDDEN") => status == 403,
                    Some("ORGANIZATION_MISMATCH") => status == 400,
                    _ => false,
                }
            })
        })
}

pub fn local_customer_public(path: &Path) -> Result<String> {
    let raw = std::fs::read(path).map_err(|_| "local customer credential unavailable")?;
    if raw.len() > 8192 {
        return Err("customer credential exceeds bound");
    }
    let c: Credential =
        serde_json::from_slice(&raw).map_err(|_| "invalid local customer credential")?;
    if c.role != "customer_local" || c.organization_id.is_some() {
        return Err("new independent customer-local credential required");
    }
    TurnkeyP256ApiKey::from_credential(&c).map_err(|_| "invalid customer public credential")?;
    Ok(c.public_key)
}

fn browser_customer_root(config: &Value, users: &Value, public: &str) -> Result<uuid::Uuid> {
    let key = crate::native::unhex(public)?;
    if key.len() != 33 || !matches!(key[0], 2 | 3) || crate::native::hex(&key) != public {
        return Err("canonical compressed browser P256 key required");
    }
    let users = users["users"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("one browser customer root identity required")?;
    let user = &users[0];
    let root = user["userId"]
        .as_str()
        .and_then(|v| uuid::Uuid::parse_str(v).ok())
        .filter(|v| !v.is_nil())
        .ok_or("browser customer root missing")?;
    if config
        .pointer("/configs/quorum/threshold")
        .and_then(Value::as_u64)
        != Some(1)
        || config.pointer("/configs/quorum/userIds") != Some(&json!([root]))
    {
        return Err("browser customer-exclusive root quorum not verified");
    }
    for field in ["authenticators", "oauthProviders", "walletAuthenticators"] {
        if !user[field].as_array().is_some_and(Vec::is_empty) {
            return Err("unexpected alternate browser customer authorization credential");
        }
    }
    let keys = user["apiKeys"]
        .as_array()
        .filter(|v| v.len() == 1)
        .ok_or("one customer-held browser API key required")?;
    if keys[0]
        .pointer("/credential/publicKey")
        .and_then(Value::as_str)
        != Some(public)
    {
        return Err("browser customer key differs from original enrollment");
    }
    let features = config
        .pointer("/configs/features")
        .and_then(Value::as_array)
        .ok_or("browser customer recovery configuration unavailable")?;
    let forbidden = [
        "FEATURE_NAME_ROOT_USER_EMAIL_RECOVERY",
        "FEATURE_NAME_EMAIL_RECOVERY",
        "FEATURE_NAME_EMAIL_AUTH",
        "FEATURE_NAME_SMS_AUTH",
        "FEATURE_NAME_OTP_EMAIL_AUTH",
        "FEATURE_NAME_AUTH_PROXY",
    ];
    if features.iter().any(|v| {
        v["name"]
            .as_str()
            .is_some_and(|name| forbidden.contains(&name))
    }) {
        return Err("browser customer recovery override detected");
    }
    Ok(root)
}

fn continuation_inventory_values(
    parent: uuid::Uuid,
    activity_page: &Value,
    child_page: &Value,
) -> Result<(Vec<Value>, Vec<uuid::Uuid>)> {
    let activities = activity_page["activities"]
        .as_array()
        .filter(|v| v.len() < 100)
        .ok_or("complete bounded activity inventory unavailable")?;
    let mut seen = std::collections::BTreeSet::new();
    for activity in activities {
        let id = activity["id"]
            .as_str()
            .and_then(|v| uuid::Uuid::parse_str(v).ok())
            .filter(|v| !v.is_nil())
            .ok_or("activity identity missing")?;
        if activity["organizationId"] != parent.to_string() || !seen.insert(id) {
            return Err("activity inventory identity conflict");
        }
    }
    let values = child_page["organizationIds"]
        .as_array()
        .filter(|v| v.len() < 100)
        .ok_or("complete bounded child inventory unavailable")?;
    let mut ids = std::collections::BTreeSet::new();
    for value in values {
        let id = value
            .as_str()
            .and_then(|v| uuid::Uuid::parse_str(v).ok())
            .filter(|v| !v.is_nil())
            .ok_or("child identity missing")?;
        if id == parent || !ids.insert(id) {
            return Err("child inventory identity conflict");
        }
    }
    Ok((activities.clone(), ids.into_iter().collect()))
}

#[cfg(test)]
#[path = "turnkey_browser_provisioning_tests.rs"]
mod browser_provisioning_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_customer_root_requires_exclusive_original_key_and_no_alternate_auth() {
        let root = uuid::Uuid::from_u128(42);
        let public = "036b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296";
        let config = json!({"configs":{"quorum":{"threshold":1,"userIds":[root]},"features":[]}});
        let users = json!({"users":[{"userId":root,"apiKeys":[{"credential":{"publicKey":public}}],"authenticators":[],"oauthProviders":[],"walletAuthenticators":[]}]});
        assert_eq!(browser_customer_root(&config, &users, public), Ok(root));
        for field in [
            "authenticators",
            "oauthProviders",
            "walletAuthenticators",
            "apiKeys",
        ] {
            let mut wrong = users.clone();
            wrong["users"][0][field] = json!([{}, {}]);
            assert!(browser_customer_root(&config, &wrong, public).is_err());
        }
        let mut wrong = users.clone();
        wrong["users"][0]["apiKeys"][0]["credential"]["publicKey"] = json!("different");
        assert!(browser_customer_root(&config, &wrong, public).is_err());
        for feature in [
            "FEATURE_NAME_EMAIL_AUTH",
            "FEATURE_NAME_EMAIL_RECOVERY",
            "FEATURE_NAME_AUTH_PROXY",
        ] {
            let mut wrong = config.clone();
            wrong["configs"]["features"] = json!([{"name":feature}]);
            assert!(browser_customer_root(&wrong, &users, public).is_err());
        }
        let mut wrong = config.clone();
        wrong["configs"]["quorum"]["userIds"] = json!([root, uuid::Uuid::from_u128(43)]);
        assert!(browser_customer_root(&wrong, &users, public).is_err());
        assert!(browser_customer_root(&config, &users, &public.to_uppercase()).is_err());
    }

    #[test]
    fn continuation_inventory_refuses_full_missing_conflicting_and_duplicate_pages() {
        let parent = uuid::Uuid::from_u128(1);
        let activity = json!({"id":uuid::Uuid::from_u128(2),"organizationId":parent});
        let activities = json!({"activities":[activity.clone()]});
        let child = uuid::Uuid::from_u128(3);
        let children = json!({"organizationIds":[child]});
        let parsed = continuation_inventory_values(parent, &activities, &children)
            .unwrap_or_else(|_| panic!("isolated inventory"));
        assert_eq!(parsed.1, vec![child]);
        for page in [
            json!({}),
            json!({"activities":vec![activity.clone();100]}),
            json!({"activities":[activity.clone(),activity]}),
            json!({"activities":[{"id":uuid::Uuid::from_u128(2),"organizationId":child}]}),
            json!({"activities":[{"id":uuid::Uuid::nil(),"organizationId":parent}]}),
        ] {
            assert!(continuation_inventory_values(parent, &page, &children).is_err());
        }
        for page in [
            json!({}),
            json!({"organizationIds":vec![child;100]}),
            json!({"organizationIds":[child,child]}),
            json!({"organizationIds":[parent]}),
            json!({"organizationIds":[uuid::Uuid::nil()]}),
            json!({"organizationIds":["invalid"]}),
        ] {
            assert!(continuation_inventory_values(parent, &activities, &page).is_err());
        }
        assert!(
            continuation_inventory_values(
                parent,
                &json!({"activities":[]}),
                &json!({"organizationIds":[]})
            )
            .is_ok()
        );
    }
    #[test]
    fn documented_p256_stamp_binds_exact_body_and_registered_public_key() {
        let document =
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &SystemRandom::new())
                .unwrap_or_else(|_| panic!("isolated P256 credential"));
        let key = EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_ASN1_SIGNING,
            document.as_ref(),
            &SystemRandom::new(),
        )
        .unwrap_or_else(|_| panic!("isolated P256 credential"));
        let stamper = TurnkeyP256ApiKey { key };
        let body = br#"{"organizationId":"original"}"#;
        let stamp = stamper
            .stamp(body)
            .unwrap_or_else(|_| panic!("stamp failed"));
        assert_eq!(stamp.name, "X-Stamp");
        let raw = BASE64URL_NOPAD
            .decode(stamp.value.as_bytes())
            .unwrap_or_else(|_| panic!("stamp base64url"));
        let value: Value = serde_json::from_slice(&raw).unwrap_or_else(|_| panic!("stamp JSON"));
        assert_eq!(value["scheme"], "SIGNATURE_SCHEME_TK_API_P256");
        assert_eq!(value["publicKey"], hex(&stamper.compressed_public_key()));
        let signature = crate::native::unhex(value["signature"].as_str().unwrap_or(""))
            .unwrap_or_else(|_| panic!("DER signature"));
        let public = ring::signature::UnparsedPublicKey::new(
            &ring::signature::ECDSA_P256_SHA256_ASN1,
            stamper.key.public_key().as_ref(),
        );
        assert!(public.verify(body, &signature).is_ok());
        assert!(
            public
                .verify(br#"{"organizationId":"changed"}"#, &signature)
                .is_err()
        );
    }
    #[test]
    fn invalid_authentication_or_parameters_never_certify_custody_denial() {
        for code in [
            "SIGNATURE_INVALID",
            "PUBLIC_KEY_NOT_FOUND",
            "REQUEST_INVALID",
            "SIGNING_QUOTA_EXCEEDED",
            "RATE_LIMIT_EXCEEDED",
        ] {
            assert!(!permission_rejection(
                403,
                &json!({"details":[{"turnkeyErrorCode":code}]})
            ));
        }
        assert!(permission_rejection(
            403,
            &json!({"details":[{"turnkeyErrorCode":"REQUEST_NOT_AUTHORIZED"}]})
        ));
        assert!(!permission_rejection(
            401,
            &json!({"details":[{"turnkeyErrorCode":"REQUEST_NOT_AUTHORIZED"}]})
        ));
        assert!(!permission_rejection(
            403,
            &json!({"message":"generic failure"})
        ));
    }
}
