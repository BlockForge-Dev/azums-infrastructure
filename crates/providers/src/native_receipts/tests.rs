use super::*;
use serde_json::json;
fn need<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    r.unwrap_or_else(|e| panic!("receipt test: {e:?}"))
}
fn document(issuer: &Issuer) -> Document {
    let record = json!({"amount_raw":"9007199254740993000001","provider_reported":true});
    Document {
        protocol: "azums.native-outcome.v1".into(),
        receipt_id: Uuid::new_v4(),
        organization_id: Uuid::new_v4(),
        environment: "staging".into(),
        source_kind: "checkout".into(),
        source_id: Uuid::new_v4(),
        issued_at_epoch: 100,
        issuer_key_id: issuer.key_id(),
        source_sha256: digest(
            json!({"record":record,"assertions":[]})
                .to_string()
                .as_bytes(),
        ),
        facts: Facts {
            network: "base_sepolia".into(),
            asset: "USDC".into(),
            token_identifier: balances::BASE_USDC.into(),
            decimals: 6,
            status: Status::ObservedComplete,
            expected_raw: Some("9007199254740993000001".into()),
            observed_raw: Some("9007199254740993000001".into()),
            provider_evidence_sha256: vec!["a".repeat(64)],
        },
        source_record: record,
        business_assertions: vec![],
        as_of_snapshot: true,
        independent_finality_certified: false,
        customer_ledger_credit_verified: false,
        business_fulfillment_verified: false,
        financial_credit_created: false,
    }
}
fn cross_chain_document(issuer: &Issuer) -> Document {
    let mut doc = document(issuer);
    doc.source_kind = "cross_chain".into();
    let s = json!({"source_burn_verified":true,"destination_mint_verified":false,"source_network":"base_sepolia","destination_network":"solana_devnet","source_transaction_id":"isolated-source"});
    let d = json!({"destination_network":"solana_devnet","destination_mint_verified":true,"source_burn_verified":false,"net_amount_raw":"999990","destination_transaction_id":"isolated-destination"});
    doc.facts = Facts {
        network: "solana_devnet".into(),
        asset: "USDC".into(),
        token_identifier: balances::SOL_USDC.into(),
        decimals: 6,
        status: Status::ObservedComplete,
        expected_raw: Some("999900".into()),
        observed_raw: Some("999990".into()),
        provider_evidence_sha256: vec![
            digest(s.to_string().as_bytes()),
            digest(d.to_string().as_bytes()),
        ],
    };
    doc.source_record = json!({"id":doc.source_id,"source_network":"base_sepolia","destination_network":"solana_devnet","amount_raw":"1000000","minimum_net_raw":"999900","max_protocol_fee_raw":"100","net_amount_raw":"999990","protocol_fee_raw":"10","state":"completed","source_recovery_status":"ready","source_transaction_id":"isolated-source","destination_transaction_id":"isolated-destination","source_observation":s,"destination_observation":d,"completion":{"native_workflow_settlement_observed":true,"amount_raw":"1000000","net_amount_raw":"999990","protocol_fee_raw":"10","source_burn":s,"destination_mint":d}});
    rehash(&mut doc);
    doc
}
fn rehash(doc: &mut Document) {
    doc.source_sha256 = digest(
        json!({"record":doc.source_record,"assertions":doc.business_assertions})
            .to_string()
            .as_bytes(),
    );
}
#[test]
fn cross_chain_receipt_describes_one_conserved_net_destination_payment() {
    let issuer = need(Issuer::from_seed("staging", &[7; 32]));
    let doc = cross_chain_document(&issuer);
    let signed = need(issuer.issue(doc.clone()));
    need(signed.verify(
        doc.organization_id,
        "staging",
        doc.source_id,
        "cross_chain",
        &issuer.public_key(),
    ));
    assert_eq!(
        signed.document.facts.expected_raw.as_deref(),
        Some("999900")
    );
    assert_eq!(
        signed.document.facts.observed_raw.as_deref(),
        Some("999990")
    );
    let mut gross = doc;
    gross.facts.expected_raw = Some("1000000".into());
    assert!(
        issuer.issue(gross).is_err(),
        "a valid protocol fee is not a partial gross payment"
    );
}
#[test]
fn cross_chain_burn_only_mismatched_route_fee_and_untrusted_recovery_are_not_completion() {
    let issuer = need(Issuer::from_seed("staging", &[7; 32]));
    for n in 0..13 {
        let mut doc = cross_chain_document(&issuer);
        match n {
            0 => doc.source_record["state"] = json!("awaiting_destination"),
            1 => doc.source_record["destination_observation"] = Value::Null,
            2 => doc.source_record["source_recovery_status"] = json!("review"),
            3 => doc.source_record["net_amount_raw"] = json!("999989"),
            4 => doc.source_record["protocol_fee_raw"] = json!("101"),
            5 => doc.source_record["minimum_net_raw"] = json!("999901"),
            6 => doc.source_record["id"] = json!(Uuid::new_v4()),
            7 => doc.source_record["source_network"] = json!("solana_devnet"),
            8 => {
                doc.source_record["completion"]["native_workflow_settlement_observed"] =
                    json!(false)
            }
            9 => doc.facts.provider_evidence_sha256.swap(0, 1),
            10 => doc.facts.status = Status::ObservedPartial,
            11 => doc.source_record["destination_transaction_id"] = json!("other"),
            _ => doc.source_record["destination_observation"]["net_amount_raw"] = json!("1000000"),
        }
        rehash(&mut doc);
        assert!(issuer.issue(doc).is_err(), "semantic mismatch {n}");
    }
    let mut pending = cross_chain_document(&issuer);
    pending.facts.status = Status::Pending;
    pending.facts.observed_raw = None;
    pending.source_record["state"] = json!("awaiting_destination");
    pending.source_record["completion"] = Value::Null;
    rehash(&mut pending);
    assert!(issuer.issue(pending).is_ok());
}
#[test]
fn native_receipt_is_domain_tenant_source_and_externally_trusted_key_bound() {
    let issuer = need(Issuer::from_seed("staging", &[7; 32]));
    let doc = document(&issuer);
    let signed = need(issuer.issue(doc.clone()));
    need(signed.verify(
        doc.organization_id,
        "staging",
        doc.source_id,
        "checkout",
        &issuer.public_key(),
    ));
    assert!(
        signed
            .verify(
                Uuid::new_v4(),
                "staging",
                doc.source_id,
                "checkout",
                &issuer.public_key()
            )
            .is_err()
    );
    assert!(
        signed
            .verify(
                doc.organization_id,
                "production",
                doc.source_id,
                "checkout",
                &issuer.public_key()
            )
            .is_err()
    );
    assert!(
        signed
            .verify(
                doc.organization_id,
                "staging",
                Uuid::new_v4(),
                "checkout",
                &issuer.public_key()
            )
            .is_err()
    );
    let other = need(Issuer::from_seed("staging", &[8; 32]));
    assert!(
        signed
            .verify(
                doc.organization_id,
                "staging",
                doc.source_id,
                "checkout",
                &other.public_key()
            )
            .is_err()
    );
    let mut changed = signed.clone();
    changed.document.facts.observed_raw = Some("1".into());
    assert!(
        changed
            .verify(
                doc.organization_id,
                "staging",
                doc.source_id,
                "checkout",
                &issuer.public_key()
            )
            .is_err()
    );
    let mut changed = signed.clone();
    changed.document.source_record["provider_reported"] = json!(false);
    assert!(
        changed
            .verify(
                doc.organization_id,
                "staging",
                doc.source_id,
                "checkout",
                &issuer.public_key()
            )
            .is_err()
    );
    let mut changed = signed;
    changed.signature = "00".repeat(64);
    assert!(
        changed
            .verify(
                doc.organization_id,
                "staging",
                doc.source_id,
                "checkout",
                &issuer.public_key()
            )
            .is_err()
    );
    assert!(Issuer::from_seed("production", &[7; 32]).is_err());
}
#[test]
fn signing_never_promotes_unsettled_or_business_claims() {
    let issuer = need(Issuer::from_seed("staging", &[7; 32]));
    let mut doc = document(&issuer);
    doc.independent_finality_certified = true;
    assert!(issuer.issue(doc).is_err());
    let mut doc = document(&issuer);
    doc.facts.status = Status::FailedFinalized;
    assert!(issuer.issue(doc.clone()).is_err());
    doc.facts.observed_raw = Some("0".into());
    let signed = need(issuer.issue(doc));
    assert_eq!(signed.document.facts.status, Status::FailedFinalized);
    let mut doc = document(&issuer);
    doc.facts.status = Status::Uncertain;
    assert!(issuer.issue(doc.clone()).is_err());
    doc.facts.observed_raw = None;
    need(issuer.issue(doc));
    let mut doc = document(&issuer);
    doc.facts.status = Status::ObservedPartial;
    assert!(issuer.issue(doc.clone()).is_err());
    doc.facts.observed_raw = Some("1".into());
    need(issuer.issue(doc));
    let mut doc = document(&issuer);
    doc.facts.status = Status::ObservedDeposit;
    assert!(issuer.issue(doc.clone()).is_err());
    doc.facts.expected_raw = None;
    need(issuer.issue(doc));
    let mut doc = document(&issuer);
    doc.facts.observed_raw = Some("01".into());
    assert!(issuer.issue(doc).is_err());
}
