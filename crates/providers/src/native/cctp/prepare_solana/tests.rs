//! Isolated protocol vectors; no provider, key file, customer or chain access.
use super::*;
use crate::native::cctp::tests::need;
use ring::signature::{Ed25519KeyPair, KeyPair};
use sha2::Digest;

fn pda(program: &str, seeds: &[&[u8]]) -> Result<String> {
    let raw: [u8; 32] = solana_public(program)?
        .try_into()
        .map_err(|_| "test program")?;
    Pubkey::try_find_program_address(seeds, &Pubkey::new_from_array(raw))
        .map(|v| v.0.to_string())
        .ok_or("test PDA")
}
fn encoded(owner: &str, executable: bool, raw: &[u8]) -> Value {
    json!({"owner":owner,"executable":executable,"lamports":100_000_000,"data":[BASE64.encode(raw),"base64"]})
}
fn state(size: usize, name: &str) -> Vec<u8> {
    let mut raw = vec![0; size];
    raw[..8].copy_from_slice(&sha2::Sha256::digest(format!("account:{name}").as_bytes())[..8]);
    raw
}
fn bump(seeds: &[&[u8]]) -> u8 {
    let raw: [u8; 32] = need(solana_public(SOL_MESSENGER))
        .try_into()
        .unwrap_or([0; 32]);
    need(Pubkey::try_find_program_address(seeds, &Pubkey::new_from_array(raw)).ok_or("test PDA")).1
}
fn program(id: &str) -> (Value, Value) {
    let data = need(pda(LOADER, &[&need(solana_public(id))]));
    let program = [2u32.to_le_bytes().to_vec(), need(solana_public(&data))].concat();
    let data = [
        3u32.to_le_bytes().to_vec(),
        90u64.to_le_bytes().to_vec(),
        vec![1],
        vec![20; 32],
        b"\x7fELFisolated-preflight".to_vec(),
    ]
    .concat();
    (
        encoded(LOADER, true, &program),
        encoded(LOADER, false, &data),
    )
}
struct Fixture {
    intent: SolanaCctpBurnIntent,
    hash: Value,
    response: Value,
    quote: Value,
    rent: Value,
    simulation: Value,
    height: Value,
}
impl Fixture {
    fn snapshot(&self) -> Result<PreparedSolanaBurn> {
        accounts::snapshot(&self.intent, &self.hash, &self.response, 1000)
    }
    fn prepare(&self) -> Result<PreparedSolanaBurn> {
        finish(
            self.snapshot()?,
            &self.intent,
            Costs {
                quote: &self.quote,
                rent: &self.rent,
                simulation: &self.simulation,
                height: &self.height,
                now: 1010,
            },
        )
    }
    fn mutate(&mut self, index: usize, offset: usize, value: u8) {
        let data = self.response["value"][index]["data"][0]
            .as_str()
            .unwrap_or_default();
        let mut bytes = need(BASE64.decode(data.as_bytes()).map_err(|_| "test encoding"));
        bytes[offset] = value;
        self.response["value"][index]["data"][0] = json!(BASE64.encode(&bytes));
    }
}
fn fixture() -> Fixture {
    let customer = need(Ed25519KeyPair::from_seed_unchecked(&[120; 32]).map_err(|_| "test seed"));
    let event = need(Ed25519KeyPair::from_seed_unchecked(&[121; 32]).map_err(|_| "test seed"));
    let owner = base58(customer.public_key().as_ref());
    let intent = SolanaCctpBurnIntent {
        owner: owner.clone(),
        source_token_account: base58(&[123; 32]),
        message_event_account: base58(event.public_key().as_ref()),
        base_mint_recipient: "0x2222222222222222222222222222222222222222".into(),
        base_destination_caller: "0x3333333333333333333333333333333333333333".into(),
        amount_raw: "1000000".into(),
        max_protocol_fee_raw: "1000".into(),
        network_fee_budget_lamports: 20_000,
        event_rent_budget_lamports: 5_000_000,
    };
    let (mp, md) = program(SOL_MESSENGER);
    let (tp, td) = program(SOL_TRANSMITTER);
    let mut transmitter = state(193, "MessageTransmitter");
    transmitter[8..40].fill(21);
    transmitter[72..104].fill(22);
    transmitter[104..136].fill(23);
    transmitter[137..141].copy_from_slice(&5u32.to_le_bytes());
    transmitter[141..145].copy_from_slice(&1u32.to_le_bytes());
    transmitter[145..149].copy_from_slice(&1u32.to_le_bytes());
    transmitter[149..153].copy_from_slice(&1u32.to_le_bytes());
    transmitter[165..185].fill(24);
    transmitter[185..193].copy_from_slice(&8192u64.to_le_bytes());
    let mut messenger = state(177, "TokenMessenger");
    messenger[8..40].fill(25);
    messenger[40..72].fill(26);
    messenger[104..108].copy_from_slice(&1u32.to_le_bytes());
    messenger[108] = bump(&[b"sender_authority"]);
    messenger[109..141].fill(27);
    messenger[141..173].fill(28);
    messenger[173..177].copy_from_slice(&100u32.to_le_bytes()); // minimum10 raw, never float
    let mut remote = state(44, "RemoteTokenMessenger");
    remote[8..12].copy_from_slice(&6u32.to_le_bytes());
    remote[12..44].copy_from_slice(&need(base::address_word(BASE_MESSENGER)));
    let mut minter = state(74, "TokenMinter");
    minter[8..40].fill(29);
    minter[40..72].fill(30);
    minter[73] = bump(&[b"token_minter"]);
    let mint_key = need(solana_public(crate::balances::SOL_USDC));
    let mut local = state(130, "LocalToken");
    local[8..40].copy_from_slice(&need(solana_public(&need(pda(
        SOL_MESSENGER,
        &[b"custody", &mint_key],
    )))));
    local[40..72].copy_from_slice(&mint_key);
    local[72..80].copy_from_slice(&100_000_000u64.to_le_bytes());
    local[128] = bump(&[b"local_token", &mint_key]);
    local[129] = bump(&[b"custody", &mint_key]);
    let mut mint = vec![0; 82];
    mint[36..44].copy_from_slice(&100_000_000u64.to_le_bytes());
    mint[44] = 6;
    mint[45] = 1;
    let mut token = vec![0; 165];
    token[..32].copy_from_slice(&mint_key);
    token[32..64].copy_from_slice(&need(solana_public(&owner)));
    token[64..72].copy_from_slice(&2_000_000u64.to_le_bytes());
    token[108] = 1;
    Fixture {
        intent,
        hash: json!({"context":{"slot":100},"value":{"blockhash":base58(&[124;32]),"lastValidBlockHeight":500}}),
        response: json!({"context":{"slot":101},"value":[mp,md,tp,td,encoded(SOL_TRANSMITTER,false,&transmitter),encoded(SOL_MESSENGER,false,&messenger),encoded(SOL_MESSENGER,false,&remote),encoded(SOL_MESSENGER,false,&minter),encoded(SOL_MESSENGER,false,&local),encoded(azums_solana::TOKEN_PROGRAM,false,&mint),encoded(azums_solana::TOKEN_PROGRAM,false,&token),encoded(SYSTEM,false,&[]),null,null]}),
        quote: json!({"context":{"slot":102},"value":10_000}),
        rent: json!(3_869_760),
        simulation: json!({"context":{"slot":103},"value":{"err":null,"unitsConsumed":76_000,"replacementBlockhash":null}}),
        height: json!(450),
    }
}
#[test]
fn exact_source_accounts_budgets_rent_and_original_simulation_produce_read_only_preparation() {
    let f = fixture();
    let p = need(f.prepare());
    let d = need(p.document());
    assert_eq!(d["source_snapshot"]["minimum_protocol_fee_raw"], "10");
    assert_eq!(d["source_snapshot"]["event_account_bytes"], 428);
    assert_eq!(d["source_costs"]["network_fee_lamports"], "10000");
    assert_eq!(d["source_costs"]["event_account_rent_lamports"], "3869760");
    assert_eq!(d["source_costs"]["total_source_lamports"], "3879760");
    assert_eq!(d["financial_execution_authorized"], false);
    assert_eq!(d["financial_admission_authorized"], false);
    assert_eq!(d["destination_readiness_verified"], false);
    assert_eq!(d["simulation"]["source_effects_committed"], false);
    assert_eq!(d["simulation"]["signature_verified"], false);
    assert_eq!(
        p.original_burn().base_destination_caller.as_deref(),
        Some(f.intent.base_destination_caller.as_str())
    );
    need(p.validate(1060));
    assert!(p.validate(1061).is_err());
    assert!(p.validate(999).is_err());
}

#[test]
fn original_recheck_retains_message_and_expiry_instead_of_refreshing_the_blockhash() {
    let mut f = fixture();
    let original = need(f.intent.plan(&f.hash));
    let bytes = need(original.message());
    // A later source observation is allowed; a new blockhash is never imported.
    f.response["context"]["slot"] = json!(102);
    let prepared = need(accounts::snapshot_original(
        &f.intent,
        original.clone(),
        102,
        &f.response,
        1000,
    ));
    let accepted = need(finish(
        prepared,
        &f.intent,
        Costs {
            quote: &f.quote,
            rent: &f.rent,
            simulation: &f.simulation,
            height: &f.height,
            now: 1000,
        },
    ));
    assert_eq!(need(accepted.original_burn().message()), bytes);
    assert_eq!(accepted.original_burn().last_valid_block_height, 500);
    assert_eq!(
        need(accepted.document())["source_snapshot"]["minimum_context_slot"],
        102
    );
    let expired = json!(500);
    let prepared = need(accounts::snapshot_original(
        &f.intent,
        original.clone(),
        102,
        &f.response,
        1000,
    ));
    assert!(
        finish(
            prepared,
            &f.intent,
            Costs {
                quote: &f.quote,
                rent: &f.rent,
                simulation: &f.simulation,
                height: &expired,
                now: 1000
            }
        )
        .is_err()
    );
    assert!(
        accounts::snapshot_original(&f.intent, original.clone(), 103, &f.response, 1000).is_err()
    );
    let mut changed = f.intent.clone();
    changed.amount_raw = "999999".into();
    assert!(accounts::snapshot_original(&changed, original, 102, &f.response, 1000).is_err());
}
#[test]
fn exact_source_rejects_changed_programs_routes_pauses_bumps_decimals_and_token_authority() {
    for (index, offset, value) in [
        (0, 0, 1),
        (1, 4, 255),
        (2, 0, 1),
        (3, 45, 0),
        (4, 136, 1),
        (4, 137, 6),
        (4, 141, 2),
        (5, 104, 2),
        (5, 108, 0),
        (6, 8, 5),
        (6, 12, 9),
        (7, 72, 1),
        (7, 73, 0),
        (8, 40, 0),
        (8, 128, 0),
        (9, 44, 2),
        (9, 45, 0),
        (10, 0, 0),
        (10, 32, 0),
        (10, 72, 1),
        (10, 108, 2),
        (10, 109, 1),
        (10, 121, 1),
        (10, 129, 1),
    ] {
        let mut f = fixture();
        f.mutate(index, offset, value);
        // A field already equal to the mutation is not a negative vector.
        assert!(
            f.snapshot().is_err(),
            "accepted changed account {index} byte {offset}"
        );
    }
}
#[test]
fn source_rejects_account_substitution_existing_event_denylist_and_stale_snapshot() {
    for (pointer, value) in [
        ("/context/slot", json!(99)),
        ("/value/0/owner", json!(SOL_MESSENGER)),
        ("/value/0/executable", json!(false)),
        ("/value/9/owner", json!(SYSTEM)),
        ("/value/10/owner", json!(SYSTEM)),
        ("/value/11/owner", json!(SOL_TRANSMITTER)),
        ("/value/11/executable", json!(true)),
        ("/value/11/data", json!(["AA==", "base64"])),
        ("/value/11/lamports", Value::Null),
        ("/value/12", encoded(SYSTEM, false, &[])),
        ("/value/13", encoded(SYSTEM, false, &[])),
    ] {
        let mut f = fixture();
        *f.response.pointer_mut(pointer).unwrap_or(&mut Value::Null) = value;
        assert!(f.snapshot().is_err(), "accepted substitution {pointer}");
    }
}
#[test]
fn source_costs_require_both_independent_budgets_exact_balance_and_unexpired_original() {
    for case in 0..11 {
        let mut f = fixture();
        match case {
            0 => f.intent.network_fee_budget_lamports = 9_999,
            1 => f.intent.event_rent_budget_lamports = 3_869_759,
            2 => f.quote["value"] = Value::Null,
            3 => f.quote["context"]["slot"] = json!(100),
            4 => f.rent = json!(0),
            5 => f.height = json!(500),
            6 => f.height = Value::Null,
            7 => f.response["value"][11]["lamports"] = json!(3_879_759),
            8 => f.intent.max_protocol_fee_raw = "9".into(),
            9 => f.intent.network_fee_budget_lamports = 0,
            _ => f.intent.event_rent_budget_lamports = 100_000_001,
        }
        assert!(f.prepare().is_err(), "accepted source cost case {case}");
    }
    let mut f = fixture();
    f.response["value"][11]["lamports"] = json!(3_879_760);
    need(f.prepare());
}
#[test]
fn original_simulation_never_accepts_errors_missing_evidence_new_hash_or_excess_compute() {
    for (pointer, value) in [
        ("/context/slot", json!(101)),
        ("/value/err", json!({"InstructionError":[0,"Custom"]})),
        ("/value/unitsConsumed", json!(200_001)),
        ("/value/unitsConsumed", json!(0)),
        ("/value/unitsConsumed", Value::Null),
        ("/value/replacementBlockhash", json!({"blockhash":"new"})),
    ] {
        let mut f = fixture();
        *f.simulation
            .pointer_mut(pointer)
            .unwrap_or(&mut Value::Null) = value;
        assert!(f.prepare().is_err(), "accepted simulation {pointer}");
    }
    let mut f = fixture();
    f.simulation["value"]
        .as_object_mut()
        .map(|v| v.remove("err"));
    assert!(f.prepare().is_err());
}
#[test]
fn minimum_fee_uses_circle_integer_rounding_and_never_changes_approved_intent() {
    let mut f = fixture();
    f.intent.amount_raw = "2".into();
    f.intent.max_protocol_fee_raw = "1".into();
    assert_eq!(need(f.prepare()).snapshot["minimum_protocol_fee_raw"], "1");
    f.intent.amount_raw = "1".into();
    f.intent.max_protocol_fee_raw = "0".into();
    assert!(f.prepare().is_err());
    f.mutate(5, 173, 0); // zero minimum rate permits a one-unit burn
    assert_eq!(need(f.prepare()).snapshot["minimum_protocol_fee_raw"], "0");
}

#[test]
fn simulation_request_contains_only_exact_unsigned_original_and_fixed_read_options() {
    let f = fixture();
    let prepared = need(f.prepare());
    let params = need(simulation_params(prepared.original_burn(), 103));
    let encoded = params[0].as_str().unwrap_or_default();
    let bytes = need(
        BASE64
            .decode(encoded.as_bytes())
            .map_err(|_| "test unsigned wire"),
    );
    assert_eq!(&bytes[..129], &[vec![2], vec![0; 128]].concat());
    assert_eq!(&bytes[129..], need(prepared.original_burn().message()));
    assert!(bytes.len() <= 1232);
    assert_eq!(
        params[1],
        json!({"encoding":"base64","commitment":"finalized",
        "minContextSlot":103,"sigVerify":false,"replaceRecentBlockhash":false})
    );
    assert!(simulation_params(prepared.original_burn(), 0).is_err());
    let reads = need(reads(&f.intent));
    assert_eq!(reads.len(), 14);
    assert_eq!(reads[10], f.intent.source_token_account);
    assert_eq!(reads[11], f.intent.owner);
    assert_eq!(reads[13], f.intent.message_event_account);
    assert_ne!(reads[12], reads[13]);
}

#[test]
fn source_balance_burn_limit_supply_and_fee_rate_bound_the_original_amount() {
    for index in [8, 9, 10] {
        let mut f = fixture();
        let offset = match index {
            8 => 72,
            9 => 36,
            _ => 64,
        };
        for position in offset..offset + 8 {
            f.mutate(index, position, 0);
        }
        assert!(
            f.prepare().is_err(),
            "accepted insufficient account {index}"
        );
    }
    let mut f = fixture();
    f.mutate(5, 173, 255);
    f.mutate(5, 174, 255);
    f.mutate(5, 175, 255);
    f.mutate(5, 176, 255);
    assert!(f.prepare().is_err());
    for case in 0..5 {
        let mut f = fixture();
        match case {
            0 => {
                f.intent.base_destination_caller =
                    "0x0000000000000000000000000000000000000000".into()
            }
            1 => f.intent.message_event_account = f.intent.owner.clone(),
            2 => f.intent.amount_raw = "01000000".into(),
            3 => f.intent.max_protocol_fee_raw = f.intent.amount_raw.clone(),
            _ => f.hash["value"]["blockhash"] = "not-a-blockhash".into(),
        }
        assert!(
            f.prepare().is_err(),
            "accepted invalid original intent {case}"
        );
    }
}

fn event_context(plan: &SolanaCctpBurn) -> BurnEventContext {
    BurnEventContext {
        environment: "staging".into(),
        organization_id: uuid::Uuid::new_v4(),
        workflow_id: uuid::Uuid::new_v4(),
        source_transfer_id: uuid::Uuid::new_v4(),
        unsigned_sha256: crate::digest(&need(plan.message())),
    }
}
#[test]
fn event_key_archive_recovers_only_one_original_and_requires_the_customer_signature_first() {
    let mut f = fixture();
    let event = need(BurnEventKey::generate());
    f.intent.message_event_account = need(event.public_address());
    let p = need(f.prepare());
    let context = event_context(p.original_burn());
    let archive = need(event.archive(&p, &[44; 32], &context, 1010));
    let second = need(event.archive(&p, &[44; 32], &context, 1010));
    let encoded = need(serde_json::to_value(&archive).map_err(|_| "test archive encoding"));
    assert_ne!(
        encoded,
        need(serde_json::to_value(&second).map_err(|_| "test second archive"))
    );
    let encoded_text = encoded.to_string();
    assert!(!encoded_text.contains(&f.intent.owner));
    assert!(!encoded_text.contains(&f.intent.message_event_account));
    let restored = need(
        serde_json::from_value::<BurnEventArchive>(encoded).map_err(|_| "test archive decoding"),
    );
    let retained = need(restored.open(&[44; 32], &context));
    let metadata = retained.metadata();
    assert_eq!(metadata["customer_signature_required"], true);
    assert_eq!(metadata["customer_signature_retained"], false);
    assert_eq!(metadata["customer_authorization_renewed"], false);
    assert_eq!(metadata["financial_admission_authorized"], false);
    assert!(retained.cosign(&[0; 64]).is_err());
    assert!(retained.cosign(&[]).is_err());
    let customer = need(Ed25519KeyPair::from_seed_unchecked(&[120; 32]).map_err(|_| "test seed"));
    let bytes = need(p.original_burn().message());
    let signature = customer.sign(&bytes);
    let signed = need(retained.cosign(signature.as_ref()));
    assert_eq!(signed.id(), base58(signature.as_ref()));
    assert_eq!(&signed.bytes()[129..], bytes);
    let event_public = need(solana_public(&f.intent.message_event_account));
    need(
        UnparsedPublicKey::new(&signature::ED25519, event_public)
            .verify(&bytes, &signed.bytes()[65..129])
            .map_err(|_| "test event signature"),
    );
    // Repeated local completion reproduces identical original bytes; no remote
    // signer or provider can be retried by this retained event capability.
    assert_eq!(
        need(retained.cosign(signature.as_ref())).bytes(),
        signed.bytes()
    );
    let mut changed = p.original_burn().clone();
    changed.amount_raw = "1000001".into();
    assert!(
        retained
            .cosign(customer.sign(&need(changed.message())).as_ref())
            .is_err()
    );
    // Historical recovery does not require a fresh preparation and cannot make
    // the expired original valid for new financial admission.
    assert!(p.validate(1061).is_err());
    need(restored.open(&[44; 32], &context));
}
#[test]
fn event_archive_rejects_wrong_tenant_parent_leg_environment_hash_key_and_ciphertext() {
    let mut f = fixture();
    let event = need(BurnEventKey::generate());
    f.intent.message_event_account = need(event.public_address());
    let p = need(f.prepare());
    let context = event_context(p.original_burn());
    let archive = need(event.archive(&p, &[44; 32], &context, 1010));
    assert!(archive.open(&[45; 32], &context).is_err());
    for case in 0..7 {
        let mut other = context.clone();
        match case {
            0 => other.organization_id = uuid::Uuid::new_v4(),
            1 => other.workflow_id = uuid::Uuid::new_v4(),
            2 => other.source_transfer_id = uuid::Uuid::new_v4(),
            3 => other.environment = "production".into(),
            4 => other.unsigned_sha256 = "a".repeat(64),
            5 => other.workflow_id = uuid::Uuid::nil(),
            _ => other.unsigned_sha256 = "A".repeat(64),
        }
        assert!(
            archive.open(&[44; 32], &other).is_err(),
            "accepted archive context {case}"
        );
        // Archive creation takes an already authorized journal context; a
        // network preparation cannot authenticate an organization or parent.
        // Wrong but structurally valid IDs must fail when opening the original,
        // while invalid environments, nil IDs and changed hashes also fail seal.
        if case >= 3 {
            assert!(event.archive(&p, &[44; 32], &other, 1010).is_err());
        }
    }
    assert!(event.archive(&p, &[44; 32], &context, 1061).is_err());
    let unrelated = need(BurnEventKey::generate());
    assert!(unrelated.archive(&p, &[44; 32], &context, 1010).is_err());
    for case in 0..4 {
        let mut encoded = need(serde_json::to_value(&archive).map_err(|_| "test archive"));
        match case {
            0 => encoded["version"] = json!(2),
            1 => encoded["encrypted_hex"] = json!("0".repeat(9000)),
            2 => encoded["encrypted_hex"] = json!("00"),
            _ => {
                let text = encoded["encrypted_hex"].as_str().unwrap_or_default();
                let mut bytes = need(unhex(text));
                bytes[20] ^= 1;
                encoded["encrypted_hex"] = json!(hex(&bytes));
            }
        }
        let altered = need(
            serde_json::from_value::<BurnEventArchive>(encoded).map_err(|_| "test altered archive"),
        );
        assert!(
            altered.open(&[44; 32], &context).is_err(),
            "accepted altered archive {case}"
        );
    }
}
