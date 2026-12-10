//! Bounded deterministic property/mutation corpus; no provider requests.
use super::*;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("RSG-01 property: {e:?}"))
}
fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}
#[test]
fn rsg01_seeded_amount_arithmetic_matches_independent_u128_oracle() {
    let mut seed = 0x5253473031u64;
    for _ in 0..10000 {
        let a = u128::from(next(&mut seed));
        let b = u128::from(next(&mut seed));
        assert_eq!(
            need(balances::add_raw(&a.to_string(), &b.to_string())),
            (a + b).to_string()
        );
        let raw = a.to_string();
        let decimal = need(balances::decimal(&raw, 6));
        let mut parts = decimal.split('.');
        let whole = need(parts.next().ok_or("whole"));
        let fraction = parts.next().unwrap_or("");
        let back = need(whole.parse::<u128>()) * 1_000_000
            + need(format!("{fraction:0<6}").parse::<u128>());
        assert_eq!(back, a);
        for invalid in [
            format!("+{raw}"),
            format!("0{raw}"),
            format!("{raw}e0"),
            format!("{raw}.0"),
            format!("{raw}\0"),
        ] {
            assert!(balances::decimal(&invalid, 6).is_err());
        }
    }
    let max = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
    assert!(balances::add_raw(max, "1").is_err());
    for invalid in ["", "-1", "NaN", "∞", "１", "1.000001", " 1", "1 "] {
        assert!(balances::decimal(invalid, 6).is_err());
    }
    assert!(balances::decimal(&"9".repeat(100_000), 6).is_err());
}

#[cfg(feature = "local-lab")]
#[test]
fn rsg01_seeded_screening_mutations_never_cross_scope_or_pin() {
    use local_lab::screening::{Scope, Signed};
    use ring::signature::Ed25519KeyPair;
    let key = need(Ed25519KeyPair::from_seed_unchecked(&[0x51; 32]));
    let public = Signed::public(&key);
    let mut seed = 0x5253473031u64;
    for i in 0..1000 {
        let scope = Scope {
            request_id: uuid::Uuid::new_v4(),
            organization_id: uuid::Uuid::new_v4(),
            wallet_id: uuid::Uuid::new_v4(),
            network: "solana_devnet".into(),
            recipient: "synthetic-recipient".into(),
            asset: "TEST_USDT".into(),
            amount_raw: (next(&mut seed) % 100_000_000 + 1).to_string(),
        };
        let signed = need(Signed::issue(scope.clone(), 100, 0, &key));
        assert_eq!(need(signed.verify(&scope, &public, 101)), "clear");
        let mut changed = signed.clone();
        match i % 8 {
            0 => changed.scope.organization_id = uuid::Uuid::nil(),
            1 => changed.scope.wallet_id = uuid::Uuid::nil(),
            2 => changed.scope.network = "base_sepolia".into(),
            3 => changed.scope.asset = "USDT".into(),
            4 => changed.scope.amount_raw = "0".into(),
            5 => changed.risk_score = 99,
            6 => changed.expires_epoch = u64::MAX,
            _ => changed.signature = "00".repeat(64),
        }
        assert!(changed.verify(&scope, &public, 101).is_err());
        assert!(signed.verify(&scope, &[0; 32], 101).is_err());
    }
}
