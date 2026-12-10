//! Disposable PostgreSQL economic-parent fixtures, never a native chain proof.
use super::*;
#[track_caller]
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    match v {
        Ok(value) => value,
        Err(error) => panic!("isolated cross-chain reservation: {error:?}"),
    }
}

struct Fixture {
    org: Uuid,
    user: Uuid,
    source: Uuid,
    destination: Uuid,
    parent: Uuid,
    policy: Uuid,
    address: String,
    recipient: String,
}
impl Fixture {
    async fn new(state: &IdentityState) -> Self {
        Self::with_expiry(state, false).await
    }
    async fn with_expiry(state: &IdentityState, expired: bool) -> Self {
        let (org, user, enrollment, source, destination, parent) = (
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
        );
        need(
            db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated CCTP parent QA')")
                .bind(org)
                .execute(&state.pool)
                .await,
        );
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'QA','unusable-test-hash',true,$3)").bind(user).bind(format!("cctp-{user}@example.test")).bind(vec![1u8]).execute(&state.pool).await);
        need(
            db::query(
                "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
            )
            .bind(org)
            .bind(user)
            .execute(&state.pool)
            .await,
        );
        need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging','isolated_cctp',$4,$4,'isolated','https://staging.getazums.com','connected',$5,$6,$7)").bind(enrollment).bind(org).bind(user).bind(crypto::hash(&parent.to_string())).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(&state.pool).await);
        let address = format!("0x{}", &crypto::hash(&source.to_string())[..40]);
        let recipient = format!("0x{}", "32".repeat(20));
        for (id, network, owner) in [
            (source, "base_sepolia", address.clone()),
            (
                destination,
                "solana_devnet",
                azums_providers::native::base58(&need(azums_providers::native::unhex(
                    &crypto::hash(&destination.to_string()),
                ))),
            ),
        ] {
            need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging',$4,$5,$6)").bind(id).bind(org).bind(enrollment).bind(network).bind(Uuid::new_v4()).bind(owner).execute(&state.pool).await);
        }
        let response=need(policy::change(state,org,user,json!({"expected_revision":0,"enabled":true,"max_operation_raw":"1000000","max_daily_raw":"3000000","recipients":[recipient],"wallet_ids":[source,destination],"testnet_unscreened_acknowledged":true,"base_fee_estimates_acknowledged":true,"valid_for_seconds":3600}),Uuid::new_v4()).await);
        let policy = need(uid(need(response["policy"]["id"].as_str().ok_or("policy"))));
        let f = Self {
            org,
            user,
            source,
            destination,
            parent,
            policy,
            address,
            recipient,
        };
        need(db::query("INSERT INTO native_cctp_workflows(id,organization_id,environment,source_wallet_id,destination_wallet_id,source_network,destination_network,merchant_reference,destination_token_account,amount_raw,max_protocol_fee_raw,source_fee_budget_raw,destination_fee_budget_raw,policy_id,created_by,idempotency_hash,request_sha256,created_at,source_authorization_expires_at) VALUES($1,$2,'staging',$3,$4,'base_sepolia','solana_devnet','isolated-parent',$5,1000000,100,1000000000000,1000000,$6,$7,$8,$8,statement_timestamp()-($9*interval '1 second'),statement_timestamp()+interval '5 minutes'-($9*interval '1 second'))").bind(parent).bind(org).bind(source).bind(destination).bind(azums_providers::native::base58(&[34;32])).bind(policy).bind(user).bind(crypto::hash(&parent.to_string())).bind(if expired{600i64}else{0i64}).execute(&state.pool).await);
        f
    }
    fn solana_transaction_id(id: Uuid) -> String {
        let mut bytes = need(azums_providers::native::unhex(&crypto::hash(
            &id.to_string(),
        )));
        bytes.extend(need(azums_providers::native::unhex(&crypto::hash(
            &format!("signature:{id}"),
        ))));
        azums_providers::native::base58(&bytes)
    }
    async fn leg(
        &self,
        state: &IdentityState,
        kind: &str,
        status: &str,
        fee_complete: bool,
    ) -> Uuid {
        need(self.try_leg(state, kind, status, fee_complete, "10").await)
    }
    async fn try_leg(
        &self,
        state: &IdentityState,
        kind: &str,
        status: &str,
        fee_complete: bool,
        actual_raw: &str,
    ) -> std::result::Result<Uuid, db::Error> {
        let id = Uuid::new_v4();
        let (wallet, network) = if kind == "cctp_mint" {
            (self.destination, "solana_devnet")
        } else {
            (self.source, "base_sepolia")
        };
        let txid = if network == "base_sepolia" {
            format!("0x{}", crypto::hash(&id.to_string()))
        } else {
            Self::solana_transaction_id(id)
        };
        let nonce: Option<i64> = if network == "base_sepolia" {
            Some(db::query_scalar("SELECT COALESCE(max(nonce),-1)+1 FROM native_transfers WHERE organization_id=$1 AND wallet_id=$2").bind(self.org).bind(wallet).fetch_one(&state.pool).await?)
        } else {
            None
        };
        let evidence=json!({"execution_outcome":if status=="finalized_failed"{"failed"}else{"succeeded"},"amount_raw":"0","transaction_id":txid,"cctp_observation":if kind=="cctp_mint"{self.mint_snapshot(id)}else{json!({"source_transaction_id":txid})},"network_fee":{"unit":if network=="base_sepolia"{"wei"}else{"lamports"},"execution_raw":actual_raw,"total_raw":if fee_complete{json!(actual_raw)}else{Value::Null},"complete":fee_complete},"rent_lamports_raw":"0"}).to_string();
        db::query("INSERT INTO native_transfers(id,organization_id,wallet_id,environment,network,kind,merchant_reference,recipient,amount_raw,max_fee_raw,policy_id,plan_document,plan_sha256,unsigned_hex,customer_request,credential_id,asset_balance_raw,native_balance_raw,created_by,idempotency_hash,request_sha256,state,signature_cipher,transaction_id,finalized_evidence,signing_attempts,dispatch_attempts,created_at,expires_at,cctp_workflow_id,nonce) VALUES($1,$2,$3,'staging',$4,$5,$6,'isolated',0,1000,$7,'{}',$8,'00','{}','isolated',1000000,10000000000000,$9,$8,$8,$10,$11,$12,$13,1,1,statement_timestamp(),statement_timestamp()+interval '5 minutes',$14,$15)").bind(id).bind(self.org).bind(wallet).bind(network).bind(kind).bind(id.to_string()).bind(self.policy).bind(crypto::hash(&id.to_string())).bind(self.user).bind(status).bind(vec![1u8]).bind(txid).bind(if matches!(status,"finalized"|"finalized_failed"){Some(evidence)}else{None}).bind(self.parent).bind(nonce).execute(&state.pool).await?;
        Ok(id)
    }
    fn mint_snapshot(&self, id: Uuid) -> Value {
        json!({"destination_network":"solana_devnet","destination_transaction_id":Self::solana_transaction_id(id),"message_sha256":crypto::hash(&format!("isolated-mint:{id}")),"nonce":format!("0x{}",crypto::hash(&id.to_string())),"net_amount_raw":"999990","destination_mint_verified":true,"source_burn_verified":false,"ledger_credit_created":false,"billing_operation_created":false,"independent_finality_certified":false,"evidence":{"scope":"isolated_protocol_storage_vector_not_provider_acceptance"}})
    }
    fn source_snapshot(&self, id: Uuid) -> (Vec<u8>, Value) {
        use azums_providers::native::{cctp, solana_public, unhex};
        let mut raw = vec![0; 376];
        raw[..4].copy_from_slice(&1u32.to_be_bytes());
        raw[4..8].copy_from_slice(&6u32.to_be_bytes());
        raw[8..12].copy_from_slice(&5u32.to_be_bytes());
        raw[56..76].copy_from_slice(&need(unhex(cctp::BASE_MESSENGER)));
        raw[76..108].copy_from_slice(&need(solana_public(cctp::SOL_MESSENGER)));
        raw[108..140].copy_from_slice(&need(unhex(&crypto::hash(&self.destination.to_string()))));
        raw[140..144].copy_from_slice(&2000u32.to_be_bytes());
        raw[148..152].copy_from_slice(&1u32.to_be_bytes());
        raw[164..184].copy_from_slice(&need(unhex(azums_providers::balances::BASE_USDC)));
        raw[184..216].fill(34);
        raw[240..248].copy_from_slice(&1000000u64.to_be_bytes());
        raw[260..280].copy_from_slice(&need(unhex(&self.address)));
        raw[304..312].copy_from_slice(&100u64.to_be_bytes());
        let evidence = json!({"basis":"isolated_protocol_storage_vector","genuine_provider_acceptance":false,"execution_fee_wei_raw":"10"});
        let doc = json!({"source_network":"base_sepolia","destination_network":"solana_devnet","source_transaction_id":format!("0x{}",crypto::hash(&id.to_string())),"emitted_message_sha256":azums_providers::digest(&raw),"source_burn_verified":true,"destination_mint_verified":false,"completed_financial_operation":false,"independent_finality_certified":false,"evidence":evidence});
        (raw, doc)
    }
    async fn finalize_source(
        &self,
        state: &IdentityState,
        id: Uuid,
        complete: bool,
        total: &str,
    ) -> Value {
        let (_, source) = self.source_snapshot(id);
        let evidence=json!({"transaction_id":source["source_transaction_id"],"cctp_observation":source,"amount_raw":"0","execution_outcome":"succeeded","network_fee":{"unit":"wei","execution_raw":"10","total_raw":if complete{json!(total)}else{Value::Null},"complete":complete}}).to_string();
        need(
            db::query(
                "UPDATE native_transfers SET state='finalized',finalized_evidence=$2 WHERE id=$1",
            )
            .bind(id)
            .bind(evidence)
            .execute(&state.pool)
            .await,
        );
        source
    }
    async fn archive_source(&self, state: &IdentityState, id: Uuid) -> String {
        use azums_providers::native::{
            cctp::{SourceArchive, SourceArchiveContext},
            hex,
        };
        let (message, source) = self.source_snapshot(id);
        let context = SourceArchiveContext {
            environment: "staging".into(),
            organization_id: self.org,
            workflow_id: self.parent,
            source_transfer_id: id,
            source_network: Network::BaseSepolia,
            source_transaction_id: need(source["source_transaction_id"].as_str().ok_or("id"))
                .into(),
        };
        let mut aad = b"AZUMS-NATIVE-CCTP-SOURCE-ARCHIVE-V1\n".to_vec();
        aad.extend(need(serde_json::to_vec(&context)));
        let body = json!({"message_hex":hex(&message),"transaction_id":context.source_transaction_id,"evidence":source["evidence"],"source_document_sha256":crypto::hash(&source.to_string())});
        let encrypted = need(crypto::seal(
            &state.config.identity_key,
            need(std::str::from_utf8(&aad)),
            body.to_string().as_bytes(),
        ));
        let record = json!({"version":1,"encrypted_hex":hex(&encrypted)}).to_string();
        let parsed: SourceArchive = need(serde_json::from_str(&record));
        assert_eq!(
            need(parsed.open(&state.config.identity_key, &context))
                .original()
                .document(),
            source,
            "RustCrypto storage envelope and provider ring archive must interoperate without changing the accepted snapshot"
        );
        need(db::query("INSERT INTO native_cctp_source_archives(organization_id,workflow_id,source_transfer_id,source_network,source_transaction_id,source_document,source_document_sha256,archive_document,archive_sha256) VALUES($1,$2,$3,'base_sepolia',$4,$5,$6,$7,$8)").bind(self.org).bind(self.parent).bind(id).bind(&context.source_transaction_id).bind(source.to_string()).bind(crypto::hash(&source.to_string())).bind(&record).bind(crypto::hash(&record)).execute(&state.pool).await);
        record
    }
    async fn complete(&self, state: &IdentityState, source: Uuid, destination: Uuid) -> Value {
        let (_, source_doc) = self.source_snapshot(source);
        let document = json!({"native_workflow_settlement_observed":true,"amount_raw":"1000000","net_amount_raw":"999990","protocol_fee_raw":"10","source_burn":source_doc,"destination_mint":self.mint_snapshot(destination)});
        let raw = document.to_string();
        need(db::query("INSERT INTO native_cctp_completions(organization_id,workflow_id,source_transfer_id,destination_transfer_id,net_amount_raw,protocol_fee_raw,document,document_sha256) VALUES($1,$2,$3,$4,999990,10,$5,$6)").bind(self.org).bind(self.parent).bind(source).bind(destination).bind(&raw).bind(crypto::hash(&raw)).execute(&state.pool).await);
        document
    }
    async fn projection(&self, state: &IdentityState) -> Value {
        let raw:String=need(db::query_scalar("SELECT json_build_object('principal',principal_held::text,'source_fee',source_fee_held::text,'destination_fee',destination_fee_held::text,'unclosed_fees',unclosed_fees,'burned',source_burned,'completed',completed)::text FROM native_cctp_reservations WHERE id=$1").bind(self.parent).fetch_one(&state.pool).await);
        need(decode(&raw))
    }
}

pub(super) async fn assert_storage(state: &IdentityState) {
    let f = Fixture::new(state).await;
    assert_eq!(f.projection(state).await["principal"], "1000000");
    let f = &f;
    let attempt = |n: u64| async move {
        let input = transfers::Create {
            asset: None,
            wallet_id: f.source,
            merchant_reference: format!("cctp-reservation-payout-{n}"),
            recipient: f.recipient.clone(),
            amount_raw: "1000000".into(),
            max_fee_raw: "1000000000000".into(),
            source_token_account: None,
            destination_token_account: None,
            fee_sponsorship_requested: false,
        };
        let plan = quoted_plan(azums_providers::native::usdc::BaseUsdcTransfer {
            sender: f.address.clone(),
            recipient: f.recipient.clone(),
            amount_raw: input.amount_raw.clone(),
            nonce: n,
            gas_price_wei: "1000000".into(),
            gas_limit: 100000,
            fee_quote: None,
        });
        let k = crypto::hash(&input.merchant_reference);
        transfers::admit(state,f.org,f.user,transfers::Admission{k:&k,request_sha:&k,input:&input,kind:"payout",plan:&plan,wallet:&json!({"network":"base_sepolia","address":f.address,"child":Uuid::new_v4(),"credential_id":"isolated"}),balance:&json!({"assets":[{"symbol":"USDC","raw":"2000000"},{"symbol":"ETH","raw":"1000000000000000000"}]}),company_quote:None}).await
    };
    let (a, b) = tokio::join!(attempt(0), attempt(1));
    assert_eq!(
        usize::from(a.is_ok()) + usize::from(b.is_ok()),
        1,
        "parent and payout must compete for one balance under the same organization lock"
    );
    let failure = if let Err(e) = a {
        e
    } else {
        need(b.err().ok_or("second failed admission"))
    };
    assert_eq!(failure.0, StatusCode::FORBIDDEN);
    let principal:String=need(db::query_scalar("SELECT principal_raw::text FROM native_wallet_liabilities WHERE organization_id=$1 AND wallet_id=$2").bind(f.org).bind(f.source).fetch_one(&state.pool).await);
    assert_eq!(principal, "2000000");

    let approval = f.leg(state, "cctp_approval", "finalized", false).await;
    assert_eq!(
        f.projection(state).await["principal"],
        "1000000",
        "allowance never releases payment principal"
    );
    assert_eq!(f.projection(state).await["unclosed_fees"], 1);
    // A new leg is forbidden while original fees are incomplete.
    let fees =
        json!({"network_fee":{"unit":"wei","total_raw":"10","execution_raw":"10","complete":true}})
            .to_string();
    need(db::query("INSERT INTO native_transfer_fee_observations(id,organization_id,transfer_id,document,document_sha256,conflict) VALUES($1,$2,$3,$4,$5,false)").bind(Uuid::new_v4()).bind(f.org).bind(approval).bind(&fees).bind(crypto::hash(&fees)).execute(&state.pool).await);
    let burn = f.leg(state, "cctp_burn", "unknown_outcome", false).await;
    assert_eq!(
        f.projection(state).await["principal"],
        "1000000",
        "uncertain burn retains its original principal"
    );
    assert!(db::query("INSERT INTO native_cctp_closures(organization_id,workflow_id,reason,created_by) VALUES($1,$2,'closed_before_burn',$3)").bind(f.org).bind(f.parent).bind(f.user).execute(&state.pool).await.is_err());
    let source_doc = f.finalize_source(state, burn, true, "10").await;
    let blocked = need(
        f.try_leg(state, "cctp_mint", "finalized", true, "10")
            .await
            .err()
            .ok_or("archive guard"),
    );
    assert!(
        blocked
            .to_string()
            .contains("accepted source recovery archive required")
    );
    f.archive_source(state, burn).await;
    assert_eq!(f.projection(state).await["principal"], "0");
    assert_eq!(f.projection(state).await["burned"], true);
    assert_eq!(need(db::query_scalar::<_,i64>("SELECT count(*) FROM native_completed_operations WHERE organization_id=$1 AND kind='cross_chain'").bind(f.org).fetch_one(&state.pool).await),0,"source burn is not a completed cross-chain operation");
    let mint = f.leg(state, "cctp_mint", "finalized", true).await;
    for id in [approval, burn, mint] {
        need(db::query("INSERT INTO native_usage_events(id,organization_id,source_kind,source_id,service) VALUES($1,$2,'transfer',$3,'isolated_internal_leg')").bind(Uuid::new_v4()).bind(f.org).bind(id).execute(&state.pool).await);
    }
    let document=json!({"native_workflow_settlement_observed":true,"amount_raw":"1000000","net_amount_raw":"999990","protocol_fee_raw":"10","source_burn":source_doc,"destination_mint":f.mint_snapshot(mint)}).to_string();
    let insert = || {
        db::query("INSERT INTO native_cctp_completions(organization_id,workflow_id,source_transfer_id,destination_transfer_id,net_amount_raw,protocol_fee_raw,document,document_sha256) VALUES($1,$2,$3,$4,999990,10,$5,$6) ON CONFLICT(workflow_id) DO NOTHING").bind(f.org).bind(f.parent).bind(burn).bind(mint).bind(&document).bind(crypto::hash(&document))
    };
    let (a, b) = tokio::join!(insert().execute(&state.pool), insert().execute(&state.pool));
    assert_eq!(need(a).rows_affected() + need(b).rows_affected(), 1);
    assert_eq!(f.projection(state).await["completed"], true);
    assert_eq!(f.projection(state).await["source_fee"], "0");
    let usage = need(usage::read(state, f.org).await);
    assert_eq!(usage["usage"]["completed_operations"], 1);
    assert_eq!(usage["usage"]["cross_chain_workflows"], 1);
    assert_eq!(
        usage["usage"]["active_wallets"], 1,
        "both native accounts belong to one logical wallet enrollment"
    );
    assert_eq!(usage["quotes"][0]["cctp_total_minor"], "35");
    assert_eq!(usage["quotes"][0]["total_minor"], "35");
    assert_eq!(
        need(
            db::query_scalar::<_, i64>(
                "SELECT count(*) FROM native_completed_operations WHERE organization_id=$1"
            )
            .bind(f.org)
            .fetch_one(&state.pool)
            .await
        ),
        1,
        "one economic parent; no extra successful approval, burn or mint operations"
    );
    for statement in [
        "DELETE FROM native_cctp_workflows WHERE id=$1",
        "DELETE FROM native_cctp_completions WHERE workflow_id=$1",
        "UPDATE native_cctp_workflows SET amount_raw=amount_raw+1 WHERE id=$1",
    ] {
        assert!(
            db::query(statement)
                .bind(f.parent)
                .execute(&state.pool)
                .await
                .is_err()
        );
    }
    let mut staff_conn = need(state.pool.acquire().await);
    let staff = need(crate::staff_sections::read(&mut staff_conn, &state.config, "payments").await);
    let staff_rows = need(staff["rows"].as_array().ok_or("staff payments"));
    assert!(
        staff_rows
            .iter()
            .any(|r| r["id"] == f.parent.to_string() && r["state"] == "Cross-chain: completed")
    );
    assert!(
        !staff_rows
            .iter()
            .any(|r| r["id"] == burn.to_string() || r["id"] == mint.to_string())
    );
    drop(staff_conn);
    let billing = need(usage::read(state, f.org).await);
    assert_eq!(billing["usage"]["completed_operations"], 1);
    assert_eq!(billing["usage"]["cross_chain_workflows"], 1);
    assert_eq!(
        billing["usage"]["active_wallets"], 1,
        "two accounts in one enrollment are one active logical wallet"
    );
    assert_eq!(billing["quotes"][0]["total_minor"], "35");
    let mut headers = HeaderMap::new();
    headers.insert(
        "idempotency-key",
        need("cctp_original_usage_invoice".parse()),
    );
    let input = json!({"plan_id":"launch","period":billing["usage"]["period"],"expected_usage_sha256":billing["usage"]["usage_sha256"],"pricing_version":billing["quotes"][0]["pricing_version"]});
    let (a, b) = tokio::join!(
        usage::create(
            state,
            f.org,
            f.user,
            &headers,
            input.clone(),
            Uuid::new_v4()
        ),
        usage::create(state, f.org, f.user, &headers, input, Uuid::new_v4())
    );
    let invoice = need(a);
    assert_eq!(
        invoice["original_invoice_id"],
        need(b)["original_invoice_id"]
    );
    assert_eq!(
        invoice["invoices"][0]["document"]["quote"]["cctp_total_minor"],
        "35"
    );
    let id = need(uid(need(
        invoice["original_invoice_id"].as_str().ok_or("id"),
    )));
    let complete = need(usage::invoice(state, f.org, id).await);
    let mut legacy = complete["invoice"]["document"].clone();
    need(legacy["usage"].as_object_mut().ok_or("usage")).remove("cross_chain_workflows");
    for key in ["cctp_workflows", "cctp_surcharge_minor", "cctp_total_minor"] {
        need(legacy["quote"].as_object_mut().ok_or("quote")).remove(key);
    }
    // This fixture predates CCTP metering: preserve its saved amount and hash.
    legacy["quote"]["total_minor"] = json!("0");
    legacy["usage"]["sources"] = json!([]);
    legacy["usage"]["completed_operations"] = json!(0);
    legacy["usage"]["active_wallets"] = json!(0);
    let old_usage_sha=crypto::hash(&json!({"organization_id":f.org,"period":billing["usage"]["period"],"basis":"native_completed_operations_v1","sources":[],"active_wallets":0,"team_seats":1}).to_string());
    legacy["usage"]["usage_sha256"] = json!(old_usage_sha);

    let raw = legacy.to_string();
    let legacy_id = Uuid::new_v4();
    let k = crypto::hash(&legacy_id.to_string());
    let legacy_input = json!({"plan_id":"launch","period":billing["usage"]["period"],"expected_usage_sha256":old_usage_sha,"pricing_version":billing["quotes"][0]["pricing_version"]});
    let request_sha=crypto::hash(&json!({"plan_id":"launch","period":billing["usage"]["period"],"usage":old_usage_sha,"pricing_version":billing["quotes"][0]["pricing_version"]}).to_string());

    need(db::query("INSERT INTO commercial_native_usage_invoices(id,organization_id,environment,created_by,idempotency_hash,request_sha256,period,plan_id,pricing_version,usage_sha256,document,document_sha256) VALUES($1,$2,'staging',$3,$4,$10,$5,'launch',$6,$9,$7,$8)").bind(legacy_id).bind(f.org).bind(f.user).bind(k).bind(need(billing["usage"]["period"].as_str().ok_or("period"))).bind(need(billing["quotes"][0]["pricing_version"].as_str().ok_or("version"))).bind(&raw).bind(crypto::hash(&raw)).bind(&old_usage_sha).bind(request_sha).execute(&state.pool).await);
    let old = need(usage::invoice(state, f.org, legacy_id).await);
    assert_eq!(old["invoice"]["document"], legacy);
    assert_eq!(old["invoice"]["document_sha256"], crypto::hash(&raw));
    assert_eq!(old["invoice"]["document"]["quote"]["total_minor"], "0");
    headers.insert("idempotency-key", need(legacy_id.to_string().parse()));
    let legacy_response =
        need(usage::create(state, f.org, f.user, &headers, legacy_input, Uuid::new_v4()).await);
    assert_eq!(legacy_response["basis"], "native_completed_operations_v1");
    assert_eq!(legacy_response["quotes"][0]["total_minor"], "0");
    assert_eq!(legacy_response["usage"]["completed_operations"], 0);
    assert_eq!(
        legacy_response["invoices"][0]["document_sha256"],
        crypto::hash(&raw)
    );
    let token = crypto::random_token();
    need(
        db::query(
            "INSERT INTO iam_sessions(id,user_id,token_hash,mfa_verified) VALUES($1,$2,$3,true)",
        )
        .bind(Uuid::new_v4())
        .bind(f.user)
        .bind(crypto::hash(&token))
        .execute(&state.pool)
        .await,
    );
    let mut session_headers = HeaderMap::new();
    session_headers.insert(
        "cookie",
        need(format!("__Host-azums_staging_session={token}").parse()),
    );
    let path = format!("/v1/organizations/{}/native/cross-chain", f.org);
    let mut public = need(
        route(
            state,
            &Method::GET,
            &path,
            &session_headers,
            Value::Null,
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(public["summary"]["total_count"], 1);
    assert_eq!(public["workflows"][0]["stage"], "completed");
    assert_eq!(public["workflows"][0]["source_recovery_status"], "ready");
    assert!(!public.to_string().contains("encrypted_hex"));
    assert_eq!(public["summary"]["completed_net_raw"], "999990");
    let workflow = need(
        super::super::super::workflows::route(
            state,
            &Method::GET,
            &format!(
                "/v1/organizations/{}/workflows/native_cross_chain/{}",
                f.org, f.parent
            ),
            &session_headers,
        )
        .await,
    );
    assert_eq!(workflow["source_href"], "/app/cross-chain");
    assert_eq!(workflow["phase"], "recorded");
    assert_eq!(workflow["amount"]["raw"], "1000000");
    let activity = need(
        super::super::super::workflows::route(
            state,
            &Method::GET,
            &format!("/v1/organizations/{}/workflows", f.org),
            &session_headers,
        )
        .await,
    );
    let activities = need(activity["operations"].as_array().ok_or("activities"));
    assert_eq!(
        activities
            .iter()
            .filter(|r| r["kind"] == "native_cross_chain")
            .count(),
        1
    );
    assert!(
        activities
            .iter()
            .all(|r| r["id"] != burn.to_string() && r["id"] != mint.to_string())
    );
    let outcome = need(
        route(
            state,
            &Method::GET,
            &format!(
                "/v1/organizations/{}/native/outcomes/cross_chain/{}",
                f.org, f.parent
            ),
            &session_headers,
            Value::Null,
            Uuid::new_v4(),
        )
        .await,
    );
    assert_eq!(outcome["source"]["facts"]["status"], "observed_complete");
    assert_eq!(outcome["source"]["facts"]["expected_raw"], "999900");
    assert_eq!(outcome["source"]["facts"]["observed_raw"], "999990");
    let outcome_receipt = super::super::outcomes::assert_storage(
        state,
        f.org,
        f.user,
        &session_headers,
        "cross_chain",
        f.parent,
        azums_providers::native_receipts::Status::ObservedComplete,
    )
    .await;
    assert!(
        super::super::outcomes::preview(state, f.org, "transfer", burn)
            .await
            .is_err(),
        "internal burn is not a separately completed payment"
    );
    let records = need(super::super::records::list(state, f.org).await);
    assert_eq!(records["counts"]["completed_cross_chain_operations"], 1);
    let ordinary:i64=need(db::query_scalar("SELECT count(*) FROM native_transfers WHERE organization_id=$1 AND state='finalized' AND cctp_workflow_id IS NULL").bind(f.org).fetch_one(&state.pool).await);
    assert_eq!(records["counts"]["finalized_transfers"], ordinary);
    let mut rotated = (*state.config).clone();
    rotated.identity_key = [8; 32];
    let wrong_key = IdentityState {
        pool: state.pool.clone(),
        config: std::sync::Arc::new(rotated),
    };
    let review = need(super::super::cross_chain::list(&wrong_key, f.org, None).await);
    assert_eq!(review["workflows"][0]["source_recovery_status"], "review");
    assert_eq!(
        review["workflows"][0]["stage"], "completed",
        "archive unavailability cannot erase original settlement"
    );
    assert!(!review.to_string().contains("encrypted_hex"));
    let unavailable =
        need(super::super::outcomes::preview(&wrong_key, f.org, "cross_chain", f.parent).await);
    assert_eq!(unavailable["source"]["facts"]["status"], "review");
    assert!(unavailable["source"]["facts"]["observed_raw"].is_null());
    let retained_receipt_id = need(uid(need(
        outcome_receipt["receipt"]["document"]["receipt_id"]
            .as_str()
            .ok_or("receipt id"),
    )));
    assert_eq!(
        need(super::super::outcomes::receipt(&wrong_key, f.org, retained_receipt_id).await),
        outcome_receipt,
        "key unavailability must not rewrite a previously signed as-of receipt"
    );

    let foreign_source = Fixture::new(state).await;
    for (kind, source) in [("transfer", burn), ("cross_chain", foreign_source.parent)] {
        let error=db::query("INSERT INTO native_outcome_receipts(id,organization_id,environment,source_kind,source_id,source_sha256,created_by,idempotency_hash,request_sha256,issuer_key_id,document,document_sha256) SELECT $2,organization_id,environment,$3,$4,source_sha256,created_by,$5,request_sha256,issuer_key_id,document,document_sha256 FROM native_outcome_receipts WHERE id=$1").bind(retained_receipt_id).bind(Uuid::new_v4()).bind(kind).bind(source).bind(crypto::hash(&Uuid::new_v4().to_string())).execute(&state.pool).await.err().unwrap_or_else(||panic!("invalid parent receipt source admitted"));
        assert!(
            error
                .as_database_error()
                .is_some_and(|e| e.message().contains(
                    "outcome source must be an original tenant payment or cross-chain parent"
                )),
            "exact source binding guard required"
        );
    }
    let limited = format!("azums_staging_{}", crypto::random_token());
    need(db::query("INSERT INTO iam_api_keys(id,organization_id,name,token_hash,prefix,scopes,environment,created_by,expires_at) VALUES($1,$2,'Isolated CCTP scope',$3,'azums_staging_qa',$4,'staging',$5,now()+interval '1 hour')").bind(Uuid::new_v4()).bind(f.org).bind(crypto::hash(&limited)).bind(vec!["organization:read","collections:read"]).bind(f.user).execute(&state.pool).await);
    let mut mixed = session_headers.clone();
    mixed.insert("authorization", need(format!("Bearer {limited}").parse()));
    assert!(
        route(
            state,
            &Method::GET,
            &path,
            &mixed,
            Value::Null,
            Uuid::new_v4()
        )
        .await
        .is_err(),
        "a limited key must not borrow an owner cookie"
    );
    public["request_id"] = json!(Uuid::new_v4());
    let another = Fixture::new(state).await;
    assert_eq!(
        need(
            route(
                state,
                &Method::GET,
                &format!(
                    "/v1/organizations/{}/native/cross-chain/{}",
                    f.org, another.parent
                ),
                &session_headers,
                Value::Null,
                Uuid::new_v4()
            )
            .await
            .err()
            .ok_or("foreign record")
        )
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        need(
            route(
                state,
                &Method::GET,
                &format!("/v1/organizations/{}/native/cross-chain", another.org),
                &session_headers,
                Value::Null,
                Uuid::new_v4()
            )
            .await
            .err()
            .ok_or("foreign tenant")
        )
        .0,
        StatusCode::NOT_FOUND
    );
    let payouts = need(transfers::list(state, f.org, None).await);
    assert!(
        need(payouts["transfers"].as_array().ok_or("transfers"))
            .iter()
            .all(|r| r["kind"] == "payout")
    );
    assert_eq!(
        need(
            route(
                state,
                &Method::GET,
                &format!(
                    "/v1/organizations/{}/native/payouts/{burn}/signing-request",
                    f.org
                ),
                &session_headers,
                Value::Null,
                Uuid::new_v4()
            )
            .await
            .err()
            .ok_or("internal leg ordinary endpoint")
        )
        .0,
        StatusCode::NOT_FOUND
    );
    need(
        db::query("UPDATE iam_sessions SET mfa_verified=false WHERE token_hash=$1")
            .bind(crypto::hash(&token))
            .execute(&state.pool)
            .await,
    );
    assert!(
        route(
            state,
            &Method::GET,
            &path,
            &session_headers,
            Value::Null,
            Uuid::new_v4()
        )
        .await
        .is_err()
    );
    if let Ok(path) = std::env::var("AZUMS_TEST_NATIVE_CCTP_ECONOMICS") {
        need(std::fs::write(
            path,
            need(serde_json::to_vec(
                &json!({"billing":billing,"invoice":complete,"legacy_invoice":old,"legacy_response":legacy_response,"cross_chain":public,"outcome":outcome,"outcome_receipt":outcome_receipt,"records":records,"workflow":workflow}),
            )),
        ));
    }
    // A different unfunded fixture closes before any source request; all holds release once.
    let unsigned = Fixture::new(state).await;
    need(db::query("INSERT INTO native_cctp_closures(organization_id,workflow_id,reason,created_by) VALUES($1,$2,'closed_before_burn',$3)").bind(unsigned.org).bind(unsigned.parent).bind(unsigned.user).execute(&state.pool).await);
    assert_eq!(unsigned.projection(state).await["principal"], "0");
    assert_eq!(unsigned.projection(state).await["source_fee"], "0");
    let expired = Fixture::with_expiry(state, true).await;
    let (a, b) = tokio::join!(
        transfers::expire_cross_chain_unsigned(state),
        transfers::expire_cross_chain_unsigned(state)
    );
    assert_eq!(need(a) + need(b), 1);
    assert_eq!(expired.projection(state).await["principal"], "0");
    assert_eq!(need(transfers::expire_cross_chain_unsigned(state).await), 0);
    // Source fee review must not strand an accepted burn. These are isolated
    // protocol/storage vectors, never evidence of an actual provider payment.
    for (complete, total, expected_review) in [(false, "10", false), (true, "1000000000001", true)]
    {
        let recovery = Fixture::new(state).await;
        let source = recovery
            .leg(state, "cctp_burn", "unknown_outcome", false)
            .await;
        recovery
            .finalize_source(state, source, complete, total)
            .await;
        recovery.archive_source(state, source).await;
        let mint = recovery.leg(state, "cctp_mint", "finalized", true).await;
        recovery.complete(state, source, mint).await;
        let read = need(super::super::cross_chain::list(state, recovery.org, None).await);
        assert_eq!(read["workflows"][0]["stage"], "completed");
        assert_eq!(read["workflows"][0]["fee_review"], expected_review);
        assert_eq!(read["workflows"][0]["source_recovery_status"], "ready");
        assert_eq!(
            recovery.projection(state).await["unclosed_fees"],
            if complete { 0 } else { 1 }
        );
        if !complete {
            assert_ne!(recovery.projection(state).await["source_fee"], "0");
        }
        for q in [
            "DELETE FROM native_cctp_source_archives WHERE workflow_id=$1",
            "UPDATE native_cctp_source_archives SET archive_document=archive_document WHERE workflow_id=$1",
        ] {
            assert!(
                db::query(q)
                    .bind(recovery.parent)
                    .execute(&state.pool)
                    .await
                    .is_err()
            );
        }
    }
    for (complete, cost) in [(false, "10"), (true, "1000001")] {
        let exhausted = Fixture::new(state).await;
        let source = exhausted
            .leg(state, "cctp_burn", "unknown_outcome", false)
            .await;
        exhausted.finalize_source(state, source, true, "10").await;
        exhausted.archive_source(state, source).await;
        need(
            exhausted
                .try_leg(state, "cctp_mint", "finalized_failed", complete, cost)
                .await,
        );
        assert!(
            exhausted
                .try_leg(state, "cctp_mint", "awaiting_signature", false, "10")
                .await
                .is_err(),
            "uncertain or exhausted destination costs cannot buy another attempt"
        );
    }
    let pending = Fixture::new(state).await;
    pending
        .leg(state, "cctp_burn", "unknown_outcome", false)
        .await;
    assert_eq!(pending.projection(state).await["principal"], "1000000");
    assert_eq!(pending.projection(state).await["unclosed_fees"], 1);
    let original_recovery = need(super::super::records::list(state, pending.org).await);
    assert_eq!(
        original_recovery["recovery"].as_array().map(Vec::len),
        Some(1)
    );
    assert_eq!(
        original_recovery["recovery"][0]["id"],
        pending.parent.to_string()
    );
    assert_eq!(original_recovery["recovery"][0]["kind"], "cross_chain");
    assert_eq!(original_recovery["recovery"][0]["amount_raw"], "1000000");
}
