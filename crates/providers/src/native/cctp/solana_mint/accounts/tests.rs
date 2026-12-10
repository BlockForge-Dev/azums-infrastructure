//! Synthetic native state/transaction vectors. Never a provider acceptance.
use super::*;
use crate::native::cctp::tests::{need, setup, signed};
use ring::signature::{Ed25519KeyPair, KeyPair};
pub(in crate::native::cctp::solana_mint) struct Fixture {
    pub plan: SolanaCctpMint,
    pub key: Ed25519KeyPair,
    pub source: SourceBurn,
    pub response: Value,
    pub hash: Value,
    pub verified: VerifiedAttestation,
    pub owner: String,
    pub fee_owner: String,
}
impl Fixture {
    fn parse(&self, response: &Value) -> Result<SolanaCctpMint> {
        snapshot(
            response,
            Preparation {
                verified: &self.verified,
                owner: &self.owner,
                fee_owner: &self.fee_owner,
                hash: &self.hash,
                minimum: 100,
                observed_at: 1000,
            },
        )
    }
}
fn encoded(owner: &str, executable: bool, raw: &[u8]) -> Value {
    json!({"owner":owner,"executable":executable,"lamports":100000000,"data":[BASE64.encode(raw),"base64"]})
}
fn token_bytes(owner: &str, amount: u64) -> Vec<u8> {
    let mut raw = vec![0; 165];
    raw[..32].copy_from_slice(&need(solana_public(crate::balances::SOL_USDC)));
    raw[32..64].copy_from_slice(&need(solana_public(owner)));
    raw[64..72].copy_from_slice(&amount.to_le_bytes());
    raw[108] = 1;
    raw
}
fn state(size: usize, name: &str) -> Vec<u8> {
    let mut raw = vec![0; size];
    raw[..8].copy_from_slice(&discriminator(&format!("account:{name}")));
    raw
}
pub(in crate::native::cctp::solana_mint) fn fixture() -> Fixture {
    let key = need(Ed25519KeyPair::from_seed_unchecked(&[94; 32]));
    let owner = base58(key.public_key().as_ref());
    let fee_owner = base58(&[95; 32]);
    let mut emitted = vec![0; 376];
    emitted[..4].copy_from_slice(&1u32.to_be_bytes());
    emitted[4..8].copy_from_slice(&6u32.to_be_bytes());
    emitted[8..12].copy_from_slice(&5u32.to_be_bytes());
    emitted[44..76].copy_from_slice(&need(base::address_word(BASE_MESSENGER)));
    emitted[76..108].copy_from_slice(&need(solana_public(SOL_MESSENGER)));
    emitted[108..140].copy_from_slice(&need(solana_public(&owner)));
    emitted[140..144].copy_from_slice(&2000u32.to_be_bytes());
    emitted[148..152].copy_from_slice(&1u32.to_be_bytes());
    emitted[152..184].copy_from_slice(&need(base::address_word(crate::balances::BASE_USDC)));
    emitted[184..216].copy_from_slice(&[93; 32]);
    emitted[240..248].copy_from_slice(&1_000_001u64.to_be_bytes());
    emitted[260..280].fill(92);
    emitted[304..312].copy_from_slice(&100u64.to_be_bytes());
    let source = SourceBurn {
        message: need(MessageBytes::parse(&emitted)),
        transaction_id: format!("0x{}", "91".repeat(32)),
        evidence: json!({"isolated":true}),
    };
    let mut attested = emitted;
    attested[12..44].fill(92);
    attested[144..148].copy_from_slice(&2000u32.to_be_bytes());
    attested[336..344].copy_from_slice(&9u64.to_be_bytes());
    let bound = need(need(MessageBytes::parse(&attested)).bind_source(source.message()));
    let (mut attesters, keys) = setup();
    attesters.network = Network::SolanaDevnet;
    let signatures = [signed(&attested, &keys[0]), signed(&attested, &keys[1])].concat();
    let verified = need(attesters.verify(&bound, &signatures, 1010));
    let a = need(Addresses::derive(&verified.message, &fee_owner));
    let mint = need(solana_public(crate::balances::SOL_USDC));
    let data_address = need(pda(LOADER, &[&need(solana_public(SOL_MESSENGER))]));
    let program = [
        2u32.to_le_bytes().to_vec(),
        need(solana_public(&data_address)),
    ]
    .concat();
    let data = [
        3u32.to_le_bytes().to_vec(),
        99u64.to_le_bytes().to_vec(),
        vec![1],
        vec![90; 32],
        b"\x7fELFisolated-destination".to_vec(),
    ]
    .concat();
    let mut messenger = state(177, "TokenMessenger");
    messenger[8..40].fill(89);
    messenger[40..72].fill(90);
    messenger[104..108].copy_from_slice(&1u32.to_le_bytes());
    messenger[108] = need(bump(SOL_MESSENGER, &[b"sender_authority"]));
    messenger[109..141].copy_from_slice(&need(solana_public(&fee_owner)));
    messenger[141..173].fill(91);
    let mut remote = state(44, "RemoteTokenMessenger");
    remote[8..12].copy_from_slice(&6u32.to_le_bytes());
    remote[12..44].copy_from_slice(&need(base::address_word(BASE_MESSENGER)));
    let mut minter = state(74, "TokenMinter");
    minter[8..40].fill(92);
    minter[40..72].fill(93);
    minter[73] = need(bump(SOL_MESSENGER, &[b"token_minter"]));
    let mut local = state(130, "LocalToken");
    local[8..40].copy_from_slice(&need(solana_public(&a.custody)));
    local[40..72].copy_from_slice(&mint);
    local[128] = need(bump(SOL_MESSENGER, &[b"local_token", &mint]));
    local[129] = need(bump(SOL_MESSENGER, &[b"custody", &mint]));
    let remote_token = need(base::address_word(crate::balances::BASE_USDC));
    let mut pair = state(77, "TokenPair");
    pair[8..12].copy_from_slice(&6u32.to_le_bytes());
    pair[12..44].copy_from_slice(&remote_token);
    pair[44..76].copy_from_slice(&need(solana_public(&a.local)));
    pair[76] = need(bump(SOL_MESSENGER, &[b"token_pair", b"6", &remote_token]));
    let mut mint_account = vec![0; 82];
    mint_account[44] = 6;
    mint_account[45] = 1;
    let response = json!({"context":{"slot":101},"value":[encoded(LOADER,true,&program),encoded(LOADER,false,&data),encoded(SOL_MESSENGER,false,&messenger),encoded(SOL_MESSENGER,false,&remote),encoded(SOL_MESSENGER,false,&minter),encoded(SOL_MESSENGER,false,&local),encoded(SOL_MESSENGER,false,&pair),encoded(azums_solana::TOKEN_PROGRAM,false,&token_bytes(&fee_owner,2)),encoded(azums_solana::TOKEN_PROGRAM,false,&token_bytes(&owner,5)),encoded(azums_solana::TOKEN_PROGRAM,false,&token_bytes(&a.minter,10_000_000)),null,encoded(azums_solana::TOKEN_PROGRAM,false,&mint_account),encoded("11111111111111111111111111111111",false,&[])]});
    let hash = json!({"context":{"slot":100},"value":{"blockhash":base58(&[96;32]),"lastValidBlockHeight":500}});
    let plan = need(snapshot(
        &response,
        Preparation {
            verified: &verified,
            owner: &owner,
            fee_owner: &fee_owner,
            hash: &hash,
            minimum: 100,
            observed_at: 1000,
        },
    ));
    Fixture {
        plan,
        key,
        source,
        response,
        hash,
        verified,
        owner,
        fee_owner,
    }
}
#[test]
fn canonical_destination_snapshot_produces_one_customer_signed_receive_message() {
    let fixture = fixture();
    let (message, keys) = need(fixture.plan.wire());
    assert_eq!(&message[..2], &[1, 0]);
    assert_eq!(keys.len(), 18);
    assert_eq!(
        message.len() + 65,
        1224,
        "two attesters must fit the exact legacy packet"
    );
    let signature = fixture.key.sign(&message);
    let signed = need(fixture.plan.verify_signature(signature.as_ref()));
    assert_eq!(signed.id(), base58(signature.as_ref()));
    assert_eq!(&signed.bytes()[65..], message);
    assert_eq!(
        need(fixture.plan.document())["destination_effect"],
        "circle_custody_transfer"
    );
    assert_eq!(
        need(fixture.plan.document())["financial_execution_authorized"],
        false
    );
    let mut changed = fixture.plan;
    changed.message.raw[215] ^= 1;
    assert!(changed.verify_signature(signature.as_ref()).is_err());
}
#[test]
fn destination_preparation_rejects_foreign_state_consumed_nonce_unsupported_mint_and_token_owner() {
    let fixture = fixture();
    for (pointer, wrong) in [
        ("/context/slot", json!(99)),
        ("/value/0/executable", json!(false)),
        ("/value/2/owner", json!(SOL_TRANSMITTER)),
        ("/value/7/owner", json!(SOL_MESSENGER)),
        ("/value/10", json!({})),
        ("/value/12/owner", json!(SOL_MESSENGER)),
        ("/value/9", Value::Null),
    ] {
        let mut response = fixture.response.clone();
        *need(response.pointer_mut(pointer).ok_or("pointer")) = wrong;
        assert!(fixture.parse(&response).is_err(), "{pointer}");
    }
    for (index, offset) in [
        (2, 104),
        (3, 8),
        (4, 72),
        (5, 8),
        (6, 12),
        (7, 32),
        (8, 32),
        (9, 64),
        (11, 44),
    ] {
        let mut response = fixture.response.clone();
        let mut bytes =
            need(BASE64.decode(
                need(response["value"][index]["data"][0].as_str().ok_or("data")).as_bytes(),
            ));
        if index == 9 {
            bytes[64..72].copy_from_slice(&0u64.to_le_bytes());
        } else {
            bytes[offset] ^= 255;
        }
        response["value"][index]["data"][0] = json!(BASE64.encode(&bytes));
        assert!(
            fixture.parse(&response).is_err(),
            "account {index} offset {offset}"
        );
    }
    let mut plan = fixture.plan;
    plan.attestation.extend([0; 65]);
    assert!(
        plan.message().is_err(),
        "oversized quorum must not truncate or exceed the packet limit"
    );
}
