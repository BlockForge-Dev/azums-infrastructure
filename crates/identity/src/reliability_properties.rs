//! Deterministic model/adversarial checks of actual accounting/protocol helpers.
use super::*;
fn need<T, E: std::fmt::Debug>(v: std::result::Result<T, E>) -> T {
    v.unwrap_or_else(|e| panic!("RSG-01 invariant: {e:?}"))
}
#[test]
fn rsg01_10000_checkout_schedules_preserve_principal_and_business_boundaries() {
    let mut seed = 0x5253473031u64;
    for i in 0..10000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let expected = u128::from(seed % 100_000_000 + 1);
        let paid = u128::from((seed >> 16) % 200_000_000);
        let expected_s = expected.to_string();
        let paid_s = paid.to_string();
        let held = i % 11 == 0;
        let result = need(checkout_model::classify(checkout_model::Facts {
            expected: &expected_s,
            finalized: &paid_s,
            pending: if i % 2 == 0 { "1" } else { "0" },
            late: if i % 3 == 0 { "1" } else { "0" },
            wrong_asset: 0,
            conflicts: 0,
            source_holds: u64::from(held),
            expired: i % 5 == 0,
        }));
        assert_eq!(
            need(result.remaining_raw.parse::<u128>()),
            expected.saturating_sub(paid)
        );
        assert_eq!(
            need(result.overpaid_raw.parse::<u128>()),
            paid.saturating_sub(expected)
        );
        assert!(!result.financial_credit_created && !result.merchant_invoice_settled);
        if held {
            assert_eq!(result.state, "review_fixture");
        }
        if paid < expected {
            assert!(!matches!(result.state, "paid_fixture" | "overpaid_fixture"));
        }
    }
}
#[test]
fn rsg01_hmac_byte_mutations_and_replay_window_require_original_payload() {
    let secret = format!("whsec_{}", data_encoding::BASE64.encode(&[7u8; 32]));
    let id = Uuid::new_v4().to_string();
    let body = br#"{"event_id":"synthetic","amount_raw":"9007199254740993"}"#;
    let stamp = need(webhooks::sign(&secret, &id, 100, body));
    need(webhooks::verify(&secret, &id, "100", body, &stamp, 101));
    for i in 0..body.len() {
        let mut changed = body.to_vec();
        changed[i] ^= 1;
        assert!(webhooks::verify(&secret, &id, "100", &changed, &stamp, 101).is_err());
    }
    for t in ["0100", "-100", "100.0", "1e2", "18446744073709551616"] {
        assert!(webhooks::verify(&secret, &id, t, body, &stamp, 101).is_err());
    }
    assert!(webhooks::verify(&secret, &id, "100", body, &stamp, 401).is_err());
    assert!(
        webhooks::verify(
            &secret,
            &Uuid::new_v4().to_string(),
            "100",
            body,
            &stamp,
            101
        )
        .is_err()
    );
}
