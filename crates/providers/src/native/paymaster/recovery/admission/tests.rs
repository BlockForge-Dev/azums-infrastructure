use super::*;
fn need<T>(value: Result<T>) -> T {
    value.unwrap_or_else(|e| panic!("isolated admission archive: {e}"))
}
fn context(q: &SponsoredOperationQuote) -> OperationArchiveContext {
    OperationArchiveContext {
        environment: "staging".into(),
        organization_id: Uuid::new_v4(),
        transfer_id: Uuid::new_v4(),
        user_operation_hash: format!("0x{}", hex(&need(q.original_operation().hash()))),
    }
}
#[test]
fn late_known_customer_signature_is_recovered_without_refreshing_expired_quote_or_owner_authority()
{
    let (code, policy, owned, quote) = quote::tests::prepared_fixture();
    let c = context(&quote);
    let archive = need(quote.capture_admission(&[7; 32], &c, &code, &policy, &owned, 1101));
    assert!(quote.validate(&code, &policy, &owned, 2001).is_err());
    let (r, s, v) = super::super::super::tests::sign(quote.original_operation());
    let original = need(archive.accept_original_signature(&[7; 32], &c, &r, &s, v));
    assert_eq!(original.hash(), c.user_operation_hash);
    let document = need(original.document());
    assert_eq!(document["captured_at_epoch"], 1101);
    assert_eq!(document["fresh_owner_state"], false);
    assert_eq!(document["financial_authorization_granted"], false);
    assert_eq!(document["submission_authorized"], false);
    let retained = need(original.archive(&[7; 32], &c));
    assert_eq!(need(retained.open(&[7; 32], &c)).hash(), original.hash());
    assert!(
        quote
            .capture_admission(&[7; 32], &c, &code, &policy, &owned, 2001)
            .is_err()
    );
}
#[test]
fn admission_recovery_rejects_wrong_signature_context_key_tamper_and_signed_archive_substitution() {
    let (code, policy, owned, quote) = quote::tests::prepared_fixture();
    let c = context(&quote);
    let mut archive = need(quote.capture_admission(&[7; 32], &c, &code, &policy, &owned, 1101));
    let (r, s, v) = super::super::super::tests::sign(quote.original_operation());
    assert!(
        archive
            .accept_original_signature(&[8; 32], &c, &r, &s, v)
            .is_err()
    );
    for changed in [
        OperationArchiveContext {
            organization_id: Uuid::new_v4(),
            ..c.clone()
        },
        OperationArchiveContext {
            transfer_id: Uuid::new_v4(),
            ..c.clone()
        },
        OperationArchiveContext {
            user_operation_hash: format!("0x{}", "11".repeat(32)),
            ..c.clone()
        },
    ] {
        assert!(
            archive
                .accept_original_signature(&[7; 32], &changed, &r, &s, v)
                .is_err()
        );
    }
    assert!(
        archive
            .accept_original_signature(&[7; 32], &c, &"00".repeat(32), &s, v)
            .is_err()
    );
    let substituted: OperationArchive = need(
        serde_json::from_value(need(
            serde_json::to_value(&archive).map_err(|_| "archive encoding"),
        ))
        .map_err(|_| "archive decoding"),
    );
    assert!(substituted.open(&[7; 32], &c).is_err());
    let prefix = if archive.encrypted_hex.starts_with('0') {
        "1"
    } else {
        "0"
    };
    archive.encrypted_hex.replace_range(..1, prefix);
    assert!(
        archive
            .accept_original_signature(&[7; 32], &c, &r, &s, v)
            .is_err()
    );
}
