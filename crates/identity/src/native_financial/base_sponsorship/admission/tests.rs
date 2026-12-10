//! Isolated journal projections and genuine cryptographic test signatures. No
//! provider account, deployed contract, wallet funding or submission is asserted.
use super::*;
use azums_providers::native::{self, paymaster::UserOperationFees};
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated Base sponsored journal: {e:?}"))
}
struct Fixture {
    org: Uuid,
    user: Uuid,
    wallet: Uuid,
    account: Uuid,
    request: Uuid,
    transfer: Uuid,
    owner: String,
    address: String,
    recipient: String,
    key: secp256k1::SecretKey,
    headers: HeaderMap,
    allocation: GasAllocation,
    owned: Value,
    paymaster: Value,
    request_document: Value,
    review: String,
}
impl Fixture {
    async fn new(state: &IdentityState) -> Self {
        let (org, user, wallet, enrollment, account, request, transfer) = (
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
        );
        let seed: [u8; 32] = need(
            need(native::unhex(&crypto::hash(&format!(
                "isolated-base-key:{wallet}"
            ))))
            .try_into()
            .map_err(|_| "test seed"),
        );
        let key = need(secp256k1::SecretKey::from_byte_array(seed));
        let public =
            secp256k1::PublicKey::from_secret_key(&secp256k1::Secp256k1::signing_only(), &key)
                .serialize_uncompressed();
        let owner = format!("0x{}", native::hex(&native::keccak(&public[1..])[12..]));
        let address = format!("0x{}", &crypto::hash(&account.to_string())[..40]);
        let recipient = format!("0x{}", &crypto::hash(&request.to_string())[..40]);
        need(
            db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated sponsored journal')")
                .bind(org)
                .execute(&state.pool)
                .await,
        );
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'QA','unusable-test-hash',true,$3)").bind(user).bind(format!("base-{user}@example.test")).bind(vec![1u8]).execute(&state.pool).await);
        need(
            db::query(
                "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
            )
            .bind(org)
            .bind(user)
            .execute(&state.pool)
            .await,
        );
        need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging','isolated_base_sponsored',$4,$4,'isolated','https://staging.getazums.com','connected',$5,$6,$7)").bind(enrollment).bind(org).bind(user).bind(crypto::hash(&wallet.to_string())).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(&state.pool).await);
        need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','base_sepolia',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(&owner).execute(&state.pool).await);
        let token = crypto::random_token();
        need(db::query("INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)").bind(Uuid::new_v4()).bind(user).bind(crypto::hash(&token)).execute(&state.pool).await);
        let mut headers = HeaderMap::new();
        headers.insert(
            "cookie",
            need(format!("__Host-azums_staging_session={token}").parse()),
        );
        headers.insert("idempotency-key", need("isolated_base_gas_policy".parse()));
        let epoch = now();
        let review_id = Uuid::new_v4();
        let raw = json!({"purpose":"azums_base_light_v2_code_review","environment":"staging","approval_id":review_id,"issued_at_epoch":epoch-1,"expires_at_epoch":epoch+3600,"light_account_release":azums_providers::native::paymaster::LIGHT_RELEASE,"factory_code_sha256":"11".repeat(32),"implementation_code_sha256":"22".repeat(32),"proxy_code_sha256":"33".repeat(32),"entry_point_code_sha256":"44".repeat(32)});
        let evidence = need(std::env::var("AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE"));
        let path = need(
            std::path::Path::new(&evidence)
                .parent()
                .ok_or("private QA directory"),
        )
        .join(format!("isolated-base-review-{review_id}.json"));
        need(std::fs::write(&path, raw.to_string()));
        let review = need(need(ApprovedAccountCode::load("staging", &path)).original_document());
        let owned = json!({"network":"base_sepolia","owner":owner,"account":address,"salt":"0","nonce":"0","asset":"USDC","decimals":6,"usdc_raw":"3000000","native_wei_raw":"0","position":100,"block_hash":format!("0x{}","55".repeat(32)),"code_approval_id":review_id,"code_approval_sha256":crypto::hash(&review),"observed_at_epoch":epoch,"evidence_sha256":crypto::hash("isolated journal projection; no genuine provider acceptance"),"basis":"single_provider_finalized_account_code_and_owner","ownership_verified":true,"provider_sponsorship_verified":false,"financial_admission_authorized":false,"signing_authorization_granted":false,"independent_finality_certified":false});
        let mut tx = need(state.pool.begin().await);
        need(db::query("INSERT INTO native_base_code_reviews(id,environment,document,document_sha256,issued_at,expires_at) VALUES($1,'staging',$2,$3,to_timestamp($4::bigint),to_timestamp($5::bigint))").bind(review_id).bind(&review).bind(crypto::hash(&review)).bind((epoch-1) as i64).bind((epoch+3600) as i64).execute(&mut *tx).await);
        need(db::query("INSERT INTO native_base_smart_accounts(id,organization_id,wallet_id,environment,address,owner_address,salt,created_by,idempotency_hash,request_sha256) VALUES($1,$2,$3,'staging',$4,$5,'0',$6,$7,$7)").bind(account).bind(org).bind(wallet).bind(&address).bind(&owner).bind(user).bind(crypto::hash(&account.to_string())).execute(&mut *tx).await);
        need(db::query("INSERT INTO native_base_account_observations(id,organization_id,smart_account_id,code_review_id,document,document_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(Uuid::new_v4()).bind(org).bind(account).bind(review_id).bind(owned.to_string()).bind(crypto::hash(&owned.to_string())).execute(&mut *tx).await);
        need(tx.commit().await);
        need(crate::native_financial::policy::change(state,org,user,json!({"expected_revision":0,"enabled":true,"max_operation_raw":"1000000","max_daily_raw":"3000000","recipients":[recipient],"wallet_ids":[wallet],"testnet_unscreened_acknowledged":true,"base_fee_estimates_acknowledged":true,"valid_for_seconds":3600}),Uuid::new_v4()).await);
        assert!(policy::change(state,org,user,&headers,json!({"expected_revision":0,"enabled":true,"daily_limit_wei":"1000000000000","per_operation_limit_wei":"800000000000","daily_quote_requests":2,"valid_for_seconds":3600})).await.is_err(),"an application without an operator allocation cannot enable Base sponsorship");
        // Isolated storage fixture only; no application/provider allocation is configured.
        need(db::query("INSERT INTO native_base_gas_policies(id,organization_id,revision,enabled,daily_limit_wei,per_operation_limit_wei,daily_quote_requests,created_by,idempotency_hash,request_sha256,expires_at) VALUES($1,$2,1,true,1000000000000,800000000000,2,$3,'isolated_storage_policy',$4,clock_timestamp()+interval '1 hour')").bind(Uuid::new_v4()).bind(org).bind(user).bind(crypto::hash("isolated storage policy, not provider approval")).execute(&state.pool).await);
        let provider_id = Uuid::new_v4();
        let allocation: GasAllocation = need(serde_json::from_value(
            json!({"purpose":"azums_base_testnet_paymaster_allocation","environment":"staging","approval_id":Uuid::new_v4(),"provider_approval_id":provider_id,"provider_approval_sha256":"66".repeat(32),"paymaster":format!("0x{}","44".repeat(20)),"paymaster_profile":"alchemy_v07_company_native_only","paymaster_code_sha256":"77".repeat(32),"issued_at_epoch":epoch-1,"expires_at_epoch":epoch+3600,"global_daily_limit_wei":"4000000000000","global_daily_quote_requests":4,"allocations":[{"organization_id":org,"daily_limit_wei":"1000000000000","per_operation_limit_wei":"800000000000","daily_quote_requests":2}]}),
        ));
        let paymaster = json!({"network":"base_sepolia","paymaster":allocation.paymaster,"profile":allocation.paymaster_profile,"code_sha256":allocation.paymaster_code_sha256,"position":100,"block_hash":owned["block_hash"],"observed_at_epoch":epoch,"genuine_provider_acceptance":false});
        let request_document = json!({"network":"base_sepolia","owner":owner,"account":address,"nonce":"0","recipient":recipient,"amount_raw":"1000000","asset":"USDC","decimals":6,"code_approval_id":review_id,"policy_approval_id":provider_id,"code_approval_sha256":crypto::hash(&review),"policy_approval_sha256":"66".repeat(32),"created_at_epoch":epoch,"maximum_prefund_wei":"800000000000","expires_at_epoch":epoch+60,"provider_request_admitted":false,"financial_admission_authorized":false});
        Self {
            org,
            user,
            wallet,
            account,
            request,
            transfer,
            owner,
            address,
            recipient,
            key,
            headers,
            allocation,
            owned,
            paymaster,
            request_document,
            review,
        }
    }
    fn candidate<'a>(&'a self, owned: &'a Value) -> Reserve<'a> {
        Reserve {
            request_id: self.request,
            transfer_id: self.transfer,
            smart_account_id: self.account,
            wallet_id: self.wallet,
            recipient: &self.recipient,
            reference: "isolated_sponsored_payout",
            amount_raw: "1000000",
            maximum: "800000000000",
            request: &self.request_document,
            owned,
            paymaster: &self.paymaster,
            approval: &self.allocation,
            idempotency: "isolated_base_request",
            intent_sha256: "7777777777777777777777777777777777777777777777777777777777777777",
        }
    }
    fn attachment(&self, state: &IdentityState) -> Attachment {
        let operation = SponsoredUsdcOperation {
            owner: self.owner.clone(),
            account: self.address.clone(),
            recipient: self.recipient.clone(),
            amount_raw: "1000000".into(),
            nonce: "0".into(),
            paymaster: format!("0x{}", "44".repeat(20)),
            paymaster_data_hex: format!("{}{}1b", "00".repeat(32), "11".repeat(64)),
            fees: UserOperationFees {
                call_gas_limit: "100000".into(),
                verification_gas_limit: "80000".into(),
                pre_verification_gas: "50000".into(),
                max_fee_per_gas: "2000000".into(),
                max_priority_fee_per_gas: "1000000".into(),
                paymaster_verification_gas_limit: "60000".into(),
                paymaster_post_op_gas_limit: "30000".into(),
            },
        };
        let mut binding = self.request_document.clone();
        binding["maximum_prefund_wei"] = json!(need(operation.fees.prefund_wei()));
        binding["user_operation_hash"] =
            json!(format!("0x{}", native::hex(&need(operation.hash()))));
        let c = need(context(state, self.org, self.transfer, &operation));
        let aad = [
            b"AZUMS-BASE-USEROP-ADMISSION-V1\n".as_slice(),
            b"AZUMS-BASE-USEROP-ORIGINAL-V1\n".as_slice(),
            need(serde_json::to_vec(&c)).as_slice(),
        ]
        .concat();
        let body = json!({"operation":operation,"original_code_review":self.review,"original_code_review_sha256":crypto::hash(&self.review),"owner_observation_sha256":crypto::hash(&self.owned.to_string()),"owner_observation_position":100,"captured_at_epoch":self.request_document["created_at_epoch"]});
        let cipher = need(crypto::seal(
            &state.config.identity_key,
            need(std::str::from_utf8(&aad)),
            body.to_string().as_bytes(),
        ));
        Attachment {
            operation,
            binding,
            archive: json!({"version":1,"encrypted_hex":native::hex(&cipher)}).to_string(),
            wallet: json!({"network":"base_sepolia","address":self.owner,"child":Uuid::new_v4(),"credential_id":"isolated_customer_credential"}),
        }
    }
    fn signature(&self, op: &SponsoredUsdcOperation) -> transfers::Signature {
        let digest = native::keccak(&need(op.customer_signing_preimage()));
        let signature = secp256k1::Secp256k1::signing_only()
            .sign_ecdsa_recoverable(secp256k1::Message::from_digest(digest), &self.key);
        let (v, bytes) = signature.serialize_compact();
        transfers::Signature {
            r: native::hex(&bytes[..32]),
            s: native::hex(&bytes[32..]),
            v: format!("{:02x}", i32::from(v)),
            fee_payer_signature: None,
            event_account_signature: None,
        }
    }
}
pub(in crate::native_financial) async fn assert_storage(state: &IdentityState) {
    let f = Fixture::new(state).await;
    let mut empty = f.owned.clone();
    empty["usdc_raw"] = json!("0");
    assert!(
        reserve(state, f.org, f.user, f.candidate(&empty))
            .await
            .is_err()
    );
    let mut stale = f.owned.clone();
    stale["observed_at_epoch"] = json!(now() - 61);
    assert!(
        reserve(state, f.org, f.user, f.candidate(&stale))
            .await
            .is_err()
    );
    let (a, b) = tokio::join!(
        reserve(state, f.org, f.user, f.candidate(&f.owned)),
        reserve(state, f.org, f.user, f.candidate(&f.owned))
    );
    assert_eq!(need(a), f.request);
    assert_eq!(need(b), f.request);
    let source:i64=need(db::query_scalar("SELECT count(*) FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$2").bind(f.org).bind(f.wallet).fetch_one(&state.pool).await);
    assert_eq!(source, 0);
    let held:String=need(db::query_scalar("SELECT principal_held::text FROM native_base_paymaster_liabilities WHERE organization_id=$1 AND id=$2").bind(f.org).bind(f.request).fetch_one(&state.pool).await);
    assert_eq!(held, "1000000");
    let (a, b) = tokio::join!(
        claim(state, f.org, f.request),
        claim(state, f.org, f.request)
    );
    assert_eq!(usize::from(need(a)) + usize::from(need(b)), 1);
    assert!(!need(claim(state, f.org, f.request).await));
    let mut second_owned = f.owned.clone();
    second_owned["nonce"] = json!("1");
    let mut second_request = f.request_document.clone();
    second_request["nonce"] = json!("1");
    let mut excess = f.candidate(&second_owned);
    excess.request = &second_request;
    excess.request_id = Uuid::new_v4();
    excess.transfer_id = Uuid::new_v4();
    excess.idempotency = "exhausted-budget";
    excess.reference = "another-original";
    assert!(
        reserve(state, f.org, f.user, excess).await.is_err(),
        "outstanding company budget cannot be spent again"
    );
    let p = f.attachment(state);
    let (a, b) = tokio::join!(
        attach(state, f.org, f.request, &p),
        attach(state, f.org, f.request, &p)
    );
    need(a);
    need(b);
    let response = need(read(state, f.org).await);
    assert_eq!(response["requests"][0]["state"], "quoted");
    assert!(close(state, f.org, f.request, json!({})).await.is_err());
    let request = need(transfers::signing_request(state, f.org, f.transfer).await);
    assert_eq!(request["intent"]["execution_model"], "user_operation");
    assert_eq!(request["intent"]["amount_raw"], "1000000");
    assert_eq!(request["intent"]["customer_signer"], f.owner);
    let signature = f.signature(&p.operation);
    let (a, b) = tokio::join!(
        transfers::accept_signature(state, f.org, f.transfer, signature.clone()),
        transfers::accept_signature(state, f.org, f.transfer, signature)
    );
    need(a);
    need(b);
    let recovered = need(signing::original(state, f.org, f.transfer).await);
    assert_eq!(recovered.hash(), p.binding["user_operation_hash"]);
    let attempts: (i32, i32) = need(
        db::query_as("SELECT signing_attempts,dispatch_attempts FROM native_transfers WHERE id=$1")
            .bind(f.transfer)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(attempts, (0, 0));
    assert!(
        transfers::cancel_unsigned(state, f.org, f.transfer)
            .await
            .is_err()
    );
    let payout = need(transfers::result(state, f.org, f.transfer).await);
    super::super::dispatch::tests::assert_fence(state, f.org, f.transfer, &f.owned, &f.allocation)
        .await;
    let completed =
        super::super::observations::tests::assert_finality(state, f.org, f.transfer).await;
    if let Ok(path) = std::env::var("AZUMS_TEST_NATIVE_BASE_SPONSORSHIP") {
        need(std::fs::write(
            path,
            need(serde_json::to_vec_pretty(
                &json!({"response":response,"request":request,"payout":payout,"completed":completed,"genuine_provider_acceptance":false,"provider_requests":0}),
            )),
        ));
    }
    let failed = Fixture::new(state).await;
    need(
        reserve(
            state,
            failed.org,
            failed.user,
            failed.candidate(&failed.owned),
        )
        .await,
    );
    assert!(need(claim(state, failed.org, failed.request).await));
    let attachment = failed.attachment(state);
    need(attach(state, failed.org, failed.request, &attachment).await);
    need(
        transfers::accept_signature(
            state,
            failed.org,
            failed.transfer,
            failed.signature(&attachment.operation),
        )
        .await,
    );
    super::super::dispatch::tests::assert_fence(
        state,
        failed.org,
        failed.transfer,
        &failed.owned,
        &failed.allocation,
    )
    .await;
    let outcome =
        super::super::observations::tests::assert_failure(state, failed.org, failed.transfer).await;
    assert_eq!(outcome["transfers"][0]["state"], "finalized_failed");
    let _ = f.headers;
}
