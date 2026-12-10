//! Actual durable scheduling/storage with explicit synthetic, non-provider facts.
//! Real quorum cryptography is tested separately by the native provider suite.
use super::*;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("isolated attestation journal: {e:?}"))
}
async fn ready(state: &IdentityState, org: Uuid, parent: Uuid) {
    need(db::query("UPDATE native_cctp_attestation_polling SET next_poll_at=clock_timestamp() WHERE organization_id=$1 AND workflow_id=$2").bind(org).bind(parent).execute(&state.pool).await);
}
async fn get(state: &IdentityState, org: Uuid, parent: Uuid) -> Lease {
    need(need(claim(state, Some((org, parent)), 90).await).ok_or("test job missing"))
}
pub(in crate::native_financial) async fn assert_attestations(
    state: &IdentityState,
    org: Uuid,
    user: Uuid,
    parent: Uuid,
) {
    let (one, two) = tokio::join!(
        claim(state, Some((org, parent)), 1),
        claim(state, Some((org, parent)), 1)
    );
    let mut leases = vec![need(one), need(two)].into_iter().flatten();
    let expired = need(leases.next().ok_or("one claim"));
    assert!(leases.next().is_none());
    need(db::query("SELECT pg_sleep(greatest(0,extract(epoch FROM lease_until-clock_timestamp()))::double precision+0.05) FROM native_cctp_attestation_polling WHERE workflow_id=$1").bind(parent).execute(&state.pool).await);
    let current = get(state, org, parent).await;
    assert!(!need(finish(state, &expired, Observed::Pending).await));
    assert!(need(finish(state, &current, Observed::Unavailable).await));
    assert!(need(claim(state, Some((org, parent)), 90).await).is_none());
    let expired_count:i64=need(db::query_scalar("SELECT count(*) FROM native_cctp_attestation_attempts WHERE workflow_id=$1 AND phase='lease_expired'").bind(parent).fetch_one(&state.pool).await);
    assert_eq!(expired_count, 1);
    // Inject exhaustion into read-only scheduling; no execution or financial facts change.
    need(db::query("UPDATE native_cctp_attestation_polling SET round_attempts=119,next_poll_at=clock_timestamp() WHERE workflow_id=$1").bind(parent).execute(&state.pool).await);
    let last = get(state, org, parent).await;
    assert!(need(finish(state, &last, Observed::Pending).await));
    let status: String = need(
        db::query_scalar("SELECT state FROM native_cctp_attestation_polling WHERE workflow_id=$1")
            .bind(parent)
            .fetch_one(&state.pool)
            .await,
    );
    assert_eq!(status, "review");
    assert!(need(claim(state, Some((org, parent)), 90).await).is_none());
    let before = need(list(state, org, Some(parent)).await);
    assert_eq!(before["workflows"][0]["stage"], "attestation_review");
    need(retry(state, org, user, parent, json!({}), Uuid::new_v4()).await);
    assert!(
        retry(state, org, user, parent, json!({}), Uuid::new_v4())
            .await
            .is_err()
    );
    let lease = get(state, org, parent).await;
    let source = need(original(state, org, parent).await);
    let mut message = source.recovered.original().message().bytes().to_vec();
    message[12..44].copy_from_slice(&[44; 32]);
    message[144..148].copy_from_slice(&2000u32.to_be_bytes());
    message[312..344].fill(0);
    message[336..344].copy_from_slice(&10u64.to_be_bytes());
    let parsed = need(cctp::MessageBytes::parse(&message));
    need(parsed.bind_source(source.recovered.original().message()));
    let sha = azums_providers::digest(&message);
    let signature = vec![17; 65];
    let signature_sha = azums_providers::digest(&signature);
    let at = now();
    let emitted = source.recovered.original().document()["emitted_message_sha256"].clone();
    let document=json!({"network":"base_sepolia","message_sha256":sha,"emitted_message_sha256":emitted,"attestation_sha256":signature_sha,"destination_attesters":{"network":"base_sepolia","version":1,"threshold":1,"observed_at_epoch":at},"source_burn_verified":false,"destination_mint_verified":false,"financial_execution_authorized":false,"independent_finality_certified":false,"genuine_provider_acceptance":false}).to_string();
    let proof = Retained {
        source_id: source.source_id,
        source_sha: source.source_sha,
        message_hex: native::hex(&message),
        message_sha: sha,
        nonce: native::hex(&message[12..44]),
        net: "999990".into(),
        fee: "10".into(),
        attestation_hex: native::hex(&signature),
        attestation_sha: signature_sha,
        document,
        observed_at: at,
    };
    // These storage vectors cannot enter through the production API: its input
    // is a parent ID; only fixed-host polling yields VerifiedAttestation.
    let altered = Retained {
        message_hex: proof.message_hex.clone(),
        message_sha: proof.message_sha.clone(),
        nonce: proof.nonce.clone(),
        net: "999980".into(),
        fee: proof.fee.clone(),
        source_id: proof.source_id,
        source_sha: proof.source_sha.clone(),
        attestation_hex: proof.attestation_hex.clone(),
        attestation_sha: proof.attestation_sha.clone(),
        document: proof.document.clone(),
        observed_at: proof.observed_at,
    };
    assert!(
        finish(state, &lease, Observed::Verified(Box::new(altered)))
            .await
            .is_err()
    );
    let count: i64 = need(
        db::query_scalar(
            "SELECT count(*) FROM native_cctp_attestation_messages WHERE workflow_id=$1",
        )
        .bind(parent)
        .fetch_one(&state.pool)
        .await,
    );
    assert_eq!(count, 0);
    // Accepted completion is fenced by the same lease and cannot be replayed.
    assert!(need(
        finish(state, &lease, Observed::Verified(Box::new(proof))).await
    ));
    assert!(!need(finish(state, &lease, Observed::Pending).await));
    let notifications:i64=need(db::query_scalar("SELECT count(*) FROM native_financial_events WHERE organization_id=$1 AND source_id=$2 AND event_type='cross_chain.attestation_verified'").bind(org).bind(parent).fetch_one(&state.pool).await);
    assert_eq!(notifications, 1);

    let result = need(list(state, org, Some(parent)).await);
    assert_eq!(result["workflows"][0]["stage"], "awaiting_destination");
    assert_eq!(result["workflows"][0]["attestation_status"], "verified");
    assert_eq!(result["summary"]["completed_net_raw"], "0");
    let financial:bool=need(db::query_scalar("SELECT source_burned AND NOT completed AND NOT source_failed FROM native_cctp_reservations WHERE id=$1").bind(parent).fetch_one(&state.pool).await);
    assert!(financial);
    for table in [
        "native_cctp_attestation_messages",
        "native_cctp_attestations",
        "native_cctp_attestation_attempts",
    ] {
        assert!(
            db::query(&format!("DELETE FROM {table} WHERE workflow_id=$1"))
                .bind(parent)
                .execute(&state.pool)
                .await
                .is_err()
        );
    }
    assert!(
        db::query(
            "UPDATE native_cctp_attestation_polling SET state='pending' WHERE workflow_id=$1"
        )
        .bind(parent)
        .execute(&state.pool)
        .await
        .is_err()
    );
    assert!(need(claim(state, Some((org, parent)), 90).await).is_none());
    ready(state, org, parent).await;
    assert!(need(claim(state, Some((org, parent)), 90).await).is_none());
}
