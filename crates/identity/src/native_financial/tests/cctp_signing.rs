//! Disposable SQL and synthetic Ed25519 originals. Never customer/provider keys.
use super::*;
use azums_providers::native::{
    self,
    cctp::{BurnEventContext, SolanaCctpBurn},
};
use ring::{
    aead,
    signature::{Ed25519KeyPair, KeyPair},
};

#[track_caller]
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated CCTP signing recovery: {e:?}"))
}
struct Fixture {
    org: Uuid,
    user: Uuid,
    parent: Uuid,
    id: Uuid,
    plan: SolanaCctpBurn,
    customer: Ed25519KeyPair,
    destination_key: secp256k1::SecretKey,
}

#[test]
fn legacy_plan_and_signature_bytes_remain_unchanged_and_event_proof_is_not_a_fee_signature() {
    let old = r#"{"network":"base_sepolia","transfer":{"sender":"0x1111111111111111111111111111111111111111","recipient":"0x2222222222222222222222222222222222222222","amount_raw":"1000000","nonce":0,"gas_price_wei":"1","gas_limit":100000}}"#;
    let plan: transfers::Plan = need(serde_json::from_str(old));
    assert_eq!(need(serde_json::to_string(&plan)), old);
    let legacy = r#"{"r":"00","s":"00","v":"00"}"#;
    let signature: transfers::Signature = need(serde_json::from_str(legacy));
    assert_eq!(need(serde_json::to_string(&signature)), legacy);
    let mut injected = signature.clone();
    injected.event_account_signature = Some("00".repeat(64));
    assert!(plan.verified(&injected).is_err());
    let changed = old.replace("base_sepolia", "cctp_base_call");
    assert!(serde_json::from_str::<transfers::Plan>(&changed).is_err());
}
impl Fixture {
    async fn new(state: &IdentityState, seconds: i64) -> Self {
        let (org, user, enrollment, source, destination, parent, id) = (
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
        );
        let customer_seed: [u8; 32] = need(
            need(native::unhex(&crypto::hash(&format!("customer:{source}"))))
                .try_into()
                .map_err(|_| "test seed"),
        );
        let event_seed: [u8; 32] = need(
            need(native::unhex(&crypto::hash(&format!("event:{id}"))))
                .try_into()
                .map_err(|_| "test seed"),
        );
        let customer =
            need(Ed25519KeyPair::from_seed_unchecked(&customer_seed).map_err(|_| "test key"));
        let event = need(Ed25519KeyPair::from_seed_unchecked(&event_seed).map_err(|_| "test key"));
        let source_address = native::base58(customer.public_key().as_ref());
        let destination_seed: [u8; 32] = need(
            need(native::unhex(&crypto::hash(&format!(
                "base-customer:{destination}"
            ))))
            .try_into()
            .map_err(|_| "test Base seed"),
        );
        let destination_key = need(secp256k1::SecretKey::from_byte_array(destination_seed));
        let destination_public = secp256k1::PublicKey::from_secret_key(
            &secp256k1::Secp256k1::signing_only(),
            &destination_key,
        )
        .serialize_uncompressed();
        let destination_address = format!(
            "0x{}",
            native::hex(&native::keccak(&destination_public[1..])[12..])
        );
        need(
            db::query(
                "INSERT INTO organizations(id,name) VALUES($1,'Isolated CCTP signing recovery')",
            )
            .bind(org)
            .execute(&state.pool)
            .await,
        );
        need(db::query("INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES($1,$2,'QA','unusable-test-password',true,$3)").bind(user).bind(format!("cctp-signing-{user}@example.test")).bind(vec![1u8]).execute(&state.pool).await);
        need(
            db::query(
                "INSERT INTO iam_memberships(organization_id,user_id,role) VALUES($1,$2,'owner')",
            )
            .bind(org)
            .bind(user)
            .execute(&state.pool)
            .await,
        );
        need(db::query("INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,provider_suborganization,provider_wallet,provider_customer_root) VALUES($1,$2,$3,'staging','isolated-cctp-signing',$4,$4,'isolated','https://staging.getazums.com','connected',$5,$6,$7)").bind(enrollment).bind(org).bind(user).bind(crypto::hash(&parent.to_string())).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(Uuid::new_v4()).execute(&state.pool).await);
        for (wallet, network, address) in [
            (source, "solana_devnet", source_address.clone()),
            (destination, "base_sepolia", destination_address.clone()),
        ] {
            need(db::query("INSERT INTO native_wallet_accounts(id,organization_id,enrollment_id,environment,network,provider_account_id,address) VALUES($1,$2,$3,'staging',$4,$5,$6)").bind(wallet).bind(org).bind(enrollment).bind(network).bind(Uuid::new_v4()).bind(address).execute(&state.pool).await);
        }
        let p=need(policy::change(state,org,user,json!({"expected_revision":0,"enabled":true,"max_operation_raw":"1000000","max_daily_raw":"3000000","recipients":[destination_address],"wallet_ids":[source,destination],"testnet_unscreened_acknowledged":true,"base_fee_estimates_acknowledged":true,"valid_for_seconds":3600}),Uuid::new_v4()).await);
        let policy = need(uid(p["policy"]["id"].as_str().unwrap_or_default()));
        need(db::query("WITH t AS(SELECT clock_timestamp() AS stamp) INSERT INTO native_cctp_workflows(id,organization_id,environment,source_wallet_id,destination_wallet_id,source_network,destination_network,merchant_reference,amount_raw,max_protocol_fee_raw,source_fee_budget_raw,destination_fee_budget_raw,policy_id,created_by,idempotency_hash,request_sha256,created_at,source_authorization_expires_at) SELECT $1,$2,'staging',$3,$4,'solana_devnet','base_sepolia',$5,1000000,100,6000000,1000000000000,$6,$7,$8,$8,stamp,stamp+($9*interval '1 second') FROM t").bind(parent).bind(org).bind(source).bind(destination).bind(parent.to_string()).bind(policy).bind(user).bind(crypto::hash(&parent.to_string())).bind(seconds).execute(&state.pool).await);
        let plan = SolanaCctpBurn {
            owner: source_address,
            source_token_account: native::base58(&[115; 32]),
            message_event_account: native::base58(event.public_key().as_ref()),
            base_mint_recipient: destination_address.clone(),
            base_destination_caller: Some(destination_address),
            amount_raw: "1000000".into(),
            max_protocol_fee_raw: "100".into(),
            recent_blockhash: native::base58(&[116; 32]),
            last_valid_block_height: 500,
        };
        let message = need(plan.message());
        let document = need(serde_json::to_string(&transfers::Plan::CctpSolanaBurn(
            plan.clone(),
        )));
        let request=json!({"type":"ACTIVITY_TYPE_SIGN_RAW_PAYLOAD_V2","organizationId":Uuid::new_v4(),"parameters":{"signWith":plan.owner,"payload":native::hex(&message),"encoding":"PAYLOAD_ENCODING_HEXADECIMAL","hashFunction":"HASH_FUNCTION_NOT_APPLICABLE"}}).to_string();
        need(db::query("WITH t AS(SELECT clock_timestamp() AS stamp) INSERT INTO native_transfers(id,organization_id,wallet_id,environment,network,kind,merchant_reference,recipient,amount_raw,max_fee_raw,policy_id,plan_document,plan_sha256,unsigned_hex,customer_request,credential_id,asset_balance_raw,native_balance_raw,created_by,idempotency_hash,request_sha256,state,cctp_workflow_id,created_at,expires_at) SELECT $1,$2,$3,'staging','solana_devnet','cctp_burn',$4,$5,0,1000000,$6,$7,$8,$9,$10,'isolated-cctp-signing',2000000,100000000,$11,$12,$12,'awaiting_signature',$13,stamp,stamp+($14*interval '1 second') FROM t").bind(id).bind(org).bind(source).bind(id.to_string()).bind(&plan.base_mint_recipient).bind(policy).bind(document.clone()).bind(crypto::hash(&document)).bind(native::hex(&message)).bind(request).bind(user).bind(crypto::hash(&id.to_string())).bind(parent).bind(seconds).execute(&state.pool).await);
        let context = BurnEventContext {
            environment: "staging".into(),
            organization_id: org,
            workflow_id: parent,
            source_transfer_id: id,
            unsigned_sha256: azums_providers::digest(&message),
        };
        // Independently construct the provider's documented archive wire format
        // to verify the storage boundary, not to claim a genuine preflight.
        let mut body = event_seed.to_vec();
        body.extend(need(serde_json::to_vec(&plan)));
        let mut aad = b"AZUMS-CCTP-SOLANA-BURN-EVENT-V1\n".to_vec();
        aad.extend(need(serde_json::to_vec(&context)));
        let key = aead::LessSafeKey::new(need(
            aead::UnboundKey::new(&aead::AES_256_GCM, &state.config.identity_key)
                .map_err(|_| "test encryption"),
        ));
        let mut nonce = [0; 12];
        nonce.copy_from_slice(&Uuid::new_v4().as_bytes()[..12]);
        need(
            key.seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(aad),
                &mut body,
            )
            .map_err(|_| "test seal"),
        );
        let archive =
            json!({"version":1,"encrypted_hex":native::hex(&[nonce.to_vec(),body].concat())})
                .to_string();
        need(db::query("INSERT INTO native_cctp_event_archives(organization_id,workflow_id,source_transfer_id,unsigned_sha256,archive_document,archive_sha256) VALUES($1,$2,$3,$4,$5,$6)").bind(org).bind(parent).bind(id).bind(&context.unsigned_sha256).bind(&archive).bind(crypto::hash(&archive)).execute(&state.pool).await);
        Self {
            org,
            user,
            parent,
            id,
            plan,
            customer,
            destination_key,
        }
    }
    fn signature(&self) -> transfers::Signature {
        let signature = self.customer.sign(&need(self.plan.message()));
        transfers::Signature {
            r: native::hex(&signature.as_ref()[..32]),
            s: native::hex(&signature.as_ref()[32..]),
            v: "00".into(),
            fee_payer_signature: None,
            event_account_signature: None,
        }
    }
    async fn retain(&self, state: &IdentityState) -> Result<()> {
        let mut tx = state.pool.begin().await?;
        db::query("SELECT id FROM organizations WHERE id=$1 FOR UPDATE")
            .bind(self.org)
            .fetch_one(&mut *tx)
            .await?;
        super::super::cross_chain::retain_customer(
            &mut tx,
            state,
            self.org,
            self.id,
            &self.plan,
            &self.signature(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
pub(super) async fn assert_storage(state: &IdentityState) {
    let f = Fixture::new(state, 300).await;
    let accepted = need(transfers::accept_signature(state, f.org, f.id, f.signature()).await);
    assert_eq!(accepted["workflows"][0]["stage"], "source_signed");
    let (_, signed, _) = need(transfers::signed_plan(state, f.org, f.id).await);
    assert_eq!(
        signed.id(),
        native::base58(f.customer.sign(&need(f.plan.message())).as_ref())
    );
    assert_eq!(&signed.bytes()[129..], need(f.plan.message()));
    let (one, two) = tokio::join!(
        transfers::accept_signature(state, f.org, f.id, f.signature()),
        transfers::accept_signature(state, f.org, f.id, f.signature())
    );
    need(one);
    need(two);
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_cctp_customer_proofs WHERE organization_id=$1 AND transfer_id=$2").bind(f.org).bind(f.id).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    assert!(
        transfers::cancel_unsigned(state, f.org, f.id)
            .await
            .is_err()
    );
    for table in ["native_cctp_event_archives", "native_cctp_customer_proofs"] {
        // Static test-owned table names, never request text.
        assert!(
            db::query(&format!("DELETE FROM {table} WHERE organization_id=$1"))
                .bind(f.org)
                .execute(&state.pool)
                .await
                .is_err()
        );
    }
    assert!(
        transfers::accept_signature(state, Uuid::new_v4(), f.id, f.signature())
            .await
            .is_err()
    );
    let old = need(transfers::signed_plan(state, f.org, f.id).await).1;
    let mut forged = f.signature();
    forged.r = "00".repeat(32);
    assert!(
        transfers::accept_signature(state, f.org, f.id, forged)
            .await
            .is_err()
    );
    let mut supplied = f.signature();
    supplied.event_account_signature = Some("00".repeat(64));
    assert!(
        transfers::accept_signature(state, f.org, f.id, supplied)
            .await
            .is_err()
    );
    assert_eq!(
        old.bytes(),
        need(transfers::signed_plan(state, f.org, f.id).await)
            .1
            .bytes()
    );
    let delayed = Fixture::new(state, 8).await;
    need(delayed.retain(state).await);
    let proof_before:(Vec<u8>,String)=need(db::query_as("SELECT signature_cipher,customer_signature_sha256 FROM native_cctp_customer_proofs WHERE transfer_id=$1").bind(delayed.id).fetch_one(&state.pool).await);
    let mut unavailable = state.clone();
    let mut config = (*state.config).clone();
    config.identity_key = [221; 32];
    unavailable.config = std::sync::Arc::new(config);
    assert!(
        super::super::cross_chain::complete_event(&unavailable, delayed.org, delayed.id)
            .await
            .is_err()
    );
    let held: (String, i32, i32) = need(
        db::query_as(
            "SELECT state,signing_attempts,dispatch_attempts FROM native_transfers WHERE id=$1",
        )
        .bind(delayed.id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(held, ("signing_unknown".into(), 1, 0));
    need(db::query("SELECT pg_sleep(greatest(0,extract(epoch FROM expires_at-clock_timestamp()))::double precision+0.05) FROM native_transfers WHERE id=$1").bind(delayed.id).execute(&state.pool).await);
    need(super::super::cross_chain::complete_event(state, delayed.org, delayed.id).await);
    let proof_after:(Vec<u8>,String)=need(db::query_as("SELECT signature_cipher,customer_signature_sha256 FROM native_cctp_customer_proofs WHERE transfer_id=$1").bind(delayed.id).fetch_one(&state.pool).await);
    assert_eq!(proof_before, proof_after);
    assert!(
        transfers::signing_request(state, delayed.org, delayed.id)
            .await
            .is_err()
    );
    let expired = Fixture::new(state, 8).await;
    need(db::query("SELECT pg_sleep(greatest(0,extract(epoch FROM expires_at-clock_timestamp()))::double precision+0.05) FROM native_transfers WHERE id=$1").bind(expired.id).execute(&state.pool).await);
    assert!(
        transfers::accept_signature(state, expired.org, expired.id, expired.signature())
            .await
            .is_err()
    );
    assert!(!need(
        super::super::cross_chain::has_customer(state, expired.org, expired.id).await
    ));
    super::super::cross_chain::assert_source_atomicity(state, f.org, f.id, &f.plan).await;
    let admission = Fixture::new(state, 300).await;
    super::super::cross_chain::assert_admission(
        state,
        admission.org,
        admission.user,
        admission.parent,
        admission.id,
        &admission.plan,
    )
    .await;
    let dispatch = Fixture::new(state, 300).await;
    super::super::cross_chain::assert_source_dispatch(
        state,
        dispatch.org,
        dispatch.parent,
        dispatch.id,
        &dispatch.plan,
        dispatch.signature(),
    )
    .await;
    super::super::cross_chain::assert_attestations(state, f.org, f.user, f.parent).await;
    super::super::cross_chain::assert_mint_admission(
        state,
        f.org,
        f.user,
        f.parent,
        &f.destination_key,
    )
    .await;
    let _ = (f.user, f.parent);
}
