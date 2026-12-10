//! Isolated protocol/PostgreSQL fixtures. No RPC, funding or customer device.
use super::*;
use ring::signature::{Ed25519KeyPair, KeyPair};

#[track_caller]
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("isolated company fee QA: {e:?}"))
}
fn b58(bytes: &[u8]) -> String {
    azums_providers::native::base58(bytes)
}
struct Candidate {
    org: Uuid,
    user: Uuid,
    key: Ed25519KeyPair,
    input: transfers::Create,
    plan: transfers::Plan,
    quote: FeeQuote,
    control: Value,
    balance: Value,
    original: String,
    sha: String,
}
impl Candidate {
    async fn admit(&self, state: &IdentityState) -> Result<Uuid> {
        transfers::admit(
            state,
            self.org,
            self.user,
            transfers::Admission {
                k: &self.original,
                request_sha: &self.sha,
                input: &self.input,
                kind: "payout",
                plan: &self.plan,
                wallet: &self.control,
                balance: &self.balance,
                company_quote: Some(&self.quote),
            },
        )
        .await
    }
    fn signature(&self) -> transfers::Signature {
        let signature = self.key.sign(&need(self.plan.unsigned()));
        transfers::Signature {
            r: azums_providers::native::hex(&signature.as_ref()[..32]),
            s: azums_providers::native::hex(&signature.as_ref()[32..]),
            v: "00".into(),
            fee_payer_signature: None,
            event_account_signature: None,
        }
    }
}

async fn revoked_while_waiting(
    state: &IdentityState,
    candidate: &Candidate,
    original: Option<Uuid>,
    path: &str,
    settings: &str,
) {
    let mut holder = need(state.pool.begin().await);
    need(lock_company(&mut holder, &candidate.quote.approval.fee_payer).await);
    let operation = async {
        let mut tx = need(state.pool.begin().await);
        need(
            db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
                .bind(candidate.org)
                .fetch_one(&mut *tx)
                .await,
        );
        let result = if let Some(id) = original {
            current_original(&mut tx, state, candidate.org, id)
                .await
                .map(|_| ())
        } else {
            let transfers::Plan::SolanaDevnet(plan) = &candidate.plan else {
                panic!("isolated Solana plan");
            };
            admit(
                &mut tx,
                state,
                candidate.org,
                plan,
                &candidate.quote,
                &candidate.input.max_fee_raw,
                need(i64::try_from(now() + 300)),
            )
            .await
            .map(|_| ())
        };
        need(tx.rollback().await);
        result
    };
    let revoke = async {
        // Observe a real blocked advisory-lock request, rather than hoping that
        // a timer happens to let admission cache the old private configuration.
        need(tokio::time::timeout(std::time::Duration::from_secs(5),async {
            loop {
                let waiting:bool=need(db::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_locks l JOIN pg_stat_activity a ON a.pid=l.pid WHERE l.locktype='advisory' AND NOT l.granted AND a.datname=current_database() AND a.query LIKE '%native-company-fee:%')").fetch_one(&state.pool).await);
                if waiting {break;}
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await);
        need(std::fs::remove_file(path));
        need(holder.rollback().await);
    };
    let (result, ()) = tokio::join!(operation, revoke);
    assert!(
        matches!(result, Err(Error(StatusCode::SERVICE_UNAVAILABLE, _))),
        "a revoked approval must be re-read after the payer lock: {result:?}"
    );
    need(std::fs::write(path, settings));
}
pub(crate) async fn assert_storage(state: &IdentityState) -> Value {
    let path = need(std::env::var("AZUMS_SOLANA_COMPANY_FEES_FILE"));
    // The wrapper chooses a new private disposable directory. Never overwrite a
    // configured key or accept a hosted path. This known fixture key has no funds.
    assert!(path.contains("commercial-qa") && path.ends_with("isolated-no-funds-company-key.json"));
    assert!(!std::path::Path::new(&path).exists());
    let payer_key = need(Ed25519KeyPair::from_seed_unchecked(&[33; 32]));
    let orgs = [Uuid::new_v4(), Uuid::new_v4()];
    let user = Uuid::new_v4();
    need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'Gas protocol QA','unusable-test-hash',true,$3)").bind(user).bind(format!("gas-{user}@example.test")).bind(vec![1u8]).execute(&state.pool).await);
    for org in orgs {
        need(
            db::query("INSERT INTO organizations(id,name) VALUES($1,'Isolated company fee QA')")
                .bind(org)
                .execute(&state.pool)
                .await,
        );
        need(
            db::query(
                "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
            )
            .bind(org)
            .bind(user)
            .execute(&state.pool)
            .await,
        );
    }
    let approval = CompanyApproval {
        approval_id: Uuid::new_v4(),
        issued_at_epoch: now(),
        expires_at_epoch: now() + 900,
        fee_payer: b58(payer_key.public_key().as_ref()),
        global_daily_limit_lamports: "60000".into(),
        organizations: orgs
            .iter()
            .map(
                |org| azums_providers::native::sponsorship::OrganizationAllowance {
                    organization_id: *org,
                    daily_limit_lamports: "30000".into(),
                    per_transfer_limit_lamports: "10000".into(),
                },
            )
            .collect(),
    };
    let settings=json!({"purpose":"AZUMS_SOLANA_DEVNET_COMPANY_FEES_V1","environment":"staging","network":"solana_devnet","seed_hex":azums_providers::native::hex(&[33;32]),"approval":approval}).to_string();
    need(std::fs::write(&path, &settings));
    let mut candidates = Vec::new();
    for (i, org) in [orgs[0], orgs[1], orgs[0], orgs[1]].into_iter().enumerate() {
        let key = need(Ed25519KeyPair::from_seed_unchecked(&[50 + i as u8; 32]));
        let owner = b58(key.public_key().as_ref());
        let enrollment = Uuid::new_v4();
        let wallet = Uuid::new_v4();
        need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging',$4,$5,$5,'isolated','https://staging.getazums.com','connected',$6,$7,$8)").bind(enrollment).bind(org).bind(user).bind(format!("gas-qa-{i}")).bind(crypto::hash(&format!("gas-qa-{i}"))).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(&state.pool).await);
        need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging','solana_devnet',$4,$5)").bind(wallet).bind(org).bind(enrollment).bind(Uuid::new_v4()).bind(&owner).execute(&state.pool).await);
        let recipient = b58(&[80 + i as u8; 32]);
        let source = b58(&[90 + i as u8; 32]);
        let destination = b58(&[100 + i as u8; 32]);
        let p: SolanaUsdcTransfer = need(serde_json::from_value(
            json!({"source":{"address":source,"owner":owner,"amount":100000000,"slot":100},"destination":{"address":destination,"owner":recipient,"amount":0,"slot":100},"amount_raw":"1000000","recent_blockhash":b58(&[110+i as u8;32]),"last_valid_block_height":99999}),
        ));
        let p = need(p.with_fee_payer(&approval.fee_payer));
        let quote = FeeQuote {
            approval: approval.clone(),
            approval_sha256: need(approval.digest()),
            fee_lamports: 10000,
            balance_lamports: 30000,
            balance_slot: 100,
            fee_slot: 100,
            observed_epoch: now(),
            unsigned_sha256: azums_providers::digest(&need(p.message())),
        };
        let input = transfers::Create {
            asset: None,
            fee_sponsorship_requested: true,
            wallet_id: wallet,
            merchant_reference: format!("gas-original-{i}"),
            recipient: recipient.clone(),
            amount_raw: "1000000".into(),
            max_fee_raw: "10000".into(),
            source_token_account: Some(source),
            destination_token_account: Some(destination),
        };
        let original = crypto::hash(&format!("gas-original-{i}"));
        let sha = crypto::hash(&json!({"kind":"payout","intent":input}).to_string());
        candidates.push(Candidate {org,user,key,input,plan:transfers::Plan::SolanaDevnet(p),quote,control:json!({"network":"solana_devnet","address":owner,"child":Uuid::new_v4(),"credential_id":"protocol-only"}),balance:json!({"assets":[{"symbol":"USDC","raw":"100000000"},{"symbol":"SOL","raw":"0"}]}),original,sha});
    }
    let mut h = HeaderMap::new();
    h.insert("idempotency-key", need("gas_policy_qa_original".parse()));
    let body = json!({"expected_revision":0,"enabled":true,"daily_limit_lamports":"30000","per_transfer_limit_lamports":"10000","valid_for_seconds":600});
    for org in orgs {
        need(change(state, org, user, &h, body.clone(), Uuid::new_v4()).await);
        let wallets: Vec<_> = candidates
            .iter()
            .filter(|v| v.org == org)
            .map(|v| v.input.wallet_id)
            .collect();
        let recipients: Vec<_> = candidates
            .iter()
            .filter(|v| v.org == org)
            .map(|v| v.input.recipient.clone())
            .collect();
        need(policy::change(state,org,user,json!({"expected_revision":0,"enabled":true,"max_operation_raw":"1000000","max_daily_raw":"100000000","recipients":recipients,"wallet_ids":wallets,"testnet_unscreened_acknowledged":true,"valid_for_seconds":600}),Uuid::new_v4()).await);
    }
    let (a, b, c, d) = tokio::join!(
        candidates[0].admit(state),
        candidates[1].admit(state),
        candidates[2].admit(state),
        candidates[3].admit(state)
    );
    let mut accepted = Vec::new();
    let mut rejected = 0;
    for (i, r) in [a, b, c, d].into_iter().enumerate() {
        match r {
            Ok(id) => accepted.push((i, id)),
            Err(Error(StatusCode::FORBIDDEN, _)) => rejected += 1,
            other => panic!("unexpected isolated company admission: {other:?}"),
        }
    }
    assert_eq!(
        (accepted.len(), rejected),
        (3, 1),
        "one global balance across tenants, not one per caller"
    );
    let total:String=need(db::query_scalar("SELECT sum(maximum_lamports)::text FROM native_company_fee_reservations WHERE fee_payer=$1 AND state='reserved'").bind(&approval.fee_payer).fetch_one(&state.pool).await);
    assert_eq!(total, "30000");
    let (i, id) = accepted[0];
    let original = &candidates[i];
    revoked_while_waiting(state, original, None, &path, &settings).await;
    revoked_while_waiting(state, original, Some(id), &path, &settings).await;
    need(std::fs::remove_file(&path));
    let response =
        need(transfers::accept_signature(state, original.org, id, original.signature()).await);
    assert_eq!(response["transfers"][0]["state"], "signing_unknown");
    assert_eq!(
        response["transfers"][0]["customer_signature_retained"],
        true
    );
    assert_eq!(response["transfers"][0]["transaction_id"], Value::Null);
    assert!(
        transfers::cancel_unsigned(state, original.org, id)
            .await
            .is_err()
    );
    assert_eq!(
        need(read(state, original.org).await)["reservations"][0]["state"],
        "reserved"
    );
    let mut changed_settings: Value = need(serde_json::from_str(&settings));
    changed_settings["approval"]["approval_id"] = json!(Uuid::new_v4());
    need(std::fs::write(&path, changed_settings.to_string()));
    assert!(
        complete(state, original.org, id).await.is_err(),
        "retained proof cannot silently adopt a replacement company approval"
    );
    need(std::fs::write(&path, &settings));
    let (a, b) = tokio::join!(
        complete(state, original.org, id),
        complete(state, original.org, id)
    );
    need(a);
    need(b);
    let (plan, signed, _) = need(transfers::signed_plan(state, original.org, id).await);
    assert_eq!(signed.bytes()[0], 2);
    let signed_id = signed.id().to_owned();
    let visible = need(transfers::list(state, original.org, Some(id)).await);
    assert_eq!(visible["transfers"][0]["state"], "signed");
    assert_eq!(visible["transfers"][0]["transaction_id"], Value::Null);
    for view in [
        visible,
        need(records::list(state, original.org).await),
        need(outcomes::preview(state, original.org, "transfer", id).await),
    ] {
        assert!(
            !view.to_string().contains(&signed_id),
            "no company co-signature before dispatch"
        );
    }
    assert!(
        transfers::dispatch(state, original.org, id).await.is_err(),
        "local dispatch remains disabled"
    );
    // Explicit protocol-only observation exercises storage closure, not a chain.
    let proof = json!({"network":"solana_devnet","transaction_id":signed_id,"sender":original.control["address"],"recipient":original.input.recipient,"amount_raw":"0","asset":"USDC","decimals":6,"testnet":true,"execution_outcome":"failed","position":101,"block_hash":"isolated","finality":"single_provider_reported_finalized","network_fee":{"unit":"lamports","execution_raw":"10000","total_raw":"10000","complete":true,"sponsored":true,"fee_payer":approval.fee_payer},"independent_finality_certified":false,"evidence_sha256":"a".repeat(64),"ledger_credit_created":false});
    need(transfers::retain_protocol_finality(state, original.org, id, proof).await);
    let reservation:(String,String)=need(db::query_as("SELECT state,actual_lamports::text FROM native_company_fee_reservations WHERE transfer_id=$1").bind(id).fetch_one(&state.pool).await);
    assert_eq!(reservation, ("consumed".into(), "10000".into()));
    assert_eq!(
        need(
            db::query_scalar::<_, i64>(
                "SELECT count(*) FROM native_usage_events WHERE source_id=$1"
            )
            .bind(id)
            .fetch_one(&state.pool)
            .await
        ),
        0
    );
    assert_eq!(
        need(transfers::list(state, original.org, Some(id)).await)["transfers"][0]["transaction_id"],
        signed_id
    );
    // Finalized originals reconstruct from encrypted signatures without the key.
    need(std::fs::remove_file(&path));
    need(transfers::signed_plan(state, original.org, id).await);
    need(complete(state, original.org, id).await);
    need(std::fs::write(&path, &settings));
    let (race_index, race_id) = accepted[1];
    let race = &candidates[race_index];
    let mut next = race.input.clone();
    next.merchant_reference = "cancel-and-reprepare-original".into();
    let next_key = crypto::hash("cancel-and-reprepare-original");
    let next_sha = crypto::hash(&json!({"kind":"payout","intent":next}).to_string());
    assert!(
        matches!(
            transfers::admit(
                state,
                race.org,
                race.user,
                transfers::Admission {
                    k: &next_key,
                    request_sha: &next_sha,
                    input: &next,
                    kind: "payout",
                    plan: &race.plan,
                    wallet: &race.control,
                    balance: &race.balance,
                    company_quote: Some(&race.quote),
                }
            )
            .await,
            Err(Error(StatusCode::CONFLICT, _))
        ),
        "an unsettled Solana original is a known conflict, not an internal database failure"
    );
    let (cancelled, prepared) = need(
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            tokio::join!(
                transfers::cancel_unsigned(state, race.org, race_id),
                transfers::admit(
                    state,
                    race.org,
                    race.user,
                    transfers::Admission {
                        k: &next_key,
                        request_sha: &next_sha,
                        input: &next,
                        kind: "payout",
                        plan: &race.plan,
                        wallet: &race.control,
                        balance: &race.balance,
                        company_quote: Some(&race.quote),
                    }
                )
            )
        })
        .await,
    );
    need(cancelled);
    let extra_release = match prepared {
        Ok(id) => {
            need(transfers::cancel_unsigned(state, race.org, id).await);
            1
        }
        Err(Error(StatusCode::CONFLICT, _)) => 0,
        other => panic!("cancellation race must have a known original result: {other:?}"),
    };
    for (_, unsigned) in accepted.iter().skip(2) {
        let org = need(
            db::query_scalar::<_, Uuid>("SELECT organization_id FROM native_transfers WHERE id=$1")
                .bind(unsigned)
                .fetch_one(&state.pool)
                .await,
        );
        need(transfers::cancel_unsigned(state, org, *unsigned).await);
    }
    assert_eq!(need(db::query_scalar::<_,i64>("SELECT count(*) FROM native_company_fee_reservations WHERE fee_payer=$1 AND state='released'").bind(&approval.fee_payer).fetch_one(&state.pool).await),2+extra_release);
    need(std::fs::remove_file(&path));
    for sql in [
        "DELETE FROM native_company_fee_approvals",
        "DELETE FROM native_gas_policies",
        "DELETE FROM native_company_fee_reservations",
        "DELETE FROM native_company_fee_customer_proofs",
        "UPDATE native_company_fee_reservations SET maximum_lamports=maximum_lamports+1",
        "UPDATE native_company_fee_reservations SET state='reserved',closed_at=NULL,actual_lamports=NULL WHERE state='consumed'",
    ] {
        assert!(
            db::query(sql).execute(&state.pool).await.is_err(),
            "immutable sponsorship evidence"
        );
    }
    let _original_plan = plan;
    let report = need(read(state, original.org).await);
    for forbidden in [
        "seed_hex",
        "signature_cipher",
        "signature_sha256",
        "document_sha256",
        &signed_id,
    ] {
        assert!(!report.to_string().contains(forbidden));
    }
    report
}

#[test]
fn legacy_create_and_signature_bytes_keep_their_original_serialization() {
    let id = Uuid::new_v4();
    let body = json!({"wallet_id":id,"merchant_reference":"original","recipient":"public-address","amount_raw":"1","max_fee_raw":"1","source_token_account":null,"destination_token_account":null});
    let input: transfers::Create = need(serde_json::from_value(body.clone()));
    assert!(!input.fee_sponsorship_requested);
    assert_eq!(need(serde_json::to_value(input)), body);
    let signature = json!({"r":"00","s":"00","v":"00"});
    let decoded: transfers::Signature = need(serde_json::from_value(signature.clone()));
    assert_eq!(need(serde_json::to_value(decoded)), signature);
}
