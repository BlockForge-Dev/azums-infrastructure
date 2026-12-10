//! Isolated native instruction vectors; no customer wallet or RPC interaction.
use super::*;
use crate::native::cctp::tests::need;
use ring::signature::{Ed25519KeyPair, KeyPair};
pub(super) fn fixture() -> (SolanaCctpBurn, Ed25519KeyPair, Ed25519KeyPair) {
    let customer = need(Ed25519KeyPair::from_seed_unchecked(&[71; 32]));
    let event = need(Ed25519KeyPair::from_seed_unchecked(&[72; 32]));
    let plan = SolanaCctpBurn {
        owner: base58(customer.public_key().as_ref()),
        source_token_account: base58(&[73; 32]),
        message_event_account: base58(event.public_key().as_ref()),
        base_mint_recipient: "0x1111111111111111111111111111111111111111".into(),
        base_destination_caller: Some("0x2222222222222222222222222222222222222222".into()),
        amount_raw: "1000001".into(),
        max_protocol_fee_raw: "100".into(),
        recent_blockhash: base58(&[74; 32]),
        last_valid_block_height: 500,
    };
    (plan, customer, event)
}
#[test]
fn native_burn_requires_customer_and_event_signatures_for_one_fixed_instruction() {
    let (plan, customer, event) = fixture();
    let (message, accounts) = need(plan.wire());
    assert_eq!(&message[..2], &[2, 0]);
    assert_eq!(accounts[0], plan.owner);
    assert_eq!(accounts[1], plan.message_event_account);
    let instruction = need(plan.instruction());
    assert_eq!(instruction.len(), 96);
    assert_eq!(
        &instruction[..8],
        &sha2::Sha256::digest(b"global:deposit_for_burn")[..8]
    );
    assert_eq!(&instruction[8..16], &1_000_001u64.to_le_bytes());
    assert_eq!(&instruction[16..20], &6u32.to_le_bytes());
    assert_eq!(&instruction[92..96], &2000u32.to_le_bytes());
    let customer_sig = customer.sign(&message);
    let event_sig = event.sign(&message);
    need(plan.verify_customer_signature(customer_sig.as_ref()));
    let tx = need(plan.verify_signatures(customer_sig.as_ref(), event_sig.as_ref()));
    assert_eq!(tx.bytes()[0], 2);
    assert_eq!(tx.id(), base58(customer_sig.as_ref()));
    assert_eq!(&tx.bytes()[129..], &message);
    assert!(tx.bytes().len() <= 1232);
    assert!(
        plan.verify_signatures(customer_sig.as_ref(), customer_sig.as_ref())
            .is_err()
    );
    assert!(
        plan.verify_signatures(event_sig.as_ref(), customer_sig.as_ref())
            .is_err()
    );
    let description = need(plan.document());
    assert_eq!(description["event_account_bytes"], 428);
    assert_eq!(description["event_rent_budget_required"], true);
    assert_eq!(description["financial_execution_authorized"], false);
    assert_eq!(description["source_burn_verified"], false);
    for change in 0..5 {
        let mut changed = plan.clone();
        match change {
            0 => changed.amount_raw = "1000002".into(),
            1 => changed.base_mint_recipient = "0x3333333333333333333333333333333333333333".into(),
            2 => changed.max_protocol_fee_raw = "99".into(),
            3 => changed.recent_blockhash = base58(&[75; 32]),
            _ => changed.base_destination_caller = None,
        };
        assert!(
            changed
                .verify_signatures(customer_sig.as_ref(), event_sig.as_ref())
                .is_err()
        );
    }
}
#[test]
fn burn_rejects_collisions_bad_amounts_excess_fees_and_pda_signers() {
    let (plan, _, _) = fixture();
    for raw in ["0", "0001", "100000001", "18446744073709551616"] {
        let mut p = plan.clone();
        p.amount_raw = raw.into();
        assert!(p.message().is_err());
    }
    let mut p = plan.clone();
    p.max_protocol_fee_raw = p.amount_raw.clone();
    assert!(p.message().is_err());
    let mut p = plan.clone();
    p.source_token_account = p.owner.clone();
    assert!(p.message().is_err());
    let mut p = plan.clone();
    p.message_event_account = p.owner.clone();
    assert!(p.message().is_err());
    let mut p = plan.clone();
    p.source_token_account = crate::balances::SOL_USDC.into();
    assert!(p.message().is_err());
    let mut p = plan.clone();
    p.owner = need(super::super::solana_state::state_address());
    assert!(p.message().is_err());
    let mut p = plan;
    p.last_valid_block_height = 0;
    assert!(p.message().is_err());
}
