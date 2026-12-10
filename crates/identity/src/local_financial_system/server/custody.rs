//! Explicitly simulated custody. Platform stamps authorize bounded creation/read
//! only. A separately held QA passkey must authorize every original signature.
use super::*;
use azums_providers::{
    native,
    passkey::{Assertion, Attestation},
};
use data_encoding::BASE64URL_NOPAD;
type SimResult<T> = std::result::Result<T, &'static str>;
impl Provider {
    pub(super) fn api_request(&mut self, envelope: &Value) -> SimResult<Value> {
        let body = &envelope["body"];
        let stamp: Value = serde_json::from_slice(
            &BASE64URL_NOPAD
                .decode(envelope["stamp"].as_str().ok_or("stamp absent")?.as_bytes())
                .map_err(|_| "stamp encoding")?,
        )
        .map_err(|_| "stamp JSON")?;
        if envelope["stamp_name"] != "X-Stamp" || stamp["scheme"] != "SIGNATURE_SCHEME_TK_API_P256"
        {
            return Err("platform credential mismatch");
        }
        let (principal, public, writer) = if stamp["publicKey"] == self.platform_compressed {
            (self.platform, &self.platform_public, false)
        } else if let Some((user, public, compressed)) = &self.browser_provisioner {
            if stamp["publicKey"] != *compressed {
                return Err("unknown isolated service credential");
            }
            (*user, public, true)
        } else {
            return Err("platform credential mismatch");
        };
        UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_ASN1, public)
            .verify(
                &serde_json::to_vec(body).map_err(|_| "body")?,
                &native::unhex(stamp["signature"].as_str().ok_or("signature absent")?)?,
            )
            .map_err(|_| "invalid platform stamp")?;
        let path = envelope["path"].as_str().ok_or("path absent")?;
        let org = body["organizationId"]
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or("organization absent")?;
        if self.platform_read_only && !writer && path.starts_with("/public/v1/submit/") {
            return Err("read-only identity cannot submit");
        }
        if writer
            && (org != self.parent
                || !matches!(
                    path,
                    "/public/v1/submit/create_sub_organization"
                        | "/public/v1/query/whoami"
                        | "/public/v1/query/get_organization_configs"
                        | "/public/v1/query/list_policies"
                ))
        {
            return Err("browser provisioner has no child or financial authority");
        }
        let value = if org == self.parent {
            match path {
                "/public/v1/query/whoami" => {
                    json!({"organizationId":self.parent,"userId":principal})
                }
                "/public/v1/query/get_organization_configs" => {
                    json!({"configs":{"quorum":{"threshold":1,"userIds":[self.admin]},"features":[]}})
                }
                "/public/v1/query/list_policies" => {
                    self.browser_provisioning_policy_response.clone().unwrap_or_else(||json!({"policies":[{"policyId":self.policy,"effect":"EFFECT_ALLOW","condition":"activity.type == 'ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8'","consensus":format!("approvers.any(user, user.id == '{}')",self.platform),"time":self.policy_time}]}))
                }
                "/public/v1/query/list_suborgs" => {
                    json!({"organizationIds":self.customers.values().filter(|c|body["filterType"].is_null()||body["filterValue"]==c.credential).map(|c|c.child).collect::<Vec<_>>()})
                }
                "/public/v1/query/get_activity" => self
                    .activities
                    .get(
                        &Uuid::parse_str(body["activityId"].as_str().ok_or("activity")?)
                            .map_err(|_| "activity")?,
                    )
                    .cloned()
                    .ok_or("activity absent")?,
                "/public/v1/query/list_activities" => {
                    let mut rows=self.activities.values().filter_map(|v|v.get("activity")).cloned().collect::<Vec<_>>();
                    rows.sort_by_key(|v|v["id"].as_str().unwrap_or("").to_owned());
                    if let Some(after)=body.pointer("/paginationOptions/after").and_then(Value::as_str) {
                        rows.retain(|v|v["id"].as_str().is_some_and(|id|id>after));
                    }
                    if body["filterByType"].is_array() {
                        rows.retain(|v|body["filterByType"].as_array().is_some_and(|types|types.contains(&v["type"])));
                    }
                    let limit=body.pointer("/paginationOptions/limit").and_then(Value::as_str).and_then(|v|v.parse::<usize>().ok()).filter(|v|(1..=100).contains(v)).ok_or("bounded activity page required")?;
                    rows.truncate(limit);
                    json!({"activities":rows})
                }
                "/public/v1/submit/create_sub_organization" => self.create(body,principal)?,
                _ => return Err("platform operation denied"),
            }
        } else {
            if path == "/public/v1/submit/sign_raw_payload" {
                self.platform_sign_denials += 1;
                return Err("platform cannot sign customer wallet");
            }
            let c = self.customers.get(&org).ok_or("unknown customer")?;
            match path {
                "/public/v1/query/list_policies" => json!({"policies":[]}),
                "/public/v1/query/get_organization_configs" => {
                    json!({"configs":{"quorum":{"threshold":1,"userIds":[c.root]},"features":[]}})
                }
                "/public/v1/query/list_users" => {
                    if c.registered.is_some() {
                        json!({"users":[{"userId":c.root,"apiKeys":[],"oauthProviders":[],"walletAuthenticators":[],"authenticators":[{"credentialId":c.credential}]}]})
                    } else {
                        json!({"users":[{"userId":c.root,"apiKeys":[{"credential":{"publicKey":c.credential}}],"oauthProviders":[],"walletAuthenticators":[],"authenticators":[]}]})
                    }
                }
                "/public/v1/query/list_wallets" => json!({"wallets":[{"walletId":c.wallet}]}),
                "/public/v1/query/list_wallet_accounts"
                    if body["walletId"] == c.wallet.to_string() =>
                {
                    json!({"accounts":[{"organizationId":c.child,"walletId":c.wallet,"walletAccountId":c.sol_account,"address":c.sol_address(),"curve":"CURVE_ED25519","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/501'/0'/0'","addressFormat":"ADDRESS_FORMAT_SOLANA"},{"organizationId":c.child,"walletId":c.wallet,"walletAccountId":c.base_account,"address":c.base_address(),"curve":"CURVE_SECP256K1","pathFormat":"PATH_FORMAT_BIP32","path":"m/44'/60'/0'/0/0","addressFormat":"ADDRESS_FORMAT_ETHEREUM"}]})
                }
                "/public/v1/query/get_activity" => {
                    let a = self
                        .activities
                        .get(
                            &Uuid::parse_str(body["activityId"].as_str().ok_or("activity")?)
                                .map_err(|_| "activity")?,
                        )
                        .ok_or("activity absent")?;
                    if a["activity"]["organizationId"] != c.child.to_string() {
                        return Err("foreign activity");
                    }
                    a.clone()
                }
                _ => return Err("customer admin, export or signing denied"),
            }
        };
        Ok(json!({"status":200,"body":value}))
    }
    fn create(&mut self, body: &Value, principal: Uuid) -> SimResult<Value> {
        if self.creations >= self.maximum_creations
            || body["type"] != "ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8"
        {
            return Err("one creation exhausted");
        }
        let p = &body["parameters"];
        if p["rootQuorumThreshold"] != 1
            || p["disableEmailRecovery"] != true
            || p["disableEmailAuth"] != true
            || p["disableSmsAuth"] != true
            || p["disableOtpEmailAuth"] != true
            || p["rootUsers"].as_array().is_none_or(|a| a.len() != 1)
        {
            return Err("customer-exclusive configuration required");
        }
        let root = &p["rootUsers"][0];
        if root["oauthProviders"] != json!([]) {
            return Err("alternate root denied");
        }
        let (credential, registered) = if root["authenticators"] == json!([]) {
            let keys = root["apiKeys"].as_array().ok_or("API key absent")?;
            if keys.len() != 1 || keys[0]["curveType"] != "API_KEY_CURVE_P256" {
                return Err("one browser root required");
            }
            let key = keys[0]["publicKey"].as_str().ok_or("public key absent")?;
            if key.len() != 66
                || !(key.starts_with("02") || key.starts_with("03"))
                || !key.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err("browser public key invalid");
            }
            (key.to_owned(), None)
        } else {
            if root["apiKeys"] != json!([])
                || root["authenticators"]
                    .as_array()
                    .is_none_or(|a| a.len() != 1)
            {
                return Err("alternate root denied");
            }
            let a = &root["authenticators"][0];
            let attestation: Attestation = serde_json::from_value(a["attestation"].clone())
                .map_err(|_| "original attestation")?;
            let challenge = BASE64URL_NOPAD
                .encode(&native::unhex(a["challenge"].as_str().ok_or("challenge")?)?);
            let registered =
                attestation.public_credential(&challenge, "https://staging.getazums.com")?;
            (attestation.credential_id, Some(registered))
        };
        // Independent fake providers must not reuse customer wallet identities.
        // The real database's cross-tenant uniqueness guard remains unchanged.
        let seed: [u8; 32] = native::unhex(&crypto::hash(&format!(
            "local-customer:{}:{}",
            self.parent, self.creations
        )))
        .map_err(|_| "test key")?
        .try_into()
        .map_err(|_| "test key")?;
        let c = Customer {
            child: Uuid::new_v4(),
            wallet: Uuid::new_v4(),
            root: Uuid::new_v4(),
            sol_account: Uuid::new_v4(),
            base_account: Uuid::new_v4(),
            credential,
            registered,
            counter: 0,
            sol: Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|_| "test key")?,
            evm: secp256k1::SecretKey::from_byte_array(seed).map_err(|_| "test key")?,
        };
        let id = Uuid::new_v4();
        let value = json!({"activity":{"id":id,"type":"ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8","organizationId":self.parent,"status":"ACTIVITY_STATUS_COMPLETED",
            "intent":{"createSubOrganizationIntentV8":body["parameters"]},
            "timestampMs":body["timestampMs"],"createdAt":{"seconds":now().to_string(),"nanos":"0"},
            "votes":[{"userId":principal,"activityId":id,"selection":"VOTE_SELECTION_APPROVED","scheme":"SIGNATURE_SCHEME_TK_API_P256"}],
            "result":{"createSubOrganizationResultV8":{"subOrganizationId":c.child,"wallet":{"walletId":c.wallet}}}}});
        self.customers.insert(c.child, c);
        self.activities.insert(id, value.clone());
        self.creations += 1;
        Ok(value)
    }
    pub(super) fn customer_sign(&mut self, body: &Value) -> SimResult<Value> {
        let original = body["original_body"].as_str().ok_or("original absent")?;
        let activity: Value = serde_json::from_str(original).map_err(|_| "original JSON")?;
        if activity["type"] != "ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2" {
            return Err("signature operation only");
        }
        let child = Uuid::parse_str(activity["organizationId"].as_str().ok_or("customer")?)
            .map_err(|_| "customer")?;
        let c = self.customers.get_mut(&child).ok_or("unknown customer")?;
        let assertion: Assertion =
            serde_json::from_value(body["assertion"].clone()).map_err(|_| "assertion")?;
        let counter = assertion.verify_registered(
            original.as_bytes(),
            "https://staging.getazums.com",
            "staging.getazums.com",
            &c.credential,
            c.registered.as_ref().ok_or("passkey root required")?,
            c.counter,
        )?;
        c.counter = counter;
        self.sign_checked(child, &activity)
    }
    pub(super) fn browser_sign(&mut self, body: &Value) -> SimResult<Value> {
        use azums_providers::browser_key::{self, BrowserProof};
        let original = body["original_body"].as_str().ok_or("original absent")?;
        let activity: Value = serde_json::from_str(original).map_err(|_| "original JSON")?;
        if activity["type"] != "ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2" {
            return Err("signature operation only");
        }
        let child = Uuid::parse_str(activity["organizationId"].as_str().ok_or("customer")?)
            .map_err(|_| "customer")?;
        let c = self.customers.get(&child).ok_or("unknown customer")?;
        if c.registered.is_some() {
            return Err("browser root required");
        }
        let public = body["public_key"].as_str().ok_or("public absent")?;
        if browser_key::validate_public_key(public)? != c.credential {
            return Err("foreign browser key");
        }
        let proof = BrowserProof {
            public_key: public.into(),
            signature: body["signature"].as_str().ok_or("signature absent")?.into(),
        };
        browser_key::verify(original.as_bytes(), public, &proof)?;
        self.sign_checked(child, &activity)
    }
    fn sign_checked(&mut self, child: Uuid, activity: &Value) -> SimResult<Value> {
        let c = self.customers.get_mut(&child).ok_or("unknown customer")?;
        let p = &activity["parameters"];
        if p["encoding"] != "PAYLOAD_ENCODING_HEXADECIMAL"
            || p["signWith"] != c.sol_address()
            || p["hashFunction"] != "HASH_FUNCTION_NOT_APPLICABLE"
        {
            return Err("unapproved local customer payload");
        }
        let payload = native::unhex(p["payload"].as_str().ok_or("payload")?)?;
        if payload.is_empty() || payload.len() > 2048 {
            return Err("payload bound");
        }
        let sig = c.sol.sign(&payload);
        let raw = sig.as_ref();
        let id = Uuid::new_v4();
        let value = json!({"activity":{"id":id,"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","organizationId":child,"status":"ACTIVITY_STATUS_COMPLETED","intent":{"signRawPayloadIntentV2":p},"result":{"signRawPayloadResult":{"r":native::hex(&raw[..32]),"s":native::hex(&raw[32..]),"v":"00"}}}});
        self.activities.insert(id, value.clone());
        self.customer_signatures += 1;
        Ok(value)
    }
}
