//! Storage atomicity with a synthetic authenticated as-of source. This does not
//! exercise Alchemy, attest a real source burn or authorize a provider request.
use super::*;
use azums_providers::native;

pub(in crate::native_financial) async fn assert_mint_atomicity(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
) {
    let row = need(row(state, org, id).await);
    let parent: Uuid = need(row.try_get("cctp_workflow_id"));
    let (source_id, source_doc): (Uuid,String) = need(db::query_as("SELECT source_transfer_id,source_document FROM native_cctp_source_archives WHERE organization_id=$1 AND workflow_id=$2").bind(org).bind(parent).fetch_one(&state.pool).await);
    let facts = json!({"destination_network":"base_sepolia","destination_transaction_id":need(row.try_get::<String,_>("transaction_id")),"net_amount_raw":"999990","destination_mint_verified":true,"source_burn_verified":false,"ledger_credit_created":false,"billing_operation_created":false,"independent_finality_certified":false,"evidence":{"block_number":201,"block_hash":format!("0x{}","44".repeat(32)),"execution_fee_wei_raw":"500000","isolated_journal_projection":true,"genuine_provider_acceptance":false}});
    let completion = json!({"asset":"USDC","decimals":6,"source_burn":need(decode(&source_doc)),"destination_mint":facts,"amount_raw":"1000000","net_amount_raw":"999990","protocol_fee_raw":"10","native_workflow_settlement_observed":true,"completed_parent_operations":1,"independent_finality_certified":false,"ledger_credit_created":false,"billing_operation_created":false});
    // Fail conservation after common finality/outbox insertion. The whole journal
    // transaction must roll back, leaving the original uncertain and unbilled.
    let mut invalid = completion.clone();
    invalid["net_amount_raw"] = json!("1000000");
    assert!(
        retain_mint(state, org, id, &row, source_id, facts.clone(), invalid)
            .await
            .is_err()
    );
    let unchanged: String = need(
        db::query_scalar("SELECT state FROM native_transfers WHERE id=$1")
            .bind(id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(unchanged, "unknown_outcome");
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_id=$2 AND event_type IN ('cross_chain.completed_testnet','cross_chain.leg_finalized')").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(count, 1); // original source only
    let (one, two) = tokio::join!(
        retain_mint(
            state,
            org,
            id,
            &row,
            source_id,
            facts.clone(),
            completion.clone()
        ),
        retain_mint(
            state,
            org,
            id,
            &row,
            source_id,
            facts.clone(),
            completion.clone()
        )
    );
    need(one);
    need(two);
    for _ in 0..3 {
        need(
            retain_mint(
                state,
                org,
                id,
                &row,
                source_id,
                facts.clone(),
                completion.clone(),
            )
            .await,
        );
    }
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_id=$2 AND event_type='cross_chain.completed_testnet'").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_completed_operations WHERE organization_id=$1 AND kind='cross_chain' AND source_id=$2").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    let internal:i64=need(db::query_scalar("SELECT count(*) FROM native_usage_events u JOIN native_transfers t ON t.organization_id=u.organization_id AND t.id=u.source_id WHERE u.organization_id=$1 AND t.cctp_workflow_id=$2 AND u.source_kind='transfer'").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(internal, 0);
    let final_parent = need(list(state, org, Some(parent)).await);
    assert_eq!(final_parent["workflows"][0]["stage"], "completed");
    assert_eq!(final_parent["workflows"][0]["net_amount_raw"], "999990");
    assert_eq!(final_parent["workflows"][0]["protocol_fee_raw"], "10");
    // ETH fees remain reserved until full OP-stack fees are independently known.
    assert_eq!(
        final_parent["workflows"][0]["destination_fee_held_raw"],
        "1000000000000"
    );
}
#[track_caller]
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated original source acceptance: {e:?}"))
}

pub(in crate::native_financial) async fn assert_source_atomicity(
    state: &IdentityState,
    org: Uuid,
    id: Uuid,
    plan: &cctp::SolanaCctpBurn,
) {
    let row = need(row(state, org, id).await);
    let parent: Uuid = need(row.try_get("cctp_workflow_id"));
    let mut message = vec![0u8; 376];
    message[..4].copy_from_slice(&1u32.to_be_bytes());
    message[4..8].copy_from_slice(&5u32.to_be_bytes());
    message[8..12].copy_from_slice(&6u32.to_be_bytes());
    message[44..76].copy_from_slice(&need(native::solana_public(cctp::SOL_MESSENGER)));
    message[88..108].copy_from_slice(&need(native::evm_address(cctp::BASE_MESSENGER)));
    message[120..140].copy_from_slice(&need(native::evm_address(
        plan.base_destination_caller.as_deref().unwrap_or_default(),
    )));
    message[140..144].copy_from_slice(&2000u32.to_be_bytes());
    message[148..152].copy_from_slice(&1u32.to_be_bytes());
    message[152..184].copy_from_slice(&need(native::solana_public(
        azums_providers::balances::SOL_USDC,
    )));
    message[196..216].copy_from_slice(&need(native::evm_address(&plan.base_mint_recipient)));
    message[240..248].copy_from_slice(&need(plan.amount_raw.parse::<u64>()).to_be_bytes());
    message[248..280].copy_from_slice(&need(native::solana_public(&plan.owner)));
    message[304..312]
        .copy_from_slice(&need(plan.max_protocol_fee_raw.parse::<u64>()).to_be_bytes());
    let txid: String = need(row.try_get("transaction_id"));
    let evidence = json!({"network":"solana_devnet","slot":200,"execution_fee_lamports_raw":"10000","event_rent_lamports_raw":"3000000","isolated_archive_vector":true,"genuine_provider_acceptance":false});
    let doc = json!({"source_network":"solana_devnet","destination_network":"base_sepolia","source_transaction_id":txid,"emitted_message_sha256":azums_providers::digest(&message),"source_burn_verified":true,"destination_mint_verified":false,"completed_financial_operation":false,"independent_finality_certified":false,"evidence":evidence});
    let context = SourceArchiveContext {
        environment: "staging".into(),
        organization_id: org,
        workflow_id: parent,
        source_transfer_id: id,
        source_network: Network::SolanaDevnet,
        source_transaction_id: txid,
    };
    let body = json!({"message_hex":native::hex(&message),"transaction_id":context.source_transaction_id,"evidence":evidence,"source_document_sha256":crypto::hash(&doc.to_string())});
    let mut aad = b"AZUMS-NATIVE-CCTP-SOURCE-ARCHIVE-V1\n".to_vec();
    aad.extend(need(serde_json::to_vec(&context)));
    let encrypted = need(crypto::seal(
        &state.config.identity_key,
        need(std::str::from_utf8(&aad)),
        body.to_string().as_bytes(),
    ));
    let archive: cctp::SourceArchive = need(serde_json::from_value(
        json!({"version":1,"encrypted_hex":native::hex(&encrypted)}),
    ));
    let recovered = need(archive.open(&state.config.identity_key, &context));
    // Fail the archive insert after common finality and its outbox enqueue.
    let fail = format!(
        "CREATE FUNCTION qa_cctp_archive_failure() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.workflow_id='{parent}'::uuid THEN RAISE EXCEPTION 'isolated archive failure';END IF;RETURN NEW;END;$$;CREATE TRIGGER qa_cctp_archive_failure BEFORE INSERT ON native_cctp_source_archives FOR EACH ROW EXECUTE FUNCTION qa_cctp_archive_failure()"
    );
    let (function, trigger) = need(fail.split_once("CREATE TRIGGER").ok_or("test DDL"));
    need(db::query(function).execute(&state.pool).await);
    need(
        db::query(&format!("CREATE TRIGGER{trigger}"))
            .execute(&state.pool)
            .await,
    );
    assert!(
        accept_source(state, org, id, &row, recovered.original())
            .await
            .is_err()
    );
    let status: String = need(
        db::query_scalar("SELECT state FROM native_transfers WHERE id=$1")
            .bind(id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(status, "signed");
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_kind='cross_chain' AND source_id=$2").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(count, 0);
    let count: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM native_cctp_source_archives WHERE source_transfer_id=$1",
        )
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(count, 0);
    need(
        db::query("DROP TRIGGER qa_cctp_archive_failure ON native_cctp_source_archives")
            .execute(&state.pool)
            .await,
    );
    need(
        db::query("DROP FUNCTION qa_cctp_archive_failure()")
            .execute(&state.pool)
            .await,
    );
    need(accept_source(state, org, id, &row, recovered.original()).await);
    let status: String = need(
        db::query_scalar("SELECT state FROM native_transfers WHERE id=$1")
            .bind(id)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(status, "finalized");
    let (one, two) = tokio::join!(
        accept_source(state, org, id, &row, recovered.original()),
        accept_source(state, org, id, &row, recovered.original())
    );
    need(one);
    need(two);
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_kind='cross_chain' AND source_id=$2 AND event_type='cross_chain.leg_finalized'").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(count, 1);
    let count: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM native_cctp_source_archives WHERE source_transfer_id=$1",
        )
        .bind(id)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(count, 1);
    let count:i64=need(db::query_scalar("SELECT count(*) FROM native_usage_events WHERE organization_id=$1 AND source_kind='transfer' AND source_id=$2").bind(org).bind(id).fetch_one(&state.pool).await);
    assert_eq!(count, 0);
    let archived = need(cross_chain::list(state, org, Some(parent)).await);
    assert_eq!(archived["workflows"][0]["stage"], "awaiting_attestation");
    assert_eq!(archived["workflows"][0]["source_recovery_status"], "ready");
    assert!(transfers::list(state, org, Some(id)).await.is_err());
}
